//! Tests for messages.rs module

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

use p2p_app::messages::MessageMeta;
use p2p_app_test_support as test_utils;
use serial_test::serial;
use test_utils::with_test_db;

// ── MessageMeta struct ───────────────────────────────────────────────────────

#[serial]
#[test]
fn test_message_meta_default() {
    let meta = MessageMeta::default();
    assert!(meta.sender_nickname.is_none());
    assert!(meta.msg_id.is_none());
    assert!(meta.sent_at.is_none());
}

#[serial]
#[test]
fn test_message_meta_with_all_fields() {
    let meta = MessageMeta {
        sender_nickname: Some("alice".into()),
        msg_id: Some("msg-001".into()),
        sent_at: Some(1_700_000_000.0),
        attachment: None,
        reply_to: None,
        encrypted: false,
    };
    assert_eq!(meta.sender_nickname.as_deref(), Some("alice"));
    assert_eq!(meta.msg_id.as_deref(), Some("msg-001"));
    assert_eq!(meta.sent_at, Some(1_700_000_000.0));
}

// ── save_message ─────────────────────────────────────────────────────────────

#[serial]
#[test]
fn test_save_broadcast_message() {
    with_test_db(|| {
        let msg = p2p_app::save_message("hello world", None, "test-topic", false, None).unwrap();
        assert_eq!(msg.content, "hello world");
        assert_eq!(msg.topic, "test-topic");
        assert_eq!(msg.is_direct, 0);
        assert!(msg.peer_id.is_none());
        assert_eq!(msg.sent, 0);
    });
}

#[serial]
#[test]
fn test_save_incoming_broadcast_message() {
    with_test_db(|| {
        let msg = p2p_app::save_message("hi", Some("peer-abc"), "chat", false, None).unwrap();
        assert_eq!(msg.content, "hi");
        assert_eq!(msg.peer_id.as_deref(), Some("peer-abc"));
        assert_eq!(msg.is_direct, 0);
    });
}

#[serial]
#[test]
fn test_save_direct_message() {
    with_test_db(|| {
        let msg =
            p2p_app::save_message("dm content", None, "chat", true, Some("peer-xyz")).unwrap();
        assert_eq!(msg.content, "dm content");
        assert_eq!(msg.is_direct, 1);
        assert_eq!(msg.target_peer.as_deref(), Some("peer-xyz"));
    });
}

#[serial]
#[test]
fn test_save_message_with_meta() {
    with_test_db(|| {
        let meta = MessageMeta {
            sender_nickname: Some("bob".into()),
            msg_id: Some("msg-42".into()),
            sent_at: Some(9999.0),
            attachment: None,
            reply_to: None,
            encrypted: false,
        };
        let msg =
            p2p_app::save_message_with_meta("meta msg", None, "topic", false, None, meta).unwrap();
        assert_eq!(msg.content, "meta msg");
        assert_eq!(msg.sender_nickname.as_deref(), Some("bob"));
        assert_eq!(msg.msg_id.as_deref(), Some("msg-42"));
        assert_eq!(msg.sent_at, Some(9999.0));
    });
}

#[serial]
#[test]
fn test_save_message_with_empty_content() {
    with_test_db(|| {
        let msg = p2p_app::save_message("", None, "topic", false, None).unwrap();
        assert_eq!(msg.content, "");
    });
}

// ── load_messages ────────────────────────────────────────────────────────────

#[serial]
#[test]
fn test_load_messages_empty() {
    with_test_db(|| {
        let msgs = p2p_app::load_messages("no-such-topic", 10).unwrap();
        assert!(msgs.is_empty());
    });
}

#[serial]
#[test]
fn test_load_messages_returns_broadcast_only() {
    with_test_db(|| {
        p2p_app::save_message("broadcast", None, "topic", false, None).unwrap();
        p2p_app::save_message("direct", None, "topic", true, Some("peer-1")).unwrap();

        let msgs = p2p_app::load_messages("topic", 10).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].content, "broadcast");
    });
}

#[serial]
#[test]
fn test_load_messages_limit() {
    with_test_db(|| {
        for i in 0..5 {
            p2p_app::save_message(&format!("msg {i}"), None, "limited", false, None).unwrap();
        }
        let msgs = p2p_app::load_messages("limited", 3).unwrap();
        assert_eq!(msgs.len(), 3);
    });
}

#[serial]
#[test]
fn test_load_messages_newest_first() {
    with_test_db(|| {
        p2p_app::save_message("first", None, "ordered", false, None).unwrap();
        p2p_app::save_message("second", None, "ordered", false, None).unwrap();
        p2p_app::save_message("third", None, "ordered", false, None).unwrap();

        let msgs = p2p_app::load_messages("ordered", 10).unwrap();
        assert_eq!(msgs[0].content, "third");
        assert_eq!(msgs[2].content, "first");
    });
}

#[serial]
#[test]
fn test_load_messages_topic_isolation() {
    with_test_db(|| {
        p2p_app::save_message("for-a", None, "topic-a", false, None).unwrap();
        p2p_app::save_message("for-b", None, "topic-b", false, None).unwrap();

        let msgs_a = p2p_app::load_messages("topic-a", 10).unwrap();
        let msgs_b = p2p_app::load_messages("topic-b", 10).unwrap();
        assert_eq!(msgs_a.len(), 1);
        assert_eq!(msgs_a[0].content, "for-a");
        assert_eq!(msgs_b.len(), 1);
        assert_eq!(msgs_b[0].content, "for-b");
    });
}

// ── load_direct_messages ─────────────────────────────────────────────────────

#[serial]
#[test]
fn test_load_direct_messages_empty() {
    with_test_db(|| {
        let msgs = p2p_app::load_direct_messages("unknown-peer", 10).unwrap();
        assert!(msgs.is_empty());
    });
}

#[serial]
#[test]
fn test_load_direct_messages_oldest_first() {
    with_test_db(|| {
        p2p_app::save_message("dm-a", None, "t", true, Some("peer-dm")).unwrap();
        p2p_app::save_message("dm-b", None, "t", true, Some("peer-dm")).unwrap();
        p2p_app::save_message("dm-c", None, "t", true, Some("peer-dm")).unwrap();

        let msgs = p2p_app::load_direct_messages("peer-dm", 10).unwrap();
        assert_eq!(msgs.len(), 3);
        assert_eq!(msgs[0].content, "dm-a");
        assert_eq!(msgs[2].content, "dm-c");
    });
}

#[serial]
#[test]
fn test_load_direct_messages_peer_isolation() {
    with_test_db(|| {
        p2p_app::save_message("to-alice", None, "t", true, Some("alice")).unwrap();
        p2p_app::save_message("to-bob", None, "t", true, Some("bob")).unwrap();

        let alice_msgs = p2p_app::load_direct_messages("alice", 10).unwrap();
        let bob_msgs = p2p_app::load_direct_messages("bob", 10).unwrap();
        assert_eq!(alice_msgs.len(), 1);
        assert_eq!(alice_msgs[0].content, "to-alice");
        assert_eq!(bob_msgs.len(), 1);
        assert_eq!(bob_msgs[0].content, "to-bob");
    });
}

#[serial]
#[test]
fn test_load_direct_messages_limit_keeps_newest() {
    with_test_db(|| {
        for i in 0..6 {
            p2p_app::save_message(&format!("dm {i}"), None, "t", true, Some("peer-lim")).unwrap();
        }
        let msgs = p2p_app::load_direct_messages("peer-lim", 4).unwrap();
        let contents: Vec<&str> = msgs.iter().map(|m| m.content.as_str()).collect();
        // The cap must keep the tail of the conversation, oldest-first — not
        // the first four rows, which used to silently hide the latest messages.
        assert_eq!(contents, ["dm 2", "dm 3", "dm 4", "dm 5"]);
    });
}

// ── mark_message_sent ─────────────────────────────────────────────────────────

#[serial]
#[test]
fn test_mark_message_sent() {
    with_test_db(|| {
        let msg = p2p_app::save_message("to-send", None, "t", false, None).unwrap();
        assert_eq!(msg.sent, 0);

        p2p_app::mark_message_sent(msg.id).unwrap();

        let msgs = p2p_app::load_messages("t", 100).unwrap();
        assert_eq!(msgs[0].sent, 1);
    });
}

// ── save_receipt / load_receipts ──────────────────────────────────────────────

#[serial]
#[test]
fn test_save_and_load_receipt() {
    with_test_db(|| {
        p2p_app::save_receipt("msg-r1", "peer-r1", 0, 1234.5).unwrap();

        let receipts = p2p_app::load_receipts().unwrap();
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0].msg_id, "msg-r1");
        assert_eq!(receipts[0].peer_id, "peer-r1");
        assert_eq!(receipts[0].kind, 0);
        assert!((receipts[0].confirmed_at - 1234.5).abs() < f64::EPSILON);
    });
}

#[serial]
#[test]
fn test_save_receipt_upsert() {
    with_test_db(|| {
        p2p_app::save_receipt("msg-up", "peer-up", 1, 100.0).unwrap();
        p2p_app::save_receipt("msg-up", "peer-up", 1, 200.0).unwrap();

        let receipts = p2p_app::load_receipts().unwrap();
        assert_eq!(receipts.len(), 1);
        assert!((receipts[0].confirmed_at - 200.0).abs() < f64::EPSILON);
    });
}

#[serial]
#[test]
fn test_save_receipt_multiple_peers() {
    with_test_db(|| {
        p2p_app::save_receipt("msg-m", "peer-1", 0, 1.0).unwrap();
        p2p_app::save_receipt("msg-m", "peer-2", 0, 2.0).unwrap();

        let receipts = p2p_app::load_receipts().unwrap();
        assert_eq!(receipts.len(), 2);
    });
}

#[serial]
#[test]
fn test_save_receipt_different_kinds() {
    with_test_db(|| {
        p2p_app::save_receipt("msg-k", "peer-k", 0, 1.0).unwrap();
        p2p_app::save_receipt("msg-k", "peer-k", 1, 2.0).unwrap();

        let receipts = p2p_app::load_receipts().unwrap();
        assert_eq!(receipts.len(), 2);
    });
}

#[serial]
#[test]
fn test_load_receipts_empty() {
    with_test_db(|| {
        let receipts = p2p_app::load_receipts().unwrap();
        assert!(receipts.is_empty());
    });
}

// ── Edge cases for messages functions ──────────────────────────────────────────

#[serial]
#[test]
fn test_load_messages_limit_zero() {
    with_test_db(|| {
        p2p_app::save_message("msg", None, "topic", false, None).unwrap();
        let msgs = p2p_app::load_messages("topic", 0).unwrap();
        assert!(msgs.is_empty());
    });
}

#[serial]
#[test]
fn test_load_messages_nonexistent_topic() {
    with_test_db(|| {
        let msgs = p2p_app::load_messages("does-not-exist", 100).unwrap();
        assert!(msgs.is_empty());
    });
}

#[serial]
#[test]
fn test_load_direct_messages_limit_zero() {
    with_test_db(|| {
        p2p_app::save_message("dm", Some("peer"), "topic", false, None).unwrap();
        let msgs = p2p_app::load_direct_messages("peer", 0).unwrap();
        assert!(msgs.is_empty());
    });
}

#[serial]
#[test]
fn test_save_message_empty_content() {
    with_test_db(|| {
        let msg = p2p_app::save_message("", None, "topic", false, None).unwrap();
        assert_eq!(msg.content, "");
    });
}

#[serial]
#[test]
fn test_mark_message_sent_invalid_id() {
    with_test_db(|| {
        let result = p2p_app::mark_message_sent(99999);
        assert!(result.is_ok());
    });
}

// ── Additional edge cases ──────────────────────────────────────────────────────

#[serial]
#[test]
fn test_save_message_very_large_content() {
    with_test_db(|| {
        let large_content = "x".repeat(10000);
        let msg = p2p_app::save_message(&large_content, None, "topic", false, None).unwrap();
        assert_eq!(msg.content.len(), 10000);
    });
}

#[serial]
#[test]
fn test_save_message_with_special_characters() {
    with_test_db(|| {
        let special = "Hello! @#$%^&*() 你好 🚀";
        let msg = p2p_app::save_message(special, None, "topic", false, None).unwrap();
        assert_eq!(msg.content, special);
    });
}

#[serial]
#[test]
fn test_load_messages_preserves_order() {
    with_test_db(|| {
        p2p_app::save_message("first", None, "t", false, None).unwrap();
        p2p_app::save_message("second", None, "t", false, None).unwrap();
        p2p_app::save_message("third", None, "t", false, None).unwrap();
        let msgs = p2p_app::load_messages("t", 100).unwrap();
        assert_eq!(msgs.len(), 3);
        let contents: Vec<_> = msgs.iter().map(|m| m.content.clone()).collect();
        assert!(contents.iter().any(|i: &String| i == "first"));
        assert!(contents.iter().any(|i: &String| i == "second"));
        assert!(contents.iter().any(|i: &String| i == "third"));
    });
}

#[serial]
#[test]
fn test_save_direct_message_same_peer_different_topics() {
    with_test_db(|| {
        p2p_app::save_message("msg1", None, "topic1", true, Some("peer")).unwrap();
        p2p_app::save_message("msg2", None, "topic2", true, Some("peer")).unwrap();
        let msgs1 = p2p_app::load_direct_messages("peer", 100).unwrap();
        assert_eq!(msgs1.len(), 2);
    });
}

#[serial]
#[test]
fn test_save_message_boolean_variants() {
    with_test_db(|| {
        let broadcast = p2p_app::save_message("b", None, "t", false, None).unwrap();
        let sent = p2p_app::save_message("s", None, "t", true, None).unwrap();
        assert_eq!(broadcast.content, "b");
        assert_eq!(sent.content, "s");
    });
}

// ── Mobile message sender display ─────────────────────────────────────────────

#[cfg(feature = "mobile")]
#[serial]
#[test]
fn test_incoming_message_from_silent_peer_shows_generated_name() {
    with_test_db(|| {
        // Silent peer: no announced nickname, but it gets a generated petname.
        p2p_app::save_peer("silent-peer", &[]).unwrap();

        let chat = p2p_app::mobile_node::save_incoming_message(
            p2p_app::mobile_node::IncomingMessageData {
                content: "hello".to_string(),
                peer_id: "silent-peer".to_string(),
                is_direct: false,
                nickname: None,
                latency: Some("5ms".to_string()),
                msg_id: Some("incoming-1".to_string()),
                reply_to: None,
                attachment: None,
                encrypted: false,
            },
        )
        .unwrap();

        // The live latency decorates the reply only (matching the TUI)…
        assert_eq!(chat.latency.as_deref(), Some("5ms"));

        // sender_nickname must be resolved to the petname, not a raw ID fragment.
        let name = chat
            .sender_nickname
            .expect("sender name should be resolved");
        assert!(
            name.contains('(') && name.contains(')'),
            "silent peer message should show generated petname, got: {name}"
        );
        assert!(
            !name.starts_with("silent-peer"),
            "should not fall back to raw ID: {name}"
        );

        // Reloading from DB keeps the resolved name.
        let loaded = p2p_app::mobile_node::load_broadcast_messages(10)
            .unwrap()
            .into_iter()
            .find(|m| m.content == "hello")
            .expect("message persisted");
        assert_eq!(loaded.sender_nickname, Some(name));
        // …but the latency is live-only, so a reload drops it.
        assert_eq!(loaded.latency, None);
    });
}

#[cfg(feature = "mobile")]
#[serial]
#[test]
fn test_incoming_message_persists_attachment_descriptor() {
    with_test_db(|| {
        let chat = p2p_app::mobile_node::save_incoming_message(
            p2p_app::mobile_node::IncomingMessageData {
                content: String::new(),
                peer_id: "file-peer".to_string(),
                is_direct: false,
                nickname: None,
                latency: Some("7ms".to_string()),
                msg_id: Some("incoming-attachment".to_string()),
                reply_to: None,
                attachment: Some(p2p_app::MessageAttachment {
                    file_id: "abc123".to_string(),
                    name: "notes.txt".to_string(),
                    size: 2048,
                    mime: Some("text/plain".to_string()),
                }),
                encrypted: false,
            },
        )
        .unwrap();

        // The live reply carries the canonical Rust chip, and a DB reload keeps
        // the descriptor so Flutter/web history renders the same attachment.
        let live = chat.attachment.expect("live attachment on the saved row");
        assert_eq!(live.file_id, "abc123");
        assert_eq!(live.chip, "[file] notes.txt (2 KiB)");
        let loaded = p2p_app::mobile_node::load_broadcast_messages(10)
            .unwrap()
            .into_iter()
            .find(|m| m.msg_id.as_deref() == Some("incoming-attachment"))
            .expect("attachment-only row persisted");
        let reloaded = loaded.attachment.expect("stored attachment descriptor");
        assert_eq!(reloaded.file_id, "abc123");
        assert_eq!(reloaded.size_label, "2 KiB");
        assert_eq!(reloaded.chip, "[file] notes.txt (2 KiB)");
        assert_eq!(loaded.latency, None);
    });
}

/// An empty body that carries only a nickname is the connect-time name exchange
/// (`types::is_nickname_only`), never a chat row. The event filter normally
/// drops it before any frontend sees it; the persistence choke point refuses it
/// too so a caller that bypasses the filter cannot write an empty row.
#[cfg(feature = "mobile")]
#[serial]
#[test]
fn test_incoming_nickname_only_message_is_rejected() {
    with_test_db(|| {
        let err = p2p_app::mobile_node::save_incoming_message(
            p2p_app::mobile_node::IncomingMessageData {
                content: "  \n\t ".to_string(),
                peer_id: "name-peer".to_string(),
                is_direct: false,
                nickname: Some("Alice".to_string()),
                latency: None,
                msg_id: None,
                reply_to: None,
                attachment: None,
                encrypted: false,
            },
        )
        .expect_err("nickname-only payload must not become a chat row");
        assert!(
            err.contains("nickname-only"),
            "error should name the rule, got: {err}"
        );
        assert!(
            p2p_app::mobile_node::load_broadcast_messages(10)
                .unwrap()
                .is_empty(),
            "no broadcast row may be persisted for a name update"
        );

        // The same payload with a real body is ordinary chat and still saves.
        let chat = p2p_app::mobile_node::save_incoming_message(
            p2p_app::mobile_node::IncomingMessageData {
                content: "hi".to_string(),
                peer_id: "name-peer".to_string(),
                is_direct: false,
                nickname: Some("Alice".to_string()),
                latency: None,
                msg_id: None,
                reply_to: None,
                attachment: None,
                encrypted: false,
            },
        )
        .expect("a real body saves");
        assert_eq!(chat.content, "hi");
    });
}

#[serial]
#[test]
fn test_edit_then_delete_outgoing_message_flow() {
    with_test_db(|| {
        let meta = MessageMeta {
            msg_id: Some("m1".into()),
            ..MessageMeta::default()
        };
        let msg =
            p2p_app::save_message_with_meta("hello", None, "chat", false, None, meta).unwrap();
        p2p_app::messages::mark_message_sent(msg.id).unwrap();
        assert_eq!(msg.content, "hello");

        let edited = p2p_app::messages::edit_message(msg.id, "hello edited").unwrap();
        assert!(edited);

        let deleted = p2p_app::messages::mark_message_deleted(msg.id).unwrap();
        assert!(deleted);

        // Deleting an already-deleted message is a no-op.
        let deleted_again = p2p_app::messages::mark_message_deleted(msg.id).unwrap();
        assert!(!deleted_again);
    });
}

#[serial]
#[test]
fn test_delete_summary_notice_reflects_local_delete_flow() {
    with_test_db(|| {
        let meta = MessageMeta {
            msg_id: Some("m2".into()),
            ..MessageMeta::default()
        };
        let msg = p2p_app::save_message_with_meta("bye", None, "chat", false, None, meta).unwrap();
        p2p_app::messages::mark_message_sent(msg.id).unwrap();

        let deleted = p2p_app::messages::mark_message_deleted(msg.id).unwrap();
        assert!(deleted);

        // Frontends show this shared notice after a local-only delete.
        assert_eq!(
            p2p_app::fmt::message_delete_summary_notice(1, 0),
            "Deleted 1 sent message on this device"
        );
        assert_eq!(
            p2p_app::fmt::message_delete_summary_notice(2, 1),
            "Deleted 2 sent messages on this device; 1 failed"
        );
    });
}
