mod common;

use common::{codes, drawn, inverted};
use nsh_qr_code::{DecodedQr, Frame, StructuredAppend, decode_frame};

fn only(frame: &Frame) -> DecodedQr {
    let mut found = decode_frame(frame).expect("the code decodes");
    assert_eq!(found.len(), 1);
    found.remove(0)
}

#[test]
fn a_gs1_code_keeps_its_group_separator() {
    let code = only(&drawn(&codes::GS1));
    assert_eq!(code.text, "010491234512345910ABC\u{1d}2199%");
    assert_eq!(code.bytes, b"010491234512345910ABC\x1d2199%");
    assert!(code.gs1);
    assert_eq!(code.application_indicator, None);
    assert_eq!(code.eci, None);
}

#[test]
fn an_application_indicator_comes_before_the_data() {
    let code = only(&drawn(&codes::FNC1_SECOND));
    assert_eq!(code.text, "aAB-12");
    assert_eq!(code.application_indicator.as_deref(), Some("a"));
    assert!(!code.gs1);
}

#[test]
fn an_eci_names_the_charset_of_the_text() {
    let utf8 = only(&drawn(&codes::ECI_UTF8));
    assert_eq!(utf8.text, "héllo ✓");
    assert_eq!(utf8.eci, Some(26));
    let japanese = only(&drawn(&codes::ECI_SHIFT_JIS));
    assert_eq!(japanese.text, "日本");
    assert_eq!(japanese.bytes, [0x93, 0xfa, 0x96, 0x7b]);
    let greek = only(&drawn(&codes::ECI_GREEK));
    assert_eq!(greek.text, "αβγ");
    assert_eq!(greek.bytes, [0xe1, 0xe2, 0xe3]);
}

#[test]
fn kanji_mode_reads_as_japanese_text() {
    let code = only(&drawn(&codes::KANJI));
    assert_eq!(code.text, "点茗");
    assert_eq!(code.bytes, [0x93, 0x5f, 0xe4, 0xaa]);
}

#[test]
fn bytes_that_are_not_utf8_read_as_latin1() {
    let code = only(&drawn(&codes::LATIN1));
    assert_eq!(code.text, "café");
    assert_eq!(code.bytes, [0x63, 0x61, 0x66, 0xe9]);
}

#[test]
fn one_part_of_a_structured_append_reads() {
    let code = only(&drawn(&codes::STRUCTURED_APPEND));
    assert_eq!(code.text, "part one");
    assert_eq!(
        code.structured_append,
        Some(StructuredAppend {
            index: 0,
            total: 2,
            parity: 0x5a,
        })
    );
}

#[test]
fn a_white_on_black_code_reads() {
    let code = only(&inverted(drawn(&codes::LATIN1)));
    assert_eq!(code.bytes, [0x63, 0x61, 0x66, 0xe9]);
}
