use codepage_437::{BorrowFromCp437, CP437_CONTROL};
use encoding_rs::Encoding;

use crate::options::StructuredAppend;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Payload {
    pub(crate) bytes: Vec<u8>,
    pub(crate) text: String,
    pub(crate) eci: Option<u32>,
    pub(crate) gs1: bool,
    pub(crate) application_indicator: Option<String>,
    pub(crate) structured_append: Option<StructuredAppend>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charset {
    Plain,
    ShiftJis,
    Gb2312,
    Eci(u32),
}

const GROUP_SEPARATOR: u8 = 0x1d;
const ALPHANUMERIC: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn left(&self) -> usize {
        self.data.len() * 8 - self.at
    }

    fn take(&mut self, count: usize) -> Option<u32> {
        if count > self.left() {
            return None;
        }
        let mut value = 0;
        for _ in 0..count {
            let bit = (self.data[self.at / 8] >> (7 - self.at % 8)) & 1;
            value = (value << 1) | u32::from(bit);
            self.at += 1;
        }
        Some(value)
    }
}

struct Reader<'a> {
    bits: Bits<'a>,
    version: u32,
    runs: Vec<(Charset, Vec<u8>)>,
    charset: Charset,
    fnc1: bool,
    out: Payload,
}

impl Reader<'_> {
    fn push(&mut self, charset: Charset, bytes: &[u8]) {
        match self.runs.last_mut() {
            Some((last, run)) if *last == charset => run.extend_from_slice(bytes),
            _ => self.runs.push((charset, bytes.to_vec())),
        }
    }

    fn count(&mut self, small: usize, medium: usize, large: usize) -> Option<u32> {
        let width = match self.version {
            0..=9 => small,
            10..=26 => medium,
            _ => large,
        };
        self.bits.take(width)
    }

    fn ascii_charset(&self) -> Charset {
        // why: digits and letters are one byte each, which UTF-16 text cannot share a run with.
        if self.charset == Charset::Eci(25) {
            Charset::Eci(27)
        } else {
            self.charset
        }
    }

    fn numeric(&mut self) -> Option<()> {
        let mut left = self.count(10, 12, 14)?;
        let mut digits = Vec::new();
        while left > 0 {
            let size = left.min(3);
            let (width, limit) = match size {
                3 => (10, 1000),
                2 => (7, 100),
                _ => (4, 10),
            };
            let value = self.bits.take(width)?;
            if value >= limit {
                return None;
            }
            digits.extend_from_slice(format!("{value:0size$}", size = size as usize).as_bytes());
            left -= size;
        }
        self.push(self.ascii_charset(), &digits);
        Some(())
    }

    fn alphanumeric(&mut self) -> Option<()> {
        let mut left = self.count(9, 11, 13)?;
        let mut letters = Vec::new();
        while left > 1 {
            let value = self.bits.take(11)? as usize;
            letters.push(*ALPHANUMERIC.get(value / 45)?);
            letters.push(ALPHANUMERIC[value % 45]);
            left -= 2;
        }
        if left == 1 {
            letters.push(*ALPHANUMERIC.get(self.bits.take(6)? as usize)?);
        }
        if self.fnc1 {
            letters = separators(&letters);
        }
        self.push(self.ascii_charset(), &letters);
        Some(())
    }

    fn byte(&mut self) -> Option<()> {
        let count = self.count(8, 16, 16)?;
        let mut bytes = Vec::new();
        for _ in 0..count {
            bytes.push(self.bits.take(8)? as u8);
        }
        self.push(self.charset, &bytes);
        Some(())
    }

    fn double_byte(&mut self, charset: Charset) -> Option<()> {
        let count = self.count(8, 10, 12)?;
        let mut bytes = Vec::new();
        for _ in 0..count {
            let value = self.bits.take(13)?;
            let (row, split, low, high) = if charset == Charset::ShiftJis {
                (0xc0, 0x1f00, 0x8140, 0xc140)
            } else {
                (0x60, 0x0a00, 0xa1a1, 0xa6a1)
            };
            let packed = ((value / row) << 8) | (value % row);
            let code = packed + if packed < split { low } else { high };
            bytes.extend_from_slice(&u16::try_from(code).ok()?.to_be_bytes());
        }
        self.push(charset, &bytes);
        Some(())
    }

    fn eci(&mut self) -> Option<()> {
        let first = self.bits.take(8)?;
        let value = if first & 0x80 == 0 {
            first
        } else if first & 0xc0 == 0x80 {
            ((first & 0x3f) << 8) | self.bits.take(8)?
        } else if first & 0xe0 == 0xc0 {
            ((first & 0x1f) << 16) | self.bits.take(16)?
        } else {
            return None;
        };
        self.charset = Charset::Eci(value);
        self.out.eci.get_or_insert(value);
        Some(())
    }

    fn structured_append(&mut self) -> Option<()> {
        self.out.structured_append = Some(StructuredAppend {
            index: self.bits.take(4)? as u8,
            total: self.bits.take(4)? as u8 + 1,
            parity: self.bits.take(8)? as u8,
        });
        Some(())
    }

    fn second_position(&mut self) -> Option<()> {
        let value = self.bits.take(8)?;
        let indicator = match u8::try_from(value).ok()? {
            number @ 0..=99 => format!("{number:02}"),
            letter => {
                let letter = char::from(letter.checked_sub(100)?);
                if !letter.is_ascii_alphabetic() {
                    return None;
                }
                letter.to_string()
            }
        };
        self.push(Charset::Plain, indicator.as_bytes());
        self.out.application_indicator = Some(indicator);
        self.fnc1 = true;
        Some(())
    }

    fn segments(&mut self) -> Option<()> {
        while self.bits.left() >= 4 {
            match self.bits.take(4)? {
                0 => break,
                1 => self.numeric()?,
                2 => self.alphanumeric()?,
                3 => self.structured_append()?,
                4 => self.byte()?,
                5 => {
                    self.out.gs1 = true;
                    self.fnc1 = true;
                }
                7 => self.eci()?,
                8 => self.double_byte(Charset::ShiftJis)?,
                9 => self.second_position()?,
                13 => {
                    if self.bits.take(4)? != 1 {
                        return None;
                    }
                    self.double_byte(Charset::Gb2312)?;
                }
                _ => return None,
            }
        }
        Some(())
    }
}

fn separators(letters: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(letters.len());
    let mut rest = letters.iter().copied().peekable();
    while let Some(letter) = rest.next() {
        if letter != b'%' {
            out.push(letter);
        } else if rest.next_if_eq(&b'%').is_some() {
            out.push(b'%');
        } else {
            out.push(GROUP_SEPARATOR);
        }
    }
    out
}

pub(crate) fn parse(data: &[u8], version: u32) -> Option<Payload> {
    let mut reader = Reader {
        bits: Bits { data, at: 0 },
        version,
        runs: Vec::new(),
        charset: Charset::Plain,
        fnc1: false,
        out: Payload::default(),
    };
    reader.segments()?;
    let Reader { runs, mut out, .. } = reader;
    let utf8 = runs
        .iter()
        .all(|(charset, run)| *charset != Charset::Plain || std::str::from_utf8(run).is_ok());
    for (charset, run) in runs {
        out.text.push_str(&text_of(charset, &run, utf8));
        out.bytes.extend_from_slice(&run);
    }
    Some(out)
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

fn decode_with(encoding: &'static Encoding, bytes: &[u8]) -> String {
    encoding.decode_without_bom_handling(bytes).0.into_owned()
}

fn text_of(charset: Charset, bytes: &[u8], utf8: bool) -> String {
    use encoding_rs::*;

    let eci = match charset {
        Charset::Plain if utf8 => return String::from_utf8_lossy(bytes).into_owned(),
        Charset::Plain => return latin1(bytes),
        Charset::ShiftJis => return decode_with(SHIFT_JIS, bytes),
        Charset::Gb2312 => return decode_with(GBK, bytes),
        Charset::Eci(eci) => eci,
    };
    let encoding = match eci {
        0 | 2 => return String::borrow_from_cp437(bytes, &CP437_CONTROL),
        1 | 3 => return latin1(bytes),
        4 => ISO_8859_2,
        5 => ISO_8859_3,
        6 => ISO_8859_4,
        7 => ISO_8859_5,
        8 => ISO_8859_6,
        9 => ISO_8859_7,
        10 => ISO_8859_8,
        11 => WINDOWS_1254,
        12 => ISO_8859_10,
        13 => WINDOWS_874,
        15 => ISO_8859_13,
        16 => ISO_8859_14,
        17 => ISO_8859_15,
        18 => ISO_8859_16,
        20 => SHIFT_JIS,
        21 => WINDOWS_1250,
        22 => WINDOWS_1251,
        23 => WINDOWS_1252,
        24 => WINDOWS_1256,
        25 => UTF_16BE,
        28 => BIG5,
        29 => GB18030,
        30 => EUC_KR,
        _ => UTF_8,
    };
    decode_with(encoding, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits(fields: &[(u32, usize)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut used = 0;
        for &(value, width) in fields {
            for index in (0..width).rev() {
                if used % 8 == 0 {
                    out.push(0);
                }
                let bit = ((value >> index) & 1) as u8;
                out[used / 8] |= bit << (7 - used % 8);
                used += 1;
            }
        }
        out
    }

    #[test]
    fn a_hanzi_segment_reads_as_chinese_text() {
        let data = bits(&[(13, 4), (1, 4), (1, 8), (9 * 0x60 + 3, 13)]);
        let payload = parse(&data, 1).expect("parses");
        assert_eq!(payload.bytes, [0xaa, 0xa4]);
    }

    #[test]
    fn every_eci_designator_width_reads() {
        for (first, width) in [(26, 8), (0x8000 | 26, 16), (0xc0_0000 | 26, 24)] {
            let data = bits(&[(7, 4), (first, width), (4, 4), (2, 8), (0xc3a9, 16)]);
            let payload = parse(&data, 1).expect("parses");
            assert_eq!(payload.eci, Some(26));
            assert_eq!(payload.text, "é");
        }
    }

    #[test]
    fn a_character_split_between_two_byte_segments_reads_whole() {
        let data = bits(&[(4, 4), (1, 8), (0xc3, 8), (4, 4), (1, 8), (0xa9, 8)]);
        assert_eq!(parse(&data, 1).expect("parses").text, "é");
    }

    #[test]
    fn a_payload_cut_short_or_unknown_is_refused() {
        assert_eq!(parse(&bits(&[(4, 4), (9, 8), (1, 8)]), 1), None);
        assert_eq!(parse(&bits(&[(6, 4), (0, 4)]), 1), None);
        assert_eq!(parse(&bits(&[(1, 4), (3, 10), (1023, 10)]), 1), None);
    }
}
