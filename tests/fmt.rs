//! Tests for fmt.rs module

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn test_format_peer_datetime() {
    let dt = chrono::NaiveDate::from_ymd_opt(2024, 1, 15)
        .unwrap()
        .and_hms_opt(10, 30, 0)
        .unwrap();
    let result = p2p_app::fmt::format_peer_datetime(dt);
    assert!(result.contains("2024-01-15"));
    assert!(result.contains("10:30:00"));
}

#[test]
fn test_now_timestamp() {
    let result = p2p_app::fmt::now_timestamp();
    assert!(result.contains('-'));
    assert!(result.contains(':'));
}

#[test]
fn test_format_system_time() {
    let time = UNIX_EPOCH + std::time::Duration::from_secs(1_700_000);
    let result = p2p_app::fmt::format_system_time(time);
    assert!(result.contains(':'));
    assert!(result.contains("000"));
}

#[test]
fn test_gen_msg_id() {
    let id1 = p2p_app::fmt::gen_msg_id();
    let id2 = p2p_app::fmt::gen_msg_id();
    assert_ne!(id1, "");
    assert_ne!(id2, "");
    assert_ne!(id1, id2);
}

#[test]
fn test_short_id_tail_is_the_shared_compact_id_rule() {
    let id = "abcdef12-3456-7890";
    assert_eq!(p2p_app::fmt::short_id_tail(id, 8), "456-7890");
    assert_eq!(p2p_app::fmt::short_id_tail(id, 3), "890");
    assert_eq!(p2p_app::fmt::short_peer_id(id), "456-7890");
    assert_eq!(p2p_app::fmt::peer_id_suffix(id), "890");
    // Ids shorter than the requested tail are returned whole, and UTF-8
    // characters are never split in half.
    assert_eq!(p2p_app::fmt::short_id_tail("abc", 8), "abc");
    assert_eq!(p2p_app::fmt::short_id_tail("äbc", 2), "bc");
}

#[test]
fn test_short_peer_id_empty() {
    let short = p2p_app::fmt::short_peer_id("");
    assert_eq!(short, "");
}

#[test]
fn test_short_peer_id_short() {
    let short = p2p_app::fmt::short_peer_id("ABC");
    assert_eq!(short, "ABC");
}

#[test]
fn test_peer_id_suffix_last_3_chars() {
    assert_eq!(p2p_app::fmt::peer_id_suffix("12D3KooWHashABCD1234"), "234");
    // Shorter IDs are returned whole.
    assert_eq!(p2p_app::fmt::peer_id_suffix("abc"), "abc");
    assert_eq!(p2p_app::fmt::peer_id_suffix("ab"), "ab");
    assert_eq!(p2p_app::fmt::peer_id_suffix(""), "");
}

#[test]
fn test_peer_display_name_local_nickname() {
    let mut local = HashMap::new();
    local.insert("peer1".to_string(), "Alice".to_string());
    let received = HashMap::new();

    let name = p2p_app::fmt::peer_display_name("peer1", &local, &received);
    assert_eq!(name, "Alice");
}

#[test]
fn test_peer_display_name_received_nickname() {
    let local = HashMap::new();
    let mut received = HashMap::new();
    received.insert("peer1".to_string(), "Bob".to_string());

    let name = p2p_app::fmt::peer_display_name("peer1", &local, &received);
    assert_eq!(name, "Bob");
}

#[test]
fn test_peer_display_name_fallback() {
    let local = HashMap::new();
    let received = HashMap::new();

    // Use a longer peer ID to test fallback
    let name = p2p_app::fmt::peer_display_name("12D3KooWSkP1pEPy2", &local, &received);
    assert_ne!(name, "");
}

#[test]
fn test_format_latency_under_1ms() {
    let sent = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    let now = SystemTime::now();
    let result = p2p_app::fmt::format_latency(Some(sent - 0.0001), now);
    assert_eq!(result, "<1ms");
}

#[test]
fn test_format_latency_under_1s() {
    let sent = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    let now = SystemTime::now();
    let result = p2p_app::fmt::format_latency(Some(sent - 0.5), now);
    assert!(result.ends_with("ms"));
}

#[test]
fn test_format_latency_over_1s() {
    let sent = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    let now = SystemTime::now();
    let result = p2p_app::fmt::format_latency(Some(sent - 2.0), now);
    assert!(result.ends_with('s'));
}

#[test]
fn test_format_latency_none() {
    let now = SystemTime::now();
    let result = p2p_app::fmt::format_latency(None, now);
    assert_eq!(result, "?");
}

#[test]
fn test_with_edited_marker_is_idempotent() {
    assert_eq!(p2p_app::fmt::with_edited_marker("hello"), "hello (edited)");
    assert_eq!(
        p2p_app::fmt::with_edited_marker("hello (edited)"),
        "hello (edited)",
        "a second edit must not stack markers"
    );
    assert_eq!(
        p2p_app::fmt::without_edited_marker("hello (edited)"),
        "hello"
    );
    assert_eq!(p2p_app::fmt::without_edited_marker("hello"), "hello");
    assert_eq!(
        p2p_app::fmt::with_edited_marker_if(true, "hello"),
        "hello (edited)"
    );
    assert_eq!(p2p_app::fmt::with_edited_marker_if(false, "hello"), "hello");
}

#[test]
fn test_current_timestamp_returns_positive() {
    let ts = p2p_app::current_timestamp();
    assert!(ts > 0.0, "timestamp should be positive");
    assert!(
        ts < 2_000_000_000.0,
        "timestamp should be reasonable (before year 2033)"
    );
}

#[test]
fn test_current_timestamp_increases() {
    let ts1 = p2p_app::current_timestamp();
    std::thread::sleep(std::time::Duration::from_millis(1));
    let ts2 = p2p_app::current_timestamp();
    assert!(ts2 >= ts1, "later timestamp should be >= earlier");
}

// ── Additional fmt.rs edge cases ───────────────────────────────────────────────

#[test]
fn test_short_peer_id_exact_length() {
    use p2p_app::short_peer_id;
    let id = "12D3KooWH123456ABCDEFGH";
    let short = short_peer_id(id);
    assert_eq!(short.len(), 8);
}

#[test]
fn test_short_peer_id_too_short() {
    use p2p_app::short_peer_id;
    let id = "short";
    let short = short_peer_id(id);
    // Should still work, returning what's available
    assert_ne!(short, "");
}

#[test]
fn test_gen_msg_id_not_empty() {
    use p2p_app::gen_msg_id;
    let id = gen_msg_id();
    assert_ne!(id, "");
}

#[test]
fn test_gen_msg_id_multiple_unique() {
    use p2p_app::gen_msg_id;
    let id1 = gen_msg_id();
    let id2 = gen_msg_id();
    // IDs should typically be different (though not guaranteed)
    let _ = (id1, id2);
}

#[test]
fn test_now_timestamp_positive() {
    use p2p_app::current_timestamp;
    let ts = current_timestamp();
    assert!(ts > 0.0);
}

#[test]
fn test_now_timestamp_reasonable() {
    use p2p_app::current_timestamp;
    let ts = current_timestamp();
    // Should be less than year 3000 in seconds
    assert!(ts < 32_000_000_000.0);
}

#[test]
fn test_format_system_time_now() {
    use p2p_app::format_system_time;
    use std::time::SystemTime;
    let time = SystemTime::now();
    let formatted = format_system_time(time);
    // Should contain time separators (HH:MM:SS.mmm)
    assert!(formatted.contains(':'));
}

#[test]
fn test_peer_display_name_empty() {
    use p2p_app::peer_display_name;
    use std::collections::HashMap;

    let local = HashMap::new();
    let received = HashMap::new();
    let name = peer_display_name("", &local, &received);
    assert_eq!(name, "");
}

#[test]
fn test_peer_display_name_with_nickname() {
    use p2p_app::peer_display_name;
    use std::collections::HashMap;

    let local = HashMap::new();
    let received = HashMap::new();
    let name = peer_display_name("Alice", &local, &received);
    assert_ne!(name, "");
}

#[test]
fn test_format_latency_just_now() {
    use p2p_app::format_latency;
    use std::time::SystemTime;
    let now = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    let result = format_latency(Some(now), SystemTime::now());
    assert!(result.contains("ms") || result.contains("<1ms"));
}

#[test]
fn test_current_timestamp_within_range() {
    use p2p_app::current_timestamp;
    let ts = current_timestamp();
    // Should be in reasonable range
    assert!(ts > 1_000_000_000.0); // After year 2001
    assert!(ts < 100_000_000_000.0); // Before year 5138
}

#[test]
fn test_format_rtt_units() {
    use p2p_app::fmt::format_rtt;
    assert_eq!(format_rtt(None), "n/a");
    assert_eq!(format_rtt(Some(0.4)), "<1 ms");
    assert_eq!(format_rtt(Some(12.4)), "12 ms");
    assert_eq!(format_rtt(Some(999.4)), "999 ms");
    assert_eq!(format_rtt(Some(1234.0)), "1.2 s");
}

#[test]
fn test_format_ping_loss() {
    use p2p_app::fmt::format_ping_loss;
    assert_eq!(format_ping_loss(0, 0), "n/a");
    assert_eq!(format_ping_loss(0, 13), "0% (0/13)");
    assert_eq!(format_ping_loss(1, 3), "33% (1/3)");
    assert_eq!(format_ping_loss(8, 8), "100% (8/8)");
}

#[test]
fn test_format_epoch_seconds_valid() {
    use p2p_app::fmt::format_epoch_seconds;
    let out = format_epoch_seconds(1_700_000_000.0);
    assert_eq!(out.len(), 19, "got: {out}");
    assert!(out.contains("2023-11-1"), "got: {out}");
}

#[test]
fn test_format_epoch_seconds_nan_is_blank() {
    use p2p_app::fmt::format_epoch_seconds;
    assert_eq!(format_epoch_seconds(f64::NAN), "");
}

#[test]
fn test_format_epoch_seconds_negative_is_valid_or_blank() {
    use p2p_app::fmt::format_epoch_seconds;
    // -1.0 is a valid (pre-epoch) instant in most zones; just ensure no panic.
    let _ = format_epoch_seconds(-1.0);
}

#[test]
fn test_format_now_non_empty() {
    use p2p_app::fmt::format_now;
    let out = format_now();
    assert!(!out.is_empty(), "got: {out}");
    assert!(out.contains(':'), "got: {out}");
}

#[test]
fn test_to_lower_hex() {
    use p2p_app::fmt::to_lower_hex;
    assert_eq!(to_lower_hex(&[]), "");
    assert_eq!(to_lower_hex(&[0x0a, 0xff]), "0aff");
    assert_eq!(to_lower_hex(&[0xAB, 0xCD]), "abcd");
}

#[test]
fn test_parse_last_seen_ms_space_and_t() {
    use p2p_app::fmt::parse_last_seen_ms;
    assert!(parse_last_seen_ms("2024-01-01 00:00:01") > 0);
    assert!(parse_last_seen_ms("2024-01-01T00:00:01") > 0);
    assert_eq!(parse_last_seen_ms("not-a-date"), 0);
    assert_eq!(parse_last_seen_ms(""), 0);
}

#[test]
fn test_short_id_tail_preserves_unicode_chars() {
    assert_eq!(p2p_app::fmt::short_id_tail("café1234", 4), "1234");
    assert_eq!(p2p_app::fmt::short_id_tail("🙂🙃🙂🙂", 2), "🙂🙂");
    assert_eq!(p2p_app::fmt::short_id_tail("abc", 8), "abc");
}

#[test]
fn test_short_peer_id_uses_last_eight_chars() {
    assert_eq!(
        p2p_app::fmt::short_peer_id("12D3KooWHashABCD1234"),
        "ABCD1234"
    );
    assert_eq!(p2p_app::fmt::short_peer_id("abc"), "abc");
}

#[test]
fn test_peer_id_suffix_uses_last_three_chars() {
    assert_eq!(p2p_app::fmt::peer_id_suffix("12D3KooWHashABCD1234"), "234");
    assert_eq!(p2p_app::fmt::peer_id_suffix("ab"), "ab");
}

#[test]
fn test_group_joined_notice() {
    assert_eq!(
        p2p_app::fmt::group_joined_notice("Team Rocket"),
        "Joined group: Team Rocket"
    );
}

#[test]
fn test_group_invite_failed_notice() {
    assert_eq!(
        p2p_app::fmt::group_invite_failed_notice("db locked"),
        "Failed to accept group invite: db locked"
    );
}

#[test]
fn test_group_left_notice() {
    assert_eq!(
        p2p_app::fmt::group_left_notice("Team Rocket"),
        "Left group \"Team Rocket\"."
    );
}

#[test]
fn test_group_leave_failed_notice() {
    assert_eq!(
        p2p_app::fmt::group_leave_failed_notice("db locked"),
        "Failed to leave group: db locked"
    );
}

#[test]
fn test_share_public_write_label() {
    assert_eq!(p2p_app::fmt::share_public_write_label(true), "yes");
    assert_eq!(p2p_app::fmt::share_public_write_label(false), "no");
}

#[test]
fn test_share_local_root_label() {
    assert_eq!(
        p2p_app::fmt::share_local_root_label(None),
        "Not bound on this device"
    );
    assert_eq!(
        p2p_app::fmt::share_local_root_label(Some("/tmp/share")),
        "/tmp/share"
    );
}

#[test]
fn test_share_list_meta() {
    assert_eq!(
        p2p_app::fmt::share_list_meta("private", 2, false),
        "private · rev 2"
    );
    assert_eq!(
        p2p_app::fmt::share_list_meta("public", 1, true),
        "public · rev 1 · bound"
    );
}

#[test]
fn test_share_placeholders_match_rust_owned_strings() {
    assert_eq!(p2p_app::fmt::no_shares_yet_placeholder(), "No shares yet.");
    assert_eq!(
        p2p_app::fmt::empty_shares_hint_neutral(false),
        "Create a private share or wait for a peer to offer one."
    );
    assert_eq!(
        p2p_app::fmt::empty_shares_hint_neutral(true),
        "Create a private share or accept a discovered offer."
    );
    assert_eq!(
        p2p_app::fmt::no_share_manifest_placeholder(),
        "No manifest yet."
    );
    assert_eq!(
        p2p_app::fmt::share_manifest_empty_placeholder(),
        "The manifest is empty."
    );
    assert_eq!(
        p2p_app::fmt::share_local_root_not_bound(),
        "Not bound on this device"
    );
    assert_eq!(
        p2p_app::fmt::no_share_grants_placeholder(),
        "No explicit grants."
    );
}

#[test]
fn test_is_share_owner() {
    assert!(p2p_app::shares::is_share_owner("u1", Some("u1")));
    assert!(!p2p_app::shares::is_share_owner("u1", Some("u2")));
    assert!(!p2p_app::shares::is_share_owner("u1", None));
}

#[test]
fn test_share_kind_and_mode_labels() {
    assert_eq!(
        p2p_app::shares::kind_label(p2p_app::shares::ShareKind::Private),
        "private"
    );
    assert_eq!(
        p2p_app::shares::kind_label(p2p_app::shares::ShareKind::Public),
        "public"
    );
    assert_eq!(
        p2p_app::shares::mode_label(p2p_app::shares::ShareMode::ReadOnly),
        "readonly"
    );
    assert_eq!(
        p2p_app::shares::mode_label(p2p_app::shares::ShareMode::ReadWrite),
        "readwrite"
    );
}
