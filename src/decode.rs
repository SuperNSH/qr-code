use rqrr::BitGrid;
use rxing::{
    common::{
        BitMatrix,
        reedsolomon::{PredefinedGenericGF, ReedSolomonDecoder},
    },
    qrcode::{
        common::ErrorCorrectionLevel,
        decoder::{BitMatrixParser, DataBlock},
    },
};

use crate::{
    error::{ErrorKind, QrError},
    frame::Frame,
    options::{DecodedQr, EccLevel},
    payload::{self, Payload},
};

struct Symbol {
    payload: Payload,
    ec_level: EccLevel,
    version: u8,
}

pub fn decode_frame(frame: &Frame) -> Result<Vec<DecodedQr>, QrError> {
    match frame.width.checked_mul(frame.height) {
        Some(area) if area > 0 && frame.luma.len() == area => {}
        _ => return Err(QrError::new(ErrorKind::InvalidArgument)),
    }
    let upright = read_codes(frame, 0);
    if matches!(&upright, Ok(found) if !found.is_empty()) {
        return upright;
    }
    match read_codes(frame, u8::MAX) {
        Ok(found) if !found.is_empty() => Ok(found),
        _ => upright,
    }
}

fn read_codes(frame: &Frame, flip: u8) -> Result<Vec<DecodedQr>, QrError> {
    let mut image =
        rqrr::PreparedImage::prepare_from_greyscale(frame.width, frame.height, |x, y| {
            frame.luma[y * frame.width + x] ^ flip
        });
    let grids = image.detect_grids();
    let mut found = Vec::new();
    let mut unread = false;
    for grid in grids {
        let size = grid.grid.size();
        let dark = |x: usize, y: usize| grid.grid.bit(y, x);
        match read_symbol(size, dark).or_else(|| read_symbol(size, |x, y| dark(y, x))) {
            Some(symbol) => found.push(DecodedQr {
                text: symbol.payload.text,
                bytes: symbol.payload.bytes,
                ec_level: symbol.ec_level,
                version: symbol.version,
                corners: [
                    corner(grid.bounds[0]),
                    corner(grid.bounds[1]),
                    corner(grid.bounds[2]),
                    corner(grid.bounds[3]),
                ],
                eci: symbol.payload.eci,
                gs1: symbol.payload.gs1,
                application_indicator: symbol.payload.application_indicator,
                structured_append: symbol.payload.structured_append,
            }),
            None => unread = true,
        }
    }
    if found.is_empty() && unread {
        Err(QrError::new(ErrorKind::DecodeFailed))
    } else {
        Ok(found)
    }
}

fn read_symbol(size: usize, dark: impl Fn(usize, usize) -> bool) -> Option<Symbol> {
    let side = u32::try_from(size).ok()?;
    let mut matrix = BitMatrix::new(side, side).ok()?;
    for y in 0..side {
        for x in 0..side {
            if dark(x as usize, y as usize) {
                matrix.set(x, y);
            }
        }
    }
    let mut parser = BitMatrixParser::new(matrix).ok()?;
    let version = parser.readVersion().ok()?;
    let level = parser
        .readFormatInformation()
        .ok()?
        .getErrorCorrectionLevel();
    let codewords = parser.readCodewords().ok()?;
    let blocks = DataBlock::getDataBlocks(&codewords, version, level).ok()?;
    let corrector = ReedSolomonDecoder::new(PredefinedGenericGF::QrCodeField256.into());
    let mut data = Vec::new();
    for block in &blocks {
        let mut words = block.getCodewords().to_vec();
        let kept = block.getNumDataCodewords() as usize;
        let spare = i32::try_from(words.len().checked_sub(kept)?).ok()?;
        corrector.decode(&mut words, spare).ok()?;
        data.extend_from_slice(&words[..kept]);
    }
    let number = version.getVersionNumber();
    Some(Symbol {
        payload: payload::parse(&data, number)?,
        ec_level: match level {
            ErrorCorrectionLevel::L => EccLevel::Low,
            ErrorCorrectionLevel::M => EccLevel::Medium,
            ErrorCorrectionLevel::Q => EccLevel::Quartile,
            ErrorCorrectionLevel::H => EccLevel::High,
            ErrorCorrectionLevel::Invalid => return None,
        },
        version: u8::try_from(number).ok()?,
    })
}

fn corner(point: rqrr::Point) -> (usize, usize) {
    (point.x.max(0) as usize, point.y.max(0) as usize)
}

#[cfg(test)]
mod tests {
    use std::future::Future;

    use super::*;
    use crate::{
        fake::FakeFrameSource,
        frame::{Frame, FrameSource},
        generate::generate,
        options::{EccLevel, GenerateOptions},
    };

    fn run<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(future)
    }

    fn frame_of(matrix: &crate::options::QrMatrix, border: usize) -> Frame {
        let size = matrix.size + 2 * border;
        let mut luma = vec![255u8; size * size];
        for y in 0..matrix.size {
            for x in 0..matrix.size {
                let dark = matrix.modules[y * matrix.size + x];
                luma[(y + border) * size + x + border] = u8::from(!dark) * 255;
            }
        }
        Frame::new(size, size, luma).expect("one luma per pixel")
    }

    #[test]
    fn a_generated_code_round_trips_through_a_frame_source() {
        let matrix = generate(b"Hello NSH", &GenerateOptions::default()).expect("encodes");
        let source = FakeFrameSource::new(vec![frame_of(&matrix, 4)]);
        run(async {
            let frame = source.next_frame().await.expect("one frame");
            let found = decode_frame(&frame).expect("decodes");
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].text, "Hello NSH");
            assert_eq!(found[0].bytes, b"Hello NSH");
            assert_eq!(found[0].ec_level, EccLevel::High, "9 bytes pick High");
            assert_eq!(found[0].version, matrix.version);
            let [top_left, _, bottom_right, _] = found[0].corners;
            assert!(top_left.0 <= bottom_right.0 && top_left.1 <= bottom_right.1);
            assert_eq!(source.next_frame_calls(), 1);
        });
    }

    #[test]
    fn a_frame_without_codes_decodes_to_nothing() {
        let blank = Frame::new(8, 8, vec![128; 64]).expect("8*8 pixels");
        assert!(decode_frame(&blank).expect("no codes is fine").is_empty());
    }

    #[test]
    fn a_frame_that_lies_about_its_shape_is_refused_not_panicked() {
        let short = Frame {
            width: 4,
            height: 4,
            luma: vec![0; 5],
        };
        assert_eq!(
            decode_frame(&short).unwrap_err().kind(),
            ErrorKind::InvalidArgument
        );
        let zero_area = Frame {
            width: 0,
            height: 4,
            luma: Vec::new(),
        };
        assert_eq!(
            decode_frame(&zero_area).unwrap_err().kind(),
            ErrorKind::InvalidArgument
        );
    }

    #[test]
    fn a_code_past_correction_reads_as_decode_failed() {
        let code =
            qrcode::QrCode::with_error_correction_level(b"corrupt me", qrcode::EcLevel::H).unwrap();
        let size = code.width();
        let mut luma = vec![255u8; size * size];
        for y in 0..size {
            for x in 0..size {
                let dark = code[(x, y)] == qrcode::Color::Dark;
                let module_dark = if code.is_functional(x, y) {
                    dark
                } else {
                    !dark
                };
                luma[y * size + x] = u8::from(!module_dark) * 255;
            }
        }
        let frame = Frame::new(size, size, luma).expect("one luma per pixel");
        let error = decode_frame(&frame).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DecodeFailed);
    }

    #[test]
    fn non_utf8_payloads_keep_their_bytes() {
        let payload = [0xff, 0xfe, 0x00, 0x80];
        let matrix = generate(&payload, &GenerateOptions::default()).expect("encodes");
        let source = FakeFrameSource::new(vec![frame_of(&matrix, 4)]);
        run(async {
            let frame = source.next_frame().await.expect("one frame");
            let found = decode_frame(&frame).expect("decodes");
            assert_eq!(found[0].bytes, payload);
            assert_eq!(found[0].text, "\u{ff}\u{fe}\0\u{80}");
        });
    }
}
