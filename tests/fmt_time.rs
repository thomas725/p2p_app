//! Integration coverage for canonical time parsing used by both frontends.

use p2p_app::fmt::parse_last_seen_ms;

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
