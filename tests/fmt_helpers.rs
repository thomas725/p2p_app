//! Integration coverage for small fmt/mobile formatting helpers.

use p2p_app::fmt::{
    format_ping_loss, format_rtt, now_timestamp, parse_last_seen_ms, peer_id_suffix, short_id_tail,
    short_peer_id, to_lower_hex,
};
use p2p_app::mobile_api::format_time_hhmm;

#[test]
fn to_lower_hex_formats_bytes() {
    assert_eq!(to_lower_hex(&[0x0a, 0xff, 0x00]), "0aff00");
}

#[test]
fn id_shortening_uses_tail_rules() {
    assert_eq!(short_peer_id("0123456789abcdef"), "89abcdef");
    assert_eq!(peer_id_suffix("0123456789abcdef"), "def");
    assert_eq!(short_id_tail("abcdef", 3), "def");
    assert_eq!(short_id_tail("ab", 3), "ab");
}

#[test]
fn now_timestamp_is_parseable() {
    let ts = now_timestamp();
    assert!(parse_last_seen_ms(&ts) > 0);
}

#[test]
fn ping_formatters_match_shared_rules() {
    assert_eq!(format_rtt(None), "n/a");
    assert_eq!(format_ping_loss(0, 0), "n/a");
    assert_eq!(format_ping_loss(1, 4), "25% (1/4)");
}

#[test]
fn parse_last_seen_ms_accepts_space_and_t_separator() {
    let a = parse_last_seen_ms("2026-01-02 03:04:05");
    let b = parse_last_seen_ms("2026-01-02T03:04:05");
    assert!(a > 0);
    assert_eq!(a, b);
}

#[test]
fn parse_last_seen_ms_returns_zero_on_invalid_input() {
    assert_eq!(parse_last_seen_ms(""), 0);
    assert_eq!(parse_last_seen_ms("not-a-time"), 0);
}

#[test]
fn format_time_hhmm_formats_and_falls_back() {
    assert_eq!(format_time_hhmm("2026-01-02 03:04:05"), "03:04");
    let _ = format_time_hhmm("bad");
}
