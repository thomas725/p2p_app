#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction,
    clippy::used_underscore_binding,
    clippy::significant_drop_tightening
)]

use super::*;
use serial_test::serial;

fn attachment() -> crate::mobile_node::MobileAttachment {
    crate::mobile_node::MobileAttachment {
        file_id: "abc123".to_string(),
        name: "notes.txt".to_string(),
        size: 2048,
        size_label: "2 KiB".to_string(),
        chip: "[file] notes.txt (2 KiB)".to_string(),
        mime: None,
    }
}

#[test]
fn format_time_hhmm_extracts_time_or_returns_original() {
    assert_eq!(format_time_hhmm("2026-12-06 14:23:45"), "14:23");
    assert_eq!(format_time_hhmm("2024-06-15 09:05:00"), "09:05");
    assert_eq!(format_time_hhmm("short"), "short");
}

#[test]
fn reply_sender_label_prefers_nickname_then_short_peer_id_then_me() {
    assert_eq!(
        reply_sender_label(Some("Alice"), Some("1234567890abcdef")),
        "Alice"
    );
    assert_eq!(
        reply_sender_label(None, Some("1234567890abcdef")),
        "90abcdef"
    );
    assert_eq!(reply_sender_label(None, None), "Me");
}

#[test]
fn name_origin_prefers_local_then_received_then_generated() {
    let local = name_origin(Some("Local".to_owned()), Some("Remote".to_owned()));
    assert_eq!(local.label, "Local nickname");
    assert_eq!(local.detail, "You set this nickname for the peer.");

    let received = name_origin(None, Some("Remote".to_owned()));
    assert_eq!(received.label, "Received nickname");
    assert_eq!(
        received.detail,
        "Announced by the peer. (Receipt time is not tracked.)"
    );

    let generated = name_origin(None, None);
    assert_eq!(generated.label, "Generated petname");
    assert_eq!(
        generated.detail,
        "No nickname was known, so a petname was assigned locally."
    );

    // Presence follows Option::is_some() (FRB/web callers send null for
    // absent), so an explicit empty string is still treated as present.
    let empty_local = name_origin(Some(String::new()), None);
    assert_eq!(empty_local.label, "Local nickname");
}

#[test]
fn message_sender_label_prefers_nickname_then_peer_tail_then_me() {
    assert_eq!(
        message_sender_label(
            Some("Alice".to_owned()),
            Some("1234567890abcdef".to_owned()),
            false,
        ),
        "Alice"
    );
    assert_eq!(
        message_sender_label(None, Some("1234567890abcdef".to_owned()), false),
        "90abcdef"
    );
    // Own rows prefer "Me" over peer tail.
    assert_eq!(
        message_sender_label(None, Some("1234567890abcdef".to_owned()), true),
        "Me"
    );
    assert_eq!(message_sender_label(None, None, true), "Me");
    assert_eq!(message_sender_label(None, None, false), "Unknown");
    // Empty string is preserved as an explicit nickname value (presence semantics).
    assert_eq!(
        message_sender_label(
            Some(String::new()),
            Some("1234567890abcdef".to_owned()),
            false
        ),
        ""
    );
}

#[test]
fn quoted_header_canonicalizes_reply_fields() {
    let header = quoted_header(crate::reply::ReplyRef {
        msg_id: "m1".to_string(),
        sender: " Alice  ".to_string(),
        preview: "  hello\nworld  ".to_string(),
    });
    assert_eq!(header, "↳ Alice: hello world");
}

#[test]
fn reply_draft_quotes_the_canonical_chip() {
    let file_only = reply_draft(
        Some("file-1".to_string()),
        Some("Alice".to_string()),
        Some("peer-abc".to_string()),
        String::new(),
        Some(attachment()),
    )
    .expect("file-only draft");
    assert_eq!(file_only.msg_id, "file-1");
    assert_eq!(file_only.sender, "Alice");
    assert_eq!(file_only.preview, "[file] notes.txt (2 KiB)");

    let mixed = reply_draft(
        Some("file-2".to_string()),
        Some("Alice".to_string()),
        Some("peer-abc".to_string()),
        "see attached".to_string(),
        Some(attachment()),
    )
    .expect("mixed draft");
    assert_eq!(mixed.preview, "see attached [file] notes.txt (2 KiB)");
}

#[test]
fn reply_draft_resolves_sender_and_bounds_preview() {
    let own = reply_draft(
        Some("own-1".to_string()),
        Some("Alice (abc)".to_string()),
        None,
        "my earlier note".to_string(),
        None,
    )
    .expect("own draft");
    assert_eq!(own.sender, "Alice (abc)");

    let fallback = reply_draft(
        Some("own-2".to_string()),
        None,
        None,
        "hello".to_string(),
        None,
    )
    .expect("fallback draft");
    assert_eq!(fallback.sender, "Me");

    // An unnamed peer freezes the same short-id tail the TUI transcript tag
    // uses, so a quote captured in either frontend reads the same.
    let peer = reply_draft(
        Some("peer-1".to_string()),
        None,
        Some("abcdefghijklmn".to_string()),
        "  many\t words   here ".to_string(),
        None,
    )
    .expect("peer draft");
    assert_eq!(peer.sender, "ghijklmn");
    assert_eq!(peer.preview, "many words here");

    let long = reply_draft(Some("long-1".to_string()), None, None, "x".repeat(81), None)
        .expect("long draft");
    assert_eq!(long.preview, format!("{}…", "x".repeat(80)));
}

#[test]
fn reply_draft_requires_a_stable_wire_id() {
    assert!(reply_draft(None, None, None, "hello".to_string(), None).is_none());
    assert!(reply_draft(Some(String::new()), None, None, "hello".to_string(), None,).is_none());
}

#[test]
#[serial(db)]
fn device_info_from_uses_canonical_display_name() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("device_info.sqlite");
    crate::reset_db_url();
    crate::db::set_db_url(&db_path.to_string_lossy());
    crate::init_database().expect("init db");

    let peer_id = "peer-bound-device";
    crate::save_peer(peer_id, &[]).expect("save peer");
    crate::set_peer_local_nickname(peer_id, "Laptop").expect("set local nickname");

    let info = device_info_from(crate::generated::models_queryable::DeviceBinding {
        claim_id: "claim-1".to_string(),
        user_id: "user-1".to_string(),
        peer_id: peer_id.to_string(),
        device_pubkey: vec![1, 2, 3],
        claim: Vec::new(),
        bound_at: chrono::NaiveDate::from_ymd_opt(2026, 9, 25)
            .and_then(|date| date.and_hms_opt(10, 0, 0))
            .expect("valid bound_at"),
        revoked_at: None,
    });

    assert_eq!(info.peer_id, peer_id);
    assert_eq!(
        info.display_name,
        format!("Laptop ({})", crate::fmt::peer_id_suffix(peer_id))
    );
}

#[test]
#[serial(db)]
fn init_mobile_database_uses_supplied_path() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("mobile.sqlite");
    crate::reset_db_url();

    let status = init_mobile_database(db_path.to_string_lossy().into_owned()).expect("mobile init");

    assert_eq!(status.database_url, db_path.to_string_lossy());
    assert_ne!(status.local_peer_id, "");
    assert!(db_path.exists());
}

#[test]
#[serial(db)]
fn init_mobile_database_creates_missing_parent_dirs() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    // Simulate Android: nested `databases` folder does not exist yet.
    let db_path = dir.path().join("databases").join("p2p.db");
    assert!(!db_path.parent().unwrap().exists());
    crate::reset_db_url();

    init_mobile_database(db_path.to_string_lossy().into_owned()).expect("mobile init");

    assert!(db_path.exists());
}

#[test]
#[serial(db)]
fn get_mobile_peer_status_returns_current_state() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("status_test.sqlite");
    let db_url = db_path.to_string_lossy().into_owned();
    crate::reset_db_url();
    crate::db::set_db_url(&db_url);

    init_mobile_database(db_url).expect("mobile init");

    let status = get_mobile_peer_status().expect("peer status");
    assert_eq!(status.database_url, db_path.to_string_lossy());
    assert_ne!(status.local_peer_id, "");
}

#[test]
fn test_mobile_init_status_clone_debug() {
    let s = MobileInitStatus {
        database_url: "db.sqlite".into(),
        local_peer_id: "peer1".into(),
    };
    let cloned = s.clone();
    assert_eq!(cloned.database_url, "db.sqlite");
    assert_eq!(cloned.local_peer_id, "peer1");
    let _ = format!("{s:?}");
}

#[test]
fn test_mobile_peer_status_clone_debug() {
    let s = MobilePeerStatus {
        database_url: "db.sqlite".into(),
        local_peer_id: "peer1".into(),
        self_nickname: Some("Alice".into()),
    };
    let cloned = s.clone();
    assert_eq!(cloned.self_nickname.as_deref(), Some("Alice"));
    let _ = format!("{s:?}");
}

#[test]
fn test_is_at_bottom() {
    // scroll_offset >= total - visible  => at bottom
    assert!(is_at_bottom(95, 100, 10)); // 95 >= 90 => true
    assert!(!is_at_bottom(89, 100, 10)); // 89 >= 90 => false
    assert!(is_at_bottom(100, 100, 10)); // 100 >= 90 => true
    assert!(!is_at_bottom(0, 100, 10)); // 0 >= 90 => false

    // Edge cases
    assert!(is_at_bottom(5, 5, 10)); // 5 >= 0 => true (total <= visible)
    assert!(is_at_bottom(0, 0, 0)); // 0 >= 0 => true (empty)
}

fn sample_contact(
    id: &str,
    name: &str,
    last_seen: &str,
    first_seen: &str,
    dm: i64,
    br: i64,
) -> ContactSortInput {
    ContactSortInput {
        contact_id: id.to_string(),
        display_name: name.to_string(),
        last_seen: last_seen.to_string(),
        first_seen: first_seen.to_string(),
        dm_count: dm,
        broadcast_sent_to_peer: br,
    }
}

fn contact_ids(contacts: &[ContactSortInput]) -> Vec<&str> {
    contacts.iter().map(|c| c.contact_id.as_str()).collect()
}

#[test]
fn sort_contacts_last_seen_desc_with_contact_id_tiebreak() {
    let contacts = vec![
        sample_contact(
            "aaa",
            "alpha",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            1,
            2,
        ),
        sample_contact(
            "bbb",
            "beta",
            "2024-01-01 10:00:00",
            "2024-01-01 08:00:00",
            1,
            1,
        ),
        sample_contact(
            "ccc",
            "gamma",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            3,
            0,
        ),
    ];
    let sorted = sort_contacts(contacts, 3, false);
    assert_eq!(contact_ids(&sorted), vec!["bbb", "ccc", "aaa"]);
}

#[test]
fn sort_contacts_name_asc_is_case_insensitive() {
    let contacts = vec![
        sample_contact(
            "bbb",
            "Zulu",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            0,
            0,
        ),
        sample_contact(
            "aaa",
            "alpha",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            0,
            0,
        ),
        sample_contact(
            "ccc",
            "Bravo",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            0,
            0,
        ),
    ];
    let sorted = sort_contacts(contacts, 0, true);
    assert_eq!(contact_ids(&sorted), vec!["aaa", "ccc", "bbb"]);
}

#[test]
fn sort_contacts_count_columns_unchanged_by_unrelated_columns() {
    let contacts = vec![
        sample_contact(
            "aaa",
            "A",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            3,
            5,
        ),
        sample_contact(
            "bbb",
            "B",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            1,
            9,
        ),
        sample_contact(
            "ccc",
            "C",
            "2024-01-01 09:00:00",
            "2024-01-01 08:00:00",
            2,
            1,
        ),
    ];
    let by_dm = sort_contacts(contacts.clone(), 1, true);
    assert_eq!(contact_ids(&by_dm), vec!["bbb", "ccc", "aaa"]);
    let by_br = sort_contacts(contacts.clone(), 2, false);
    assert_eq!(contact_ids(&by_br), vec!["bbb", "aaa", "ccc"]);
    let unknown = sort_contacts(contacts, 99, true);
    assert_eq!(contact_ids(&unknown), vec!["aaa", "bbb", "ccc"]);
}

#[test]
#[serial(db)]
fn get_peers_with_stats_returns_peers_and_counts() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("peers_stats.sqlite");
    crate::reset_db_url();
    crate::db::set_db_url(&db_path.to_string_lossy());
    crate::init_database().expect("init db");

    let peer_id = "peerA";
    crate::save_peer(peer_id, &[]).expect("save peer");
    crate::set_peer_received_nickname(peer_id, "Announced").expect("set received nick");
    crate::set_peer_local_nickname(peer_id, "Local").expect("set local nick");
    crate::save_message("dm", Some(peer_id), "dm-topic", true, Some("me")).expect("save dm");
    crate::peers::record_broadcast_recipients("b1", &[peer_id.to_string()])
        .expect("record recipient");

    let rows = get_peers_with_stats().expect("peers with stats");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].peer_id, peer_id);
    assert_eq!(rows[0].broadcast_sent_to_peer, 1);
    assert_eq!(rows[0].dm_count, 1);
    assert_eq!(rows[0].nickname.as_deref(), Some("Announced"));
    assert_eq!(rows[0].local_nickname.as_deref(), Some("Local"));
    assert_ne!(rows[0].display_name, "");
}

#[test]
#[serial(db)]
fn get_contacts_with_stats_collapses_user_devices() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("contacts_stats.sqlite");
    crate::reset_db_url();
    crate::db::set_db_url(&db_path.to_string_lossy());
    crate::init_database().expect("init db");

    let account_key = libp2p_identity::Keypair::generate_ed25519();
    let user_id = "alice";
    crate::identity::save_user(
        user_id,
        &account_key.public().encode_protobuf(),
        Some(user_id),
        Some(user_id),
    )
    .expect("save user");
    for (peer_id, claim_id) in [("dev-A", "claim-A"), ("dev-B", "claim-B")] {
        let device_pubkey = account_key.public().encode_protobuf();
        let mut message = Vec::new();
        message.extend_from_slice(user_id.as_bytes());
        message.extend_from_slice(&device_pubkey);
        message.extend_from_slice(claim_id.as_bytes());
        let claim = account_key.sign(&message).expect("sign claim");
        crate::peers::save_peer(peer_id, &[]).expect("save peer");
        crate::identity::save_device_binding(
            user_id,
            peer_id,
            &device_pubkey,
            claim_id,
            &claim,
            None,
        )
        .expect("save binding");
    }
    crate::save_message("dm-1", None, "dm-topic", true, Some("dev-A")).expect("save dm");
    crate::peers::record_broadcast_recipients("b1", &["dev-B".to_string()])
        .expect("record recipient");

    let rows = get_contacts_with_stats().expect("contacts with stats");
    assert_eq!(rows.len(), 1, "both devices collapse into one user row");
    let row = &rows[0];
    assert!(row.is_user);
    assert_eq!(row.contact_id, user_id);
    assert_eq!(row.device_count, 2);
    assert_eq!(row.dm_count, 1);
    assert_eq!(row.broadcast_sent_to_peer, 1);
    assert_eq!(row.device_rows.len(), 2);
}

#[test]
fn sort_peer_ids_is_lexicographic() {
    let ids = vec!["zeta".to_string(), "alpha".to_string(), "mu".to_string()];
    let sorted = sort_peer_ids(ids);
    assert_eq!(sorted, vec!["alpha", "mu", "zeta"]);
}

#[test]
fn sort_devices_orders_by_peer_then_bound_at() {
    let make = |peer: &str, bound: &str| MobileDeviceInfo {
        claim_id: format!("claim-{peer}"),
        user_id: "user-1".to_string(),
        peer_id: peer.to_string(),
        display_name: peer.to_string(),
        device_pubkey: vec![],
        bound_at: bound.to_string(),
    };
    let devices = vec![
        make("peer-b", "2024-01-02 00:00:00"),
        make("peer-a", "2024-01-03 00:00:00"),
        make("peer-a", "2024-01-01 00:00:00"),
        make("peer-b", "2024-01-01 00:00:00"),
    ];
    let sorted = sort_devices(devices);
    let keys: Vec<(&str, &str)> = sorted
        .iter()
        .map(|d| (d.peer_id.as_str(), d.bound_at.as_str()))
        .collect();
    assert_eq!(
        keys,
        vec![
            ("peer-a", "2024-01-01 00:00:00"),
            ("peer-a", "2024-01-03 00:00:00"),
            ("peer-b", "2024-01-01 00:00:00"),
            ("peer-b", "2024-01-02 00:00:00"),
        ]
    );
}

#[test]
fn filter_contacts_empty_query_returns_all() {
    let c = vec![ContactFilterInput {
        contact_id: "u1".to_string(),
        contact_display_name: "Alice".to_string(),
        device_peer_ids: vec!["p1".to_string()],
        device_display_names: vec!["Phone A".to_string()],
    }];
    let out = filter_contacts(c.clone(), "   ".to_string());
    assert_eq!(out, c);
}

#[test]
fn filter_contacts_matches_any_field_case_insensitive() {
    let c = vec![
        ContactFilterInput {
            contact_id: "u1".to_string(),
            contact_display_name: "Alice".to_string(),
            device_peer_ids: vec!["peer-abc".to_string()],
            device_display_names: vec!["Phone A".to_string()],
        },
        ContactFilterInput {
            contact_id: "u2".to_string(),
            contact_display_name: "Bob".to_string(),
            device_peer_ids: vec!["peer-xyz".to_string()],
            device_display_names: vec!["Tablet".to_string()],
        },
    ];
    // match by device display name
    let out = filter_contacts(c.clone(), "tablet".to_string());
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].contact_id, "u2");
    // match by peer id
    let out = filter_contacts(c.clone(), "ABC".to_string());
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].contact_id, "u1");
    // match by contact display name
    let out = filter_contacts(c.clone(), "ali".to_string());
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].contact_id, "u1");
    // no match
    let out = filter_contacts(c, "zzz".to_string());
    assert!(out.is_empty());
}

#[test]
fn parse_location_interval_trims_and_rejects_garbage() {
    assert_eq!(parse_location_interval("  42  "), 42);
    assert_eq!(parse_location_interval("abc"), -1);
    assert_eq!(parse_location_interval(""), -1);
}

#[test]
fn preview_line_collapses_whitespace_and_bounds() {
    assert_eq!(preview_line("  a   b  "), "a b");
    let long = "x".repeat(100);
    let out = preview_line(&long);
    assert_eq!(out.chars().count(), 81); // 80 + ellipsis
    assert!(out.ends_with('…'));
}

#[test]
fn preview_line_collapses_unicode_whitespace() {
    assert_eq!(preview_line("  café   world  "), "café world");
}

#[test]
fn short_id_tail_matches_fmt_rule() {
    assert_eq!(short_id_tail("12D3KooWHashABCD1234", 8), "ABCD1234");
    assert_eq!(short_id_tail("abc", 8), "abc");
}


#[test]
fn edited_marker_matches_canonical_label() {
    assert_eq!(edited_marker(), "(edited)");
}

#[test]
fn format_logs_for_copy_joins_lines_and_skips_empty_buffer() {
    assert_eq!(format_logs_for_copy(Vec::new()), None);
    assert_eq!(
        format_logs_for_copy(vec!["a".to_string(), "b".to_string()]).as_deref(),
        Some("a\nb")
    );
}

#[test]
fn format_clipboard_message_uses_sender_quote_edited_and_timestamp() {
    let plain = format_clipboard_message(FormatClipboardMessageParams {
        sender_nickname: Some("Alice".to_string()),
        peer_id: Some("peer-1".to_string()),
        content: "hello".to_string(),
        timestamp: "12:34".to_string(),
        ..Default::default()
    });
    assert_eq!(plain, "Alice\nhello\n12:34");

    let reply = crate::ReplyRef::new("m1".to_string(), "Bob".to_string(), "hi");
    let edited = format_clipboard_message(FormatClipboardMessageParams {
        peer_id: Some("peer-1".to_string()),
        is_own: true,
        content: "updated".to_string(),
        edited: true,
        timestamp: "12:35".to_string(),
        reply: Some(reply),
        ..Default::default()
    });
    assert_eq!(edited, "Me\n↳ Bob: hi\nupdated (edited)\n12:35");

    let unknown = format_clipboard_message(FormatClipboardMessageParams {
        content: "hi".to_string(),
        timestamp: "09:00".to_string(),
        ..Default::default()
    });
    assert_eq!(unknown, "Unknown\nhi\n09:00");

    let already_marked = format_clipboard_message(FormatClipboardMessageParams {
        sender_nickname: Some("Alice".to_string()),
        content: "hello (edited)".to_string(),
        edited: true,
        timestamp: "12:36".to_string(),
        ..Default::default()
    });
    assert_eq!(already_marked, "Alice\nhello (edited)\n12:36");

    let with_attachment = format_clipboard_message(FormatClipboardMessageParams {
        sender_nickname: Some("Alice".to_string()),
        content: String::new(),
        timestamp: "12:37".to_string(),
        attachment_name: Some("notes.txt".to_string()),
        attachment_size: Some(2048),
        ..Default::default()
    });
    assert_eq!(with_attachment, "Alice\n[file] notes.txt (2 KiB)\n12:37");

    let with_text_and_attachment = format_clipboard_message(FormatClipboardMessageParams {
        sender_nickname: Some("Alice".to_string()),
        content: "see this".to_string(),
        timestamp: "12:38".to_string(),
        attachment_name: Some("notes.txt".to_string()),
        attachment_size: Some(2048),
        ..Default::default()
    });
    assert_eq!(
        with_text_and_attachment,
        "Alice\nsee this [file] notes.txt (2 KiB)\n12:38"
    );
}
