#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unreachable
)]

use super::*;

fn decode_all(bytes: &[u8]) -> (String, KeyProbeDecoder) {
    let mut decoder = KeyProbeDecoder::default();
    let mut out = String::new();
    for &b in bytes {
        match decoder.feed(b) {
            Decode::Text(text) => out.push_str(&text),
            other => panic!("expected text for byte {b:#04x}, got {other:?}"),
        }
    }
    (out, decoder)
}

#[test]
fn byte_label_names_every_byte_class() {
    assert_eq!(byte_label(0x1B), "ESC");
    assert_eq!(byte_label(0x09), "TAB");
    assert_eq!(byte_label(0x0D), "CR");
    assert_eq!(byte_label(0x0A), "LF");
    assert_eq!(byte_label(0x7F), "DEL");
    assert_eq!(byte_label(b'A'), "[A]");
    assert_eq!(byte_label(b'~'), "[~]");
    assert_eq!(byte_label(b' '), "[ ]");
    assert_eq!(byte_label(0x01), "\\x01");
    assert_eq!(byte_label(0x00), "\\x00");
}

#[test]
fn every_mode_has_a_distinct_banner() {
    assert_eq!(
        ProbeMode::Legacy.banner(),
        "LEGACY (no request). Press Tab then Ctrl+I."
    );
    assert_eq!(
        ProbeMode::Kitty.banner(),
        "KITTY (`CSI > 1 u`). Press Tab then Ctrl+I."
    );
    assert_eq!(
        ProbeMode::ModifyOtherKeys.banner(),
        "modifyOtherKeys 2 (`CSI > 4;2 m`). Press Tab then Ctrl+I."
    );
}

#[test]
fn legacy_printable_and_control_bytes_end_their_own_line() {
    let (out, decoder) = decode_all(&[b'A', 0x01, b' ']);
    assert_eq!(out, " [A]\r\n \\x01\r\n [ ]\r\n");
    assert!(!decoder.in_escape);
}

#[test]
fn mode_markers_and_quit_are_reported() {
    let mut decoder = KeyProbeDecoder::default();
    assert_eq!(decoder.feed(b'1'), Decode::Mode(ProbeMode::Legacy));
    assert_eq!(decoder.feed(b'2'), Decode::Mode(ProbeMode::Kitty));
    assert_eq!(decoder.feed(b'3'), Decode::Mode(ProbeMode::ModifyOtherKeys));
    assert_eq!(decoder.feed(b'q'), Decode::Quit);
    assert!(!decoder.in_escape);
}

#[test]
fn escape_waits_for_an_introducer_before_a_final_byte() {
    let mut decoder = KeyProbeDecoder::default();
    assert_eq!(decoder.feed(0x1B), Decode::Text("ESC".to_owned()));
    // `[` is the CSI introducer: it is inside the final-byte range but must
    // not terminate the sequence.
    assert_eq!(decoder.feed(b'['), Decode::Text(" [[]".to_owned()));
    assert!(decoder.in_escape);
    assert_eq!(decoder.feed(b'A'), Decode::Text(" [A]\r\n".to_owned()));
    assert!(!decoder.in_escape);
}

#[test]
fn csi_sequence_ends_on_its_single_final_byte() {
    // Kitty's Ctrl+I arrives as `ESC [ 1 0 5 ; 4 u` in a probe dump.
    let (out, decoder) = decode_all(&[0x1B, b'[', b'1', b'0', b'5', b';', b'4', b'u']);
    assert_eq!(out, "ESC [[] [1] [0] [5] [;] [4] [u]\r\n");
    assert!(!decoder.in_escape);
}

#[test]
fn nested_escape_starts_a_fresh_line_and_sequence() {
    let mut decoder = KeyProbeDecoder::default();
    assert_eq!(decoder.feed(0x1B), Decode::Text("ESC".to_owned()));
    assert_eq!(decoder.feed(b'['), Decode::Text(" [[]".to_owned()));
    assert_eq!(decoder.feed(0x1B), Decode::Text("\r\nESC".to_owned()));
    assert!(decoder.in_escape && decoder.expect_intro);
    assert_eq!(decoder.feed(b'['), Decode::Text(" [[]".to_owned()));
    assert_eq!(decoder.feed(b'A'), Decode::Text(" [A]\r\n".to_owned()));
    assert!(!decoder.in_escape);
}

#[test]
fn overlong_sequence_is_forced_closed() {
    let mut decoder = KeyProbeDecoder::default();
    assert_eq!(decoder.feed(0x1B), Decode::Text("ESC".to_owned()));
    assert_eq!(decoder.feed(b'['), Decode::Text(" [[]".to_owned()));
    for _ in 0..31 {
        let part = decoder.feed(b'0');
        assert!(matches!(part, Decode::Text(_)));
    }
    assert!(!decoder.in_escape, "31 non-final bytes must hit the cap");
    assert_eq!(decoder.feed(b'A'), Decode::Text(" [A]\r\n".to_owned()));
}

#[test]
fn switch_mode_writes_the_protocol_bytes_and_banner() {
    let mut out = Vec::new();
    switch_mode(&mut out, &ProbeMode::Legacy).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("\x1b[>4;0m"), "legacy reset: {text:?}");
    assert!(text.contains("Mode: LEGACY"), "legacy banner: {text:?}");

    let mut out = Vec::new();
    switch_mode(&mut out, &ProbeMode::Kitty).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("\x1b[>4;0m"), "kitty reset: {text:?}");
    assert!(text.contains("\x1b[>1u"), "kitty push: {text:?}");
    assert!(text.contains("Mode: KITTY"), "kitty banner: {text:?}");

    let mut out = Vec::new();
    switch_mode(&mut out, &ProbeMode::ModifyOtherKeys).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("\x1b[>4;2m"), "modifyOtherKeys: {text:?}");
    assert!(
        text.contains("Mode: modifyOtherKeys 2"),
        "modifyOtherKeys banner: {text:?}"
    );
}
