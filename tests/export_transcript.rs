//! Transcript-export integration tests: one Rust formatter, three scopes.

use p2p_app::export::chat_transcript_text;
use p2p_app::groups::GroupMessageMeta;
use p2p_app::messages::MessageMeta;
use p2p_app_test_support as test_utils;

fn meta(nickname: Option<&str>, sent_at: f64) -> MessageMeta {
    MessageMeta {
        sender_nickname: nickname.map(str::to_string),
        sent_at: Some(sent_at),
        ..MessageMeta::default()
    }
}

fn group_meta(nickname: Option<&str>, sent_at: f64) -> GroupMessageMeta {
    GroupMessageMeta {
        sender_nickname: nickname.map(str::to_string),
        sent_at: Some(sent_at),
        ..GroupMessageMeta::default()
    }
}

#[test]
fn broadcast_export_labels_senders_and_orders_oldest_first() {
    test_utils::with_test_db(|| {
        let own = p2p_app::save_message_with_meta(
            "first own",
            None,
            p2p_app::behavior::CHAT_TOPIC,
            false,
            None,
            meta(None, 1000.0),
        )
        .expect("save own");
        p2p_app::messages::mark_message_sent(own.id).expect("sent");

        p2p_app::save_message_with_meta(
            "from alice",
            Some("peer-a"),
            p2p_app::behavior::CHAT_TOPIC,
            false,
            None,
            meta(Some("alice"), 2000.0),
        )
        .expect("save alice");

        let unnamed = p2p_app::save_message_with_meta(
            "from unnamed",
            Some("2aW3B4c5D6e7F8g9H0i1J2k3L4m5N6o7P8q9R0s1T"),
            p2p_app::behavior::CHAT_TOPIC,
            false,
            None,
            meta(None, 3000.0),
        )
        .expect("save unnamed");
        let _ = unnamed;

        let text = chat_transcript_text(None, None, 50).expect("export broadcast");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "text: {text}");
        // Oldest first, matching the on-screen transcript.
        assert!(
            lines[0].contains("[Me] first own"),
            "own row must use the Me label: {}",
            lines[0]
        );
        assert!(
            lines[1].contains("[alice] from alice"),
            "stored nickname must win: {}",
            lines[1]
        );
        assert!(
            lines[2].contains("] from unnamed"),
            "unnamed sender falls back to the short peer-id tail: {}",
            lines[2]
        );
        // Every line carries the export timestamp shape.
        for line in &lines {
            let date = line.split(' ').next().unwrap_or_default();
            assert_eq!(date.len(), 10, "date prefix expected: {line}");
        }
    });
}

#[test]
fn dm_export_is_scope_isolated_and_hides_tombstones() {
    test_utils::with_test_db(|| {
        let broadcast = p2p_app::save_message_with_meta(
            "broadcast row",
            None,
            p2p_app::behavior::CHAT_TOPIC,
            false,
            None,
            meta(None, 1000.0),
        )
        .expect("save broadcast");
        let _ = broadcast;

        let dm = p2p_app::save_message_with_meta(
            "dm row",
            Some("peer-dm"),
            p2p_app::behavior::CHAT_TOPIC,
            true,
            Some("peer-dm"),
            meta(None, 2000.0),
        )
        .expect("save dm");
        p2p_app::messages::mark_message_sent(dm.id).expect("sent");
        p2p_app::messages::mark_message_deleted(dm.id).expect("delete");

        p2p_app::save_message_with_meta(
            "dm row two",
            Some("peer-dm"),
            p2p_app::behavior::CHAT_TOPIC,
            true,
            Some("peer-dm"),
            meta(None, 3000.0),
        )
        .expect("save dm two");

        let text = chat_transcript_text(Some("peer-dm"), None, 50).expect("export dm");
        assert!(text.contains("dm row two"), "text: {text}");
        assert!(!text.contains("dm row\n"), "tombstoned row hidden: {text}");
        assert!(
            !text.contains("broadcast row"),
            "broadcast scope must not leak into a DM export: {text}"
        );
    });
}

#[test]
fn group_scope_wins_and_renders_the_canonical_body() {
    test_utils::with_test_db(|| {
        let attachment = p2p_app::files::MessageAttachment {
            file_id: "abc123".to_string(),
            name: "notes.txt".to_string(),
            size: 2048,
            mime: None,
        };
        let mut m = group_meta(Some("greta"), 1000.0);
        m.attachment = Some(attachment);
        p2p_app::groups::save_outgoing_group_message("g-1", "hello group", m).expect("save group");

        let text =
            chat_transcript_text(Some("peer-ignored"), Some("g-1"), 50).expect("export group");
        assert!(
            text.contains("[greta] hello group"),
            "group row rendered with its nickname: {text}"
        );
        assert!(
            text.contains("[file] notes.txt (2 KiB)"),
            "attachment chip uses the canonical formatter: {text}"
        );
        assert!(
            !text.contains("peer-ignored"),
            "group scope must win over the dm argument: {text}"
        );
    });
}

#[test]
fn export_renders_edit_marker_and_e2e_prefix_like_the_transcript() {
    test_utils::with_test_db(|| {
        let mut m = meta(None, 1000.0);
        m.encrypted = true;
        let own = p2p_app::save_message_with_meta(
            "sealed",
            None,
            p2p_app::behavior::CHAT_TOPIC,
            false,
            None,
            m,
        )
        .expect("save sealed");
        p2p_app::messages::mark_message_sent(own.id).expect("sent");
        p2p_app::messages::edit_message(own.id, "sealed and edited").expect("edit");

        let text = chat_transcript_text(None, None, 50).expect("export");
        assert!(
            text.contains("[e2e] sealed and edited (edited)"),
            "edited marker and e2e prefix must match the on-screen row: {text}"
        );
    });
}

#[test]
fn export_limit_keeps_the_newest_rows() {
    test_utils::with_test_db(|| {
        for n in 1..=3 {
            let own = p2p_app::save_message_with_meta(
                &format!("row {n}"),
                None,
                p2p_app::behavior::CHAT_TOPIC,
                false,
                None,
                meta(None, f64::from(n) * 1000.0),
            )
            .expect("save row");
            p2p_app::messages::mark_message_sent(own.id).expect("sent");
        }

        let text = chat_transcript_text(None, None, 2).expect("export capped");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "cap applies to the newest rows: {text}");
        assert!(lines[0].contains("row 2"), "text: {text}");
        assert!(lines[1].contains("row 3"), "text: {text}");
    });
}
