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

use super::*;
use crate::tui::test_helpers::test_app_state;
use p2p_app::types::{MAX_DM_HISTORY, MAX_MESSAGE_HISTORY};
use tempfile::TempDir;

// ── push_outgoing_broadcast_to_state ─────────────────────────────────────

#[test]
fn test_push_outgoing_broadcast_adds_message() {
    let mut state = test_app_state();
    let row_idx = push_outgoing_broadcast_to_state(
        &mut state,
        "12:00",
        "Me",
        "hello",
        None,
        "m1".into(),
        None,
    );
    assert_eq!(row_idx, 0);
    assert_eq!(state.message_db_ids, VecDeque::from([None]));
    assert_eq!(state.messages.len(), 1);
    assert!(state.messages[0].text.contains("[Me]"));
    assert!(state.messages[0].text.contains("hello"));
    assert_eq!(state.messages[0].sender_peer_id, None);
    assert_eq!(state.message_ids[0], Some("m1".to_string()));
}

#[test]
fn test_attach_sent_db_id_patches_aligned_slot() {
    let mut state = test_app_state();
    push_outgoing_broadcast_to_state(&mut state, "12:00", "Me", "hello", None, "m1".into(), None);
    attach_sent_db_id(Some(&mut state.message_db_ids), 0, 42);
    assert_eq!(state.message_db_ids, VecDeque::from([Some(42)]));
    let (id, preview) = state
        .last_sent_message(&p2p_app::tui_tabs::TabContent::Chat)
        .unwrap();
    assert_eq!(id, 42);
    assert!(preview.contains("hello"));
}

#[test]
fn test_push_outgoing_broadcast_trims_history() {
    let mut state = test_app_state();
    for i in 0..MAX_MESSAGE_HISTORY {
        push_outgoing_broadcast_to_state(
            &mut state,
            "12:00",
            "Me",
            &format!("msg-{i}"),
            None,
            format!("m{i}"),
            None,
        );
    }
    assert_eq!(state.messages.len(), MAX_MESSAGE_HISTORY);
    push_outgoing_broadcast_to_state(
        &mut state,
        "12:00",
        "Me",
        "newest",
        None,
        "m-last".into(),
        None,
    );
    assert_eq!(state.messages.len(), MAX_MESSAGE_HISTORY);
    assert!(
        state.messages[MAX_MESSAGE_HISTORY - 1]
            .text
            .contains("newest")
    );
}

#[test]
fn test_push_outgoing_broadcast_peer_id_is_none() {
    let mut state = test_app_state();
    push_outgoing_broadcast_to_state(&mut state, "12:00", "Me", "test", None, "m1".into(), None);
    assert_eq!(state.messages[0].sender_peer_id, None);
}

// ── push_outgoing_dm_to_state ────────────────────────────────────────────

#[test]
fn test_push_outgoing_dm_adds_message() {
    let mut state = test_app_state();
    let row_idx = push_outgoing_dm_to_state(
        &mut state,
        OutgoingDm {
            peer_id: "peer-1",
            ts: "12:00",
            self_nickname: "Me",
            content: "secret",
            attachment: None,
            msg_id: "dm1".into(),
            reply_to: None,
            encrypted: false,
        },
    );
    assert_eq!(row_idx, 0);
    assert_eq!(state.dm_message_db_ids["peer-1"], VecDeque::from([None]));
    assert!(state.dm_messages.contains_key("peer-1"));
    assert_eq!(state.dm_messages["peer-1"].len(), 1);
    assert!(state.dm_messages["peer-1"][0].contains("[Me]"));
    assert!(state.dm_messages["peer-1"][0].contains("secret"));
    assert_eq!(state.dm_message_ids["peer-1"][0], Some("dm1".to_string()));
}

#[test]
fn test_push_outgoing_dm_trims_history() {
    let mut state = test_app_state();
    for i in 0..MAX_DM_HISTORY {
        push_outgoing_dm_to_state(
            &mut state,
            OutgoingDm {
                peer_id: "p1",
                ts: "12:00",
                self_nickname: "Me",
                content: &format!("msg-{i}"),
                attachment: None,
                msg_id: format!("m{i}"),
                reply_to: None,
                encrypted: false,
            },
        );
    }
    assert_eq!(state.dm_messages["p1"].len(), MAX_DM_HISTORY);
    push_outgoing_dm_to_state(
        &mut state,
        OutgoingDm {
            peer_id: "p1",
            ts: "12:00",
            self_nickname: "Me",
            content: "newest",
            attachment: None,
            msg_id: "m-last".into(),
            reply_to: None,
            encrypted: false,
        },
    );
    assert_eq!(state.dm_messages["p1"].len(), MAX_DM_HISTORY);
    assert!(state.dm_messages["p1"][MAX_DM_HISTORY - 1].contains("newest"));
    assert!(state.dm_messages["p1"][0].contains("msg-1")); // msg-0 was popped
}

#[test]
fn test_push_outgoing_dm_separate_peers() {
    let mut state = test_app_state();
    push_outgoing_dm_to_state(
        &mut state,
        OutgoingDm {
            peer_id: "pa",
            ts: "12:00",
            self_nickname: "Me",
            content: "hi",
            attachment: None,
            msg_id: "m1".into(),
            reply_to: None,
            encrypted: false,
        },
    );
    push_outgoing_dm_to_state(
        &mut state,
        OutgoingDm {
            peer_id: "pb",
            ts: "12:00",
            self_nickname: "Me",
            content: "ho",
            attachment: None,
            msg_id: "m2".into(),
            reply_to: None,
            encrypted: false,
        },
    );
    assert_eq!(state.dm_messages.len(), 2);
    assert_eq!(state.dm_messages["pa"].len(), 1);
    assert_eq!(state.dm_messages["pb"].len(), 1);
}

// ── send_message ───────────────────────────────────────────────────────

#[test]
fn test_send_file_failure_surfaces_popup_and_keeps_composer() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.chat_input.insert_str("draft");
        let (swarm_cmd_tx, _) = mpsc::channel(1);

        send_file_message(
            &mut state,
            &swarm_cmd_tx,
            "/path/that/does/not/exist.txt",
            p2p_app::tui_tabs::TabContent::Direct("peer-dm".to_string()),
        )
        .await;

        assert!(
            state
                .popup
                .as_deref()
                .is_some_and(|popup| popup.contains("Failed to attach")),
            "file failure should be visible: {:?}",
            state.popup
        );
        assert_eq!(state.chat_input.lines().join(""), "draft");
    });
}

#[test]
fn test_send_broadcast_updates_state_and_sends_command() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);

        send_message(
            &mut state,
            &swarm_cmd_tx,
            "hello".to_string(),
            None,
            p2p_app::tui_tabs::TabContent::Chat,
        )
        .await;

        assert_eq!(state.messages.len(), 1);
        assert!(state.messages[0].text.contains("hello"));
        assert_eq!(state.chat_input.lines().join(""), "");

        let cmd = swarm_cmd_rx.try_recv().unwrap();
        match cmd {
            p2p_app::SwarmCommand::Publish { content, .. } => assert_eq!(content, "hello"),
            _ => panic!("expected Publish"),
        }
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_send_broadcast_consumes_reply_draft_into_wire_command() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        state.messages.push_back(p2p_app::DisplayMessage {
            text: "12:00 [Alice] earlier question".to_string(),
            sender_peer_id: Some("peer-a".to_string()),
        });
        state.message_ids.push_back(Some("old-wire".to_string()));
        let tab = p2p_app::tui_tabs::TabContent::Chat;
        let expected = state.begin_reply(&tab).expect("draft captured");

        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);
        send_message(
            &mut state,
            &swarm_cmd_tx,
            "the answer".into(),
            None,
            tab.clone(),
        )
        .await;

        assert!(
            state.reply_draft(&tab).is_none(),
            "sending consumes the draft"
        );
        assert!(
            state.messages[1]
                .text
                .starts_with("↳ Alice: earlier question\n")
        );
        let cmd = swarm_cmd_rx.try_recv().unwrap();
        match cmd {
            p2p_app::SwarmCommand::Publish { reply_to, .. } => assert_eq!(reply_to, Some(expected)),
            _ => panic!("expected Publish"),
        }
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_send_dm_updates_state_and_sends_command() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        let peer_id = "peer-dm";
        state.dynamic_tabs.add_dm_tab(peer_id.to_string());
        state
            .dm_scroll_state
            .insert(peer_id.to_string(), (0, false));
        state.dm_unread_count.insert(peer_id.to_string(), 3);
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(1);

        send_message(
            &mut state,
            &swarm_cmd_tx,
            "secret".to_string(),
            None,
            p2p_app::tui_tabs::TabContent::Direct(peer_id.to_string()),
        )
        .await;

        assert!(state.dm_messages.contains_key(peer_id));
        assert!(state.dm_messages[peer_id][0].contains("secret"));
        assert_eq!(state.chat_input.lines().join(""), "");
        assert_eq!(
            state.dm_scroll_state.get(peer_id),
            Some(&(1, true)),
            "sending pins the conversation pane to the new tail"
        );
        assert!(
            !state.dm_unread_count.contains_key(peer_id),
            "our own message has been seen"
        );

        let cmd = swarm_cmd_rx.try_recv().unwrap();
        match cmd {
            p2p_app::SwarmCommand::SendDm {
                content,
                ref peer_id,
                ..
            } => {
                assert_eq!(content, "secret");
                assert_eq!(peer_id, "peer-dm");
            }
            _ => panic!("expected SendDm"),
        }
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_outgoing_send_save_failures_are_visible_for_broadcast_group_and_dm() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let rt = tokio::runtime::Runtime::new().unwrap();
    for (index, tab, label) in [
        (0, p2p_app::tui_tabs::TabContent::Chat, "broadcast"),
        (
            1,
            p2p_app::tui_tabs::TabContent::GroupChat("group-1".to_string()),
            "group",
        ),
        (
            2,
            p2p_app::tui_tabs::TabContent::Direct("peer-dm".to_string()),
            "dm",
        ),
    ] {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join(format!("send-failure-{index}.db"));
        p2p_app::db::set_db_url(db_path.to_str().unwrap());
        p2p_app::db::init_database().unwrap();
        let mut state = test_app_state();
        if let p2p_app::tui_tabs::TabContent::Direct(peer_id) = &tab {
            state.dynamic_tabs.add_dm_tab(peer_id.clone());
            state.dm_scroll_state.insert(peer_id.clone(), (0, false));
        }
        let moved_db_path = dir.path().join(format!("send-failure-{index}.saved"));
        std::fs::rename(&db_path, &moved_db_path).expect("move database out of the way");
        std::fs::create_dir(&db_path).expect("make the DB path unavailable");
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);

        rt.block_on(send_message(
            &mut state,
            &swarm_cmd_tx,
            "hello".to_string(),
            None,
            tab.clone(),
        ));

        assert!(
            state
                .popup
                .as_deref()
                .is_some_and(|popup| popup.contains("Could not save outgoing")),
            "{label} failure should be visible: {:?}",
            state.popup
        );
        let command = swarm_cmd_rx.try_recv().unwrap();
        match (tab, command) {
            (
                p2p_app::tui_tabs::TabContent::Chat,
                p2p_app::SwarmCommand::Publish { content, .. },
            )
            | (
                p2p_app::tui_tabs::TabContent::GroupChat(_),
                p2p_app::SwarmCommand::PublishGroup { content, .. },
            )
            | (
                p2p_app::tui_tabs::TabContent::Direct(_),
                p2p_app::SwarmCommand::SendDm { content, .. },
            ) => assert_eq!(content, "hello"),
            (_, command) => panic!("unexpected send command: {command:?}"),
        }
        p2p_app::db::reset_db_url();
    }
}

fn with_test_db(f: impl FnOnce(mpsc::Sender<p2p_app::SwarmCommand>)) {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db_str = db_path.to_str().unwrap().to_string();
    p2p_app::db::set_db_url(&db_str);
    p2p_app::db::init_database().unwrap();
    let (swarm_cmd_tx, swarm_cmd_rx) = mpsc::channel(16);

    f(swarm_cmd_tx);

    drop(swarm_cmd_rx);
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}

#[test]
fn test_send_broadcast_saves_to_db() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    with_test_db(|swarm_cmd_tx| {
        rt.block_on(async {
            let mut state = test_app_state();

            send_message(
                &mut state,
                &swarm_cmd_tx,
                "db test".to_string(),
                None,
                p2p_app::tui_tabs::TabContent::Chat,
            )
            .await;

            let msgs = p2p_app::load_messages("test-net", 10).unwrap();
            assert_eq!(msgs.len(), 1);
            assert_eq!(msgs[0].content, "db test");
            assert_eq!(msgs[0].sent, 1, "TUI sends must be marked deletable");
            assert_eq!(state.message_db_ids, VecDeque::from([Some(msgs[0].id)]));
            let (id, preview) = state
                .last_sent_message(&p2p_app::tui_tabs::TabContent::Chat)
                .unwrap();
            assert_eq!(id, msgs[0].id);
            assert!(preview.contains("db test"));
        });
    });
}

#[test]
fn test_send_dm_saves_to_db() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    with_test_db(|swarm_cmd_tx| {
        rt.block_on(async {
            let mut state = test_app_state();
            state.dynamic_tabs.add_dm_tab("dm-peer".to_string());

            send_message(
                &mut state,
                &swarm_cmd_tx,
                "dm db".to_string(),
                None,
                p2p_app::tui_tabs::TabContent::Direct("dm-peer".to_string()),
            )
            .await;

            let msgs = p2p_app::load_direct_messages("dm-peer", 10).unwrap();
            assert_eq!(msgs.len(), 1);
            assert_eq!(msgs[0].content, "dm db");
            assert_eq!(msgs[0].sent, 1, "TUI sends must be marked deletable");
            assert_eq!(
                state.dm_message_db_ids["dm-peer"],
                VecDeque::from([Some(msgs[0].id)])
            );
            let (id, preview) = state
                .last_sent_message(&p2p_app::tui_tabs::TabContent::Direct("dm-peer".into()))
                .unwrap();
            assert_eq!(id, msgs[0].id);
            assert!(preview.contains("dm db"));
        });
    });
}

#[test]
fn test_send_group_saves_sent_row_and_db_id() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    with_test_db(|swarm_cmd_tx| {
        rt.block_on(async {
            let mut state = test_app_state();
            let group_id = "g-db";

            send_message(
                &mut state,
                &swarm_cmd_tx,
                "group db".to_string(),
                None,
                p2p_app::tui_tabs::TabContent::GroupChat(group_id.to_string()),
            )
            .await;

            let msgs = p2p_app::groups::load_group_messages(group_id, 10).unwrap();
            assert_eq!(msgs.len(), 1);
            assert_eq!(msgs[0].content, "group db");
            assert_eq!(msgs[0].sent, 1, "outgoing group rows are sent on insert");
            assert_eq!(
                state.group_message_db_ids[group_id],
                VecDeque::from([Some(msgs[0].id)])
            );
            let (id, preview) = state
                .last_sent_message(&p2p_app::tui_tabs::TabContent::GroupChat(
                    group_id.to_string(),
                ))
                .unwrap();
            assert_eq!(id, msgs[0].id);
            assert!(preview.contains("group db"));
        });
    });
}

#[test]
fn test_send_message_reports_queue_failure_when_node_channel_closed() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("queue-failure.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        let (swarm_cmd_tx, swarm_cmd_rx) = mpsc::channel(1);
        drop(swarm_cmd_rx);
        state.reply_drafts.insert(
            "chat".to_string(),
            p2p_app::ReplyRef {
                msg_id: "orig".into(),
                sender: "Alice".into(),
                preview: "hi".into(),
            },
        );

        send_message(
            &mut state,
            &swarm_cmd_tx,
            "hello\nworld".to_string(),
            None,
            p2p_app::tui_tabs::TabContent::Chat,
        )
        .await;

        let popup = state.popup.as_deref().unwrap_or_default();
        assert!(
            popup.contains("Failed to queue outgoing broadcast"),
            "{popup}"
        );
        assert!(popup.contains("not sent"), "{popup}");
        assert!(!popup.contains("may already have reached"), "{popup}");
        assert_eq!(state.chat_input.lines(), ["hello", "world"]);
        assert_eq!(state.chat_input.cursor(), (1, 5));
        assert!(state.messages.is_empty());
        let msgs = p2p_app::messages::load_messages(&state.topic_str, 50).unwrap();
        assert!(
            msgs.is_empty(),
            "queue failure must not persist a broadcast row"
        );
        assert_eq!(state.reply_drafts.get("chat").unwrap().msg_id, "orig");
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_send_dm_reports_queue_failure_when_node_channel_closed() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("queue-failure-dm.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        let peer_id = "peer-dm";
        state.dynamic_tabs.add_dm_tab(peer_id.to_string());
        let (swarm_cmd_tx, swarm_cmd_rx) = mpsc::channel(1);
        drop(swarm_cmd_rx);
        state.reply_drafts.insert(
            "dm:peer-dm".to_string(),
            p2p_app::ReplyRef {
                msg_id: "orig".into(),
                sender: "Alice".into(),
                preview: "hi".into(),
            },
        );

        send_message(
            &mut state,
            &swarm_cmd_tx,
            "secret\nline2".to_string(),
            None,
            p2p_app::tui_tabs::TabContent::Direct(peer_id.to_string()),
        )
        .await;

        let popup = state.popup.as_deref().unwrap_or_default();
        assert!(popup.contains("Failed to queue outgoing DM"), "{popup}");
        assert!(popup.contains("not sent"), "{popup}");
        assert!(!popup.contains("may already have reached"), "{popup}");
        assert_eq!(state.chat_input.lines(), ["secret", "line2"]);
        assert_eq!(state.chat_input.cursor(), (1, 5));
        assert!(
            state
                .dm_messages
                .get(peer_id)
                .is_none_or(VecDeque::is_empty)
        );
        let msgs = p2p_app::api::load_dm_messages(peer_id.to_string(), 50).unwrap();
        assert!(msgs.is_empty(), "queue failure must not persist a DM row");
        assert_eq!(state.reply_drafts.get("dm:peer-dm").unwrap().msg_id, "orig");
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_send_group_reports_queue_failure_when_node_channel_closed() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("queue-failure-group.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        let group_id = "group-1";
        state
            .dynamic_tabs
            .add_group_tab(group_id.to_string(), "Group One".to_string());
        let (swarm_cmd_tx, swarm_cmd_rx) = mpsc::channel(1);
        drop(swarm_cmd_rx);
        state.reply_drafts.insert(
            "group:group-1".to_string(),
            p2p_app::ReplyRef {
                msg_id: "orig".into(),
                sender: "Alice".into(),
                preview: "hi".into(),
            },
        );

        send_message(
            &mut state,
            &swarm_cmd_tx,
            "hello\ngroup".to_string(),
            None,
            p2p_app::tui_tabs::TabContent::GroupChat(group_id.to_string()),
        )
        .await;

        let popup = state.popup.as_deref().unwrap_or_default();
        assert!(
            popup.contains("Failed to queue outgoing group message"),
            "{popup}"
        );
        assert!(popup.contains("not sent"), "{popup}");
        assert!(!popup.contains("may already have reached"), "{popup}");
        assert_eq!(state.chat_input.lines(), ["hello", "group"]);
        assert_eq!(state.chat_input.cursor(), (1, 5));
        assert!(
            state
                .group_messages
                .get(group_id)
                .is_none_or(VecDeque::is_empty)
        );
        assert!(
            state
                .group_message_device_ids
                .get(group_id)
                .is_none_or(VecDeque::is_empty),
            "queue failure must drop the group peer-id slot too"
        );
        let msgs = p2p_app::api::load_group_messages(group_id.to_string(), 50).unwrap();
        assert!(
            msgs.is_empty(),
            "queue failure must not persist a group row"
        );
        assert_eq!(
            state.reply_drafts.get("group:group-1").unwrap().msg_id,
            "orig"
        );
    });
    p2p_app::db::reset_db_url();
}

#[test]
fn test_restore_chat_input_places_cursor_at_end() {
    let mut state = test_app_state();
    restore_chat_input(&mut state, "hello\nworld");
    assert_eq!(state.chat_input.lines(), ["hello", "world"]);
    assert_eq!(state.chat_input.cursor(), (1, 5));
}

#[test]
fn test_restore_chat_input_empty_places_cursor_at_origin() {
    let mut state = test_app_state();
    restore_chat_input(&mut state, "");
    assert_eq!(state.chat_input.lines(), [""]);
    assert_eq!(state.chat_input.cursor(), (0, 0));
}

#[test]
fn test_send_typing_throttles_starts_and_always_sends_stops() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut state = test_app_state();
        let (swarm_cmd_tx, mut swarm_cmd_rx) = mpsc::channel(4);

        send_typing(&mut state, &swarm_cmd_tx, "peer-a", true);
        send_typing(&mut state, &swarm_cmd_tx, "peer-a", true);
        send_typing(&mut state, &swarm_cmd_tx, "peer-a", false);
        send_typing(&mut state, &swarm_cmd_tx, "peer-a", true);

        for (expected, label) in [
            (true, "start"),
            (false, "stop"),
            (true, "fresh start after stop"),
        ] {
            match swarm_cmd_rx.try_recv().unwrap() {
                p2p_app::SwarmCommand::SendTyping {
                    ref peer_id,
                    is_typing,
                } => {
                    assert_eq!(peer_id, "peer-a");
                    assert_eq!(is_typing, expected, "{label}");
                }
                _ => panic!("expected SendTyping"),
            }
        }
        assert!(swarm_cmd_rx.try_recv().is_err(), "repeats are throttled");
    });
}

#[test]
fn test_restore_unsent_broadcast_restores_draft_and_removes_unsent_row() {
    let mut state = test_app_state();
    push_outgoing_broadcast_to_state(&mut state, "12:00", "Me", "hello", None, "m1".into(), None);
    state.chat_input = ratatui_textarea::TextArea::default();
    restore_unsent_broadcast(&mut state, "hello");
    assert!(state.messages.is_empty());
    assert_eq!(state.message_ids.len(), 0);
    assert_eq!(state.message_db_ids.len(), 0);
    assert_eq!(state.chat_input.lines().join("\n"), "hello");
}

#[test]
fn test_restore_unsent_dm_restores_draft_and_removes_unsent_row() {
    let mut state = test_app_state();
    push_outgoing_dm_to_state(
        &mut state,
        OutgoingDm {
            peer_id: "peer-1",
            ts: "12:00",
            self_nickname: "Me",
            content: "secret",
            attachment: None,
            msg_id: "dm1".into(),
            reply_to: None,
            encrypted: false,
        },
    );
    state.chat_input = ratatui_textarea::TextArea::default();
    restore_unsent_dm(&mut state, "peer-1", "secret");
    assert_eq!(state.dm_messages["peer-1"].len(), 0);
    assert_eq!(state.dm_message_ids["peer-1"].len(), 0);
    assert_eq!(state.dm_message_db_ids["peer-1"].len(), 0);
    assert_eq!(state.chat_input.lines().join("\n"), "secret");
}

#[test]
fn test_restore_unsent_group_restores_draft_and_removes_unsent_row() {
    let mut state = test_app_state();
    push_outgoing_group_message_to_state(
        &mut state,
        OutgoingGroup {
            group_id: "grp-1",
            ts: "12:00",
            own_nickname: "Me",
            content: "group msg",
            attachment: None,
            msg_id: "g1".into(),
            reply_to: None,
        },
    );
    state.chat_input = ratatui_textarea::TextArea::default();
    restore_unsent_group(&mut state, "grp-1", "group msg");
    assert_eq!(state.group_messages["grp-1"].len(), 0);
    assert_eq!(state.group_message_ids["grp-1"].len(), 0);
    assert_eq!(state.group_message_db_ids["grp-1"].len(), 0);
    assert_eq!(state.group_message_device_ids["grp-1"].len(), 0);
    assert_eq!(state.chat_input.lines().join("\n"), "group msg");
}

#[tokio::test]
async fn test_send_broadcast_queue_failure_restores_draft() {
    let mut state = test_app_state();
    let (tx, rx) = tokio::sync::mpsc::channel::<p2p_app::SwarmCommand>(1);
    drop(rx);
    send_broadcast_message(
        &mut state,
        &tx,
        "hello".to_string(),
        None,
        "Me".to_string(),
        None,
    )
    .await;
    assert!(state.messages.is_empty());
    assert_eq!(state.chat_input.lines().join("\n"), "hello");
    assert!(
        state
            .popup
            .as_deref()
            .unwrap_or("")
            .contains("Failed to queue outgoing broadcast")
    );
}

#[tokio::test]
async fn test_send_dm_queue_failure_restores_draft() {
    let mut state = test_app_state();
    let (tx, rx) = tokio::sync::mpsc::channel::<p2p_app::SwarmCommand>(1);
    drop(rx);
    send_dm_message(
        &mut state,
        &tx,
        "peer-1".to_string(),
        "hello".to_string(),
        None,
        "Me".to_string(),
        None,
    )
    .await;
    assert_eq!(state.dm_messages["peer-1"].len(), 0);
    assert_eq!(state.chat_input.lines().join("\n"), "hello");
    assert!(
        state
            .popup
            .as_deref()
            .unwrap_or("")
            .contains("Failed to queue outgoing DM")
    );
}

#[tokio::test]
async fn test_send_group_queue_failure_restores_draft() {
    let mut state = test_app_state();
    let (tx, rx) = tokio::sync::mpsc::channel::<p2p_app::SwarmCommand>(1);
    drop(rx);
    send_group_message(
        &mut state,
        &tx,
        "grp-1".to_string(),
        "hello".to_string(),
        None,
        "Me".to_string(),
        None,
    )
    .await;
    assert_eq!(state.group_messages["grp-1"].len(), 0);
    assert_eq!(state.chat_input.lines().join("\n"), "hello");
    assert!(
        state
            .popup
            .as_deref()
            .unwrap_or("")
            .contains("Failed to queue outgoing group message")
    );
}
