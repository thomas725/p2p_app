//! Integration coverage for small formatting/helper functions.

use p2p_app::files::{
    MessageAttachment, file_chip, format_file_size, hash_bytes, is_valid_file_id, total_chunks,
};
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

#[test]
fn first_run_setup_notice_mentions_settings_and_modes() {
    let msg = p2p_app::fmt::first_run_setup_notice();
    assert!(msg.contains("Settings"));
    assert!(msg.contains("Off/Public/Private"));
    assert!(msg.contains("encryption mode"));
}

#[test]
fn dht_mode_subtitle_covers_modes() {
    assert!(p2p_app::fmt::dht_mode_subtitle("off").contains("disable DHT"));
    assert!(p2p_app::fmt::dht_mode_subtitle("private").contains("Private"));
    assert!(p2p_app::fmt::dht_mode_subtitle("public").contains("public IPFS DHT"));
    // Case-insensitive, like DhtMode::parse.
    assert!(p2p_app::fmt::dht_mode_subtitle(" OFF ").contains("disable DHT"));
    assert!(p2p_app::fmt::dht_mode_subtitle("Private").contains("Private"));
}

#[test]
fn dht_mode_label_covers_modes() {
    assert_eq!(p2p_app::fmt::dht_mode_label("off"), "Off");
    assert_eq!(p2p_app::fmt::dht_mode_label("private"), "Private");
    assert_eq!(p2p_app::fmt::dht_mode_label("public"), "Public");
    assert_eq!(p2p_app::fmt::dht_mode_label(" OFF "), "Off");
}

#[test]
fn dht_mode_label_and_subtitle_cover_all_modes() {
    for mode in ["off", "public", "private"] {
        let label = p2p_app::fmt::dht_mode_label(mode);
        let subtitle = p2p_app::fmt::dht_mode_subtitle(mode);
        assert!(subtitle.starts_with(label));
    }
}

#[test]
fn hash_bytes_and_valid_file_id_match() {
    let id = hash_bytes(b"hello");
    assert!(is_valid_file_id(&id));
    assert_eq!(id.len(), 64);
    assert!(!is_valid_file_id("not-a-hash"));
}

#[test]
fn total_chunks_rounds_up() {
    assert_eq!(total_chunks(0), 0);
    assert_eq!(total_chunks(1), 1);
    assert_eq!(total_chunks(1024 * 1024), 1);
    assert_eq!(total_chunks(1024 * 1024 + 1), 2);
}

#[test]
fn format_file_size_uses_binary_units() {
    assert_eq!(format_file_size(512), "512 B");
    assert_eq!(format_file_size(1024), "1 KiB");
}

#[test]
fn file_chip_matches_shared_format() {
    let attachment = MessageAttachment {
        file_id: "abc".to_string(),
        name: "photo.png".to_string(),
        size: 2048,
        mime: Some("image/png".to_string()),
    };
    assert_eq!(file_chip(&attachment), "[file] photo.png (2 KiB)");
}
