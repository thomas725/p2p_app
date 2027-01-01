use super::dm::DispatchedDms;
use super::groups::{group_topics, is_nickname_only_group_msg, newly_persisted, retry_transient};
use super::signaling::{apply_inbound_reaction, call_event_for_signal, media_ends_for_signal};
use super::*;
use crate::behavior::CallSignalKind;
use serial_test::serial;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tempfile::TempDir;

fn db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn with_test_db(f: impl FnOnce()) {
    let _guard = db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    crate::db::set_db_url(db_path.to_str().expect("db path"));
    crate::db::init_database().expect("init db");
    f();
    crate::db::release_db_lock();
    crate::db::reset_db_url();
}

#[test]
fn call_signal_kinds_map_to_exactly_one_event() {
    // The four kinds map one-to-one onto a frontend event carrying the
    // caller-minted id and the signing peer. The type system now makes an
    // unknown kind unrepresentable, so there is no "foreign kind" branch left
    // to test.
    type EventCheck = fn(&SwarmEvent) -> bool;
    let cases: &[(CallSignalKind, EventCheck)] = &[
        (CallSignalKind::Invite, |ev| {
            matches!(ev, SwarmEvent::CallInvite { .. })
        }),
        (CallSignalKind::Accept, |ev| {
            matches!(ev, SwarmEvent::CallAccepted { .. })
        }),
        (CallSignalKind::Reject, |ev| {
            matches!(ev, SwarmEvent::CallRejected { .. })
        }),
        (CallSignalKind::End, |ev| {
            matches!(ev, SwarmEvent::CallEnded { .. })
        }),
    ];
    for &(kind, is_expected) in cases {
        let event = call_event_for_signal(kind, "call-7", "peer-x");
        assert!(is_expected(&event), "wrong event for {kind}: {event:?}");
        match event {
            SwarmEvent::CallInvite { call_id, peer_id }
            | SwarmEvent::CallAccepted { call_id, peer_id }
            | SwarmEvent::CallRejected { call_id, peer_id }
            | SwarmEvent::CallEnded { call_id, peer_id } => {
                assert_eq!(call_id, "call-7");
                assert_eq!(peer_id, "peer-x");
            }
            other => panic!("unexpected event for {kind}: {other:?}"),
        }
    }
}

#[test]
fn only_the_active_calls_own_reject_or_end_ends_media() {
    // A foreign or stale `reject`/`end` must not tear down a healthy call's
    // audio: both frontends ignore such signals, so doing so would desync the
    // UI ("In call") from the swarm (no media session).
    let media = Some(MediaSession::new("call-1".into(), "peer-a".into()));
    assert!(media_ends_for_signal(
        media.as_ref(),
        CallSignalKind::Reject,
        "call-1",
        "peer-a"
    ));
    assert!(media_ends_for_signal(
        media.as_ref(),
        CallSignalKind::End,
        "call-1",
        "peer-a"
    ));

    // Foreign peer echoing the live id, or the right peer with a stale id.
    assert!(!media_ends_for_signal(
        media.as_ref(),
        CallSignalKind::End,
        "call-1",
        "peer-b"
    ));
    assert!(!media_ends_for_signal(
        media.as_ref(),
        CallSignalKind::Reject,
        "call-2",
        "peer-a"
    ));
    // Non-terminal signal kinds never tear down media.
    assert!(!media_ends_for_signal(
        media.as_ref(),
        CallSignalKind::Accept,
        "call-1",
        "peer-a"
    ));
    assert!(!media_ends_for_signal(
        media.as_ref(),
        CallSignalKind::Invite,
        "call-1",
        "peer-a"
    ));
    // No live session: nothing to tear down.
    assert!(!media_ends_for_signal(
        None,
        CallSignalKind::End,
        "call-1",
        "peer-a"
    ));
}

#[test]
#[serial]
fn apply_inbound_reaction_reports_rejection() {
    // A rejected reaction (empty emoji) must return false so the caller does
    // not ack it as accepted — otherwise the sender keeps a chip nobody stored.
    with_test_db(|| {
        assert!(apply_inbound_reaction("m1", "peer-a", "👍", false));
        assert!(!apply_inbound_reaction("m1", "peer-a", "   ", false));
    });
}

#[test]
fn outbound_wire_builders_canonicalize_crafted_reply_snapshots() {
    // FRB callers can hand us a ReplyRef whose public fields were written
    // directly (no constructor, no serde). Broadcast, group and DM egress all
    // canonicalize before serialization; these two builders cover the
    // gossipsub lanes and `canonicalized_option` covers the DM lane.
    let crafted = crate::ReplyRef {
        msg_id: "source-1".into(),
        sender: "Alice\nInjected".into(),
        preview: "line one\nline two".into(),
    };
    let expected = Some(crafted.canonicalized());

    let broadcast = build_broadcast_message_with_reply(
        "body".into(),
        None,
        Some("msg-1".into()),
        None,
        Some(crafted.clone()),
    );
    assert_eq!(broadcast.reply_to, expected);

    let group = build_group_message_with_reply(
        "group-1".into(),
        "body".into(),
        None,
        Some("msg-2".into()),
        None,
        Some(crafted),
    );
    assert_eq!(group.reply_to, expected);

    let json = serde_json::to_string(&broadcast).expect("serialize broadcast");
    assert!(
        !json.contains("\\n"),
        "crafted quote must not reach the wire"
    );
}

#[test]
fn announced_connections_balance_connects_and_disconnects() {
    // A blocked peer is never announced, so its close must not emit an
    // unmatched PeerDisconnected. Multi-connection peers must stay balanced:
    // each announced connect is released by exactly one disconnect.
    let mut announced = AnnouncedConnections::default();
    assert!(
        !announced.on_disconnected("blocked-peer"),
        "a peer we never announced cannot emit a disconnect"
    );

    announced.on_connected("peer-a");
    announced.on_connected("peer-a");
    assert!(announced.on_disconnected("peer-a"));
    assert!(
        announced.on_disconnected("peer-a"),
        "two announced connects need two disconnects"
    );
    assert!(
        !announced.on_disconnected("peer-a"),
        "a third close has no matching connect"
    );
}

#[test]
fn test_gossipsub_author_prefers_signed_publisher_over_relay() {
    // Gossipsub signs messages (`MessageAuthenticity::Signed`), so `source` is
    // the authenticated publisher. A relayed message must be attributed to the
    // publisher, not the last hop that forwarded it to us.
    let publisher = libp2p::identity::Keypair::generate_ed25519()
        .public()
        .to_peer_id();
    let relay = libp2p::identity::Keypair::generate_ed25519()
        .public()
        .to_peer_id();
    assert_ne!(publisher, relay);

    assert_eq!(gossipsub_author(Some(publisher), relay), publisher);
    // Unsigned/local messages have no source; the relay is the best available
    // attribution (and the peer that can serve any attachment).
    assert_eq!(gossipsub_author(None, relay), relay);
}

#[test]
#[serial]
fn friend_request_lane_is_blocklist_gated() {
    // The friend-request lane shares the single fail-open gate with every other
    // request_response lane: a blocked peer's invite must not reach policy at
    // all, even if its signature would verify.
    with_test_db(|| {
        let peer = libp2p::identity::Keypair::generate_ed25519()
            .public()
            .to_peer_id();
        assert!(!drop_blocked_lane("friend request", &peer));
        crate::blocklist::block_peer(&peer.to_string()).expect("block peer");
        assert!(drop_blocked_lane("friend request", &peer));
    });
}

#[test]
fn test_newly_persisted_gates_duplicate_and_failed_saves() {
    // A mesh retransmit (Ok(None)) or a failed write must never produce a live
    // frontend event: the TUI appends group events to in-memory history without
    // its own dedup, and an unsaved row would vanish on the next reload.
    assert!(newly_persisted(&Ok::<Option<u8>, ()>(Some(1))));
    assert!(!newly_persisted(&Ok::<Option<u8>, ()>(None)));
    assert!(!newly_persisted(&Err::<Option<u8>, ()>(())));
}

#[test]
fn test_group_topics_covers_main_and_backfill() {
    // Both subscribe and unsubscribe derive their topics from this helper, so
    // it must always yield exactly the main topic + the backfill topic. This
    // guards the group-leave bug where only the main topic was dropped.
    let id = "group-abc";
    let [main, backfill] = group_topics(id);
    assert_eq!(
        main.hash(),
        gossipsub::IdentTopic::new(crate::groups::group_topic(id)).hash()
    );
    assert_eq!(
        backfill.hash(),
        gossipsub::IdentTopic::new(crate::groups::group_backfill_topic(id)).hash()
    );
    assert_ne!(main.hash(), backfill.hash());
}

#[test]
fn dispatched_dms_closes_the_async_persist_window() {
    // Two deliveries of the same DM can reach the swarm before the frontend
    // persists either. The in-memory mark must reject the second immediately
    // (while the DB still has no row), scoped per (peer, msg_id).
    let now = Instant::now();
    let mut dispatched = DispatchedDms::default();
    assert!(
        !dispatched.mark("peer-a", "msg-1", now),
        "first dispatch is accepted"
    );
    assert!(
        dispatched.mark("peer-a", "msg-1", now),
        "replay in the persist window is rejected"
    );
    assert!(
        !dispatched.mark("peer-b", "msg-1", now),
        "the same id from another peer is independent"
    );
    assert!(
        !dispatched.mark("peer-a", "msg-2", now),
        "a different id from the same peer is independent"
    );
}

#[test]
fn dispatched_dms_prunes_only_expired_markers() {
    let now = Instant::now();
    let old = now
        .checked_sub(Duration::from_secs(120))
        .expect("120s is within Instant's range");
    let mut dispatched = DispatchedDms::default();
    dispatched.mark("peer-a", "stale", old);
    dispatched.mark("peer-b", "fresh", now);

    dispatched.prune(now, Duration::from_secs(60));

    assert!(
        !dispatched.mark("peer-a", "stale", now),
        "expired marker was pruned and can be dispatched again"
    );
    assert!(
        dispatched.mark("peer-b", "fresh", now),
        "recent marker is retained"
    );
}

#[test]
fn retry_transient_recovers_from_transient_failures() {
    // Gossipsub never redelivers a seen message id, so the receive path must
    // survive a transient DB hiccup instead of losing the message forever.
    let mut calls = 0;
    let result = retry_transient(3, || {
        calls += 1;
        if calls < 3 {
            Err("locked")
        } else {
            Ok("saved")
        }
    });
    assert_eq!(result, Ok("saved"));
    assert_eq!(calls, 3, "stop as soon as the write succeeds");
}

#[test]
fn retry_transient_gives_up_after_the_last_attempt() {
    let mut calls = 0;
    let result: Result<(), &str> = retry_transient(3, || {
        calls += 1;
        Err("still locked")
    });
    assert_eq!(result, Err("still locked"));
    assert_eq!(calls, 3, "never exceed the configured attempt count");
}

#[test]
fn retry_transient_runs_once_when_configured() {
    let mut calls = 0;
    let result: Result<(), &str> = retry_transient(1, || {
        calls += 1;
        Err("failed")
    });
    assert_eq!(result, Err("failed"));
    assert_eq!(calls, 1);
}

#[test]
fn test_build_broadcast_message() {
    let msg = build_broadcast_message(
        "Hello world".to_string(),
        Some("Alice".to_string()),
        Some("msg-123".to_string()),
    );
    assert_eq!(msg.content, "Hello world");
    assert_eq!(msg.nickname, Some("Alice".to_string()));
    assert_eq!(msg.msg_id, Some("msg-123".to_string()));
    assert!(msg.sent_at.is_some());
}

#[test]
fn test_build_broadcast_message_empty_content() {
    let msg = build_broadcast_message(String::new(), None, None);
    assert_eq!(msg.content, "");
    assert!(msg.nickname.is_none());
    assert!(msg.msg_id.is_none());
}

#[test]
fn test_build_broadcast_message_with_all_fields() {
    let msg = build_broadcast_message(
        "test content".to_string(),
        Some("Tester".to_string()),
        Some("msg-123".to_string()),
    );
    assert_eq!(msg.content, "test content");
    assert_eq!(msg.nickname, Some("Tester".to_string()));
    assert_eq!(msg.msg_id, Some("msg-123".to_string()));
}

#[test]
fn test_make_ack_dm_with_content() {
    let dm = make_ack_dm("ok".to_string(), Some("msg-1".to_string()));
    assert_eq!(dm.content, "ok");
    assert_eq!(dm.ack_for, Some("msg-1".to_string()));
    assert!(dm.nickname.is_none());
    assert!(dm.msg_id.is_none());
    assert!(dm.sent_at.is_some());
    assert!(dm.received_at.is_some());
}

#[test]
fn test_make_ack_dm_no_ack_for() {
    let dm = make_ack_dm(String::new(), None);
    assert_eq!(dm.content, "");
    assert!(dm.ack_for.is_none());
    assert!(dm.sent_at.is_some());
    assert!(dm.received_at.is_some());
}

#[test]
fn test_swarm_command_variants_all() {
    // Test all SwarmCommand variants are constructible
    let publish = SwarmCommand::Publish {
        content: "msg".to_string(),
        nickname: None,
        msg_id: None,
        attachment: None,
        reply_to: None,
    };

    // Verify Publish variant
    match publish {
        SwarmCommand::Publish { content, .. } => {
            assert_eq!(content, "msg");
        }
        SwarmCommand::SendDm { .. }
        | SwarmCommand::PublishGroup { .. }
        | SwarmCommand::SubscribeGroup { .. }
        | SwarmCommand::UnsubscribeGroup { .. }
        | SwarmCommand::SendDeviceBinding { .. }
        | SwarmCommand::SendCallSignal { .. }
        | SwarmCommand::Dial { .. }
        | SwarmCommand::LookupPeer { .. }
        | SwarmCommand::SendFriendRequest { .. }
        | SwarmCommand::RespondFriendRequest { .. }
        | SwarmCommand::SendTyping { .. }
        | SwarmCommand::SendSeenReceipt { .. }
        | SwarmCommand::SendGroupSeenReceipt { .. }
        | SwarmCommand::SendReaction { .. }
        | SwarmCommand::DisconnectPeer { .. }
        | SwarmCommand::StartCallMedia { .. }
        | SwarmCommand::StopCallMedia
        | SwarmCommand::SendCallMedia { .. }
        | SwarmCommand::SetCallMediaMute { .. }
        | SwarmCommand::ListShares { .. }
        | SwarmCommand::RequestShareManifest { .. }
        | SwarmCommand::SendShareOffer { .. }
        | SwarmCommand::PublishShareSnapshot { .. }
        | SwarmCommand::RetryOutbox { .. }
        | SwarmCommand::ApplyDhtMode => panic!("expected Publish"),
    }

    let send_dm = SwarmCommand::SendDm {
        peer_id: "peer".to_string(),
        content: "dm msg".to_string(),
        nickname: Some("Alice".to_string()),
        msg_id: Some("msg-1".to_string()),
        ack_for: Some("prev-msg".to_string()),
        attachment: None,
        reply_to: None,
    };

    // Verify SendDm variant with all fields
    match send_dm {
        SwarmCommand::SendDm {
            peer_id,
            content,
            nickname,
            msg_id,
            ack_for,
            attachment: _,
            reply_to,
        } => {
            assert_eq!(peer_id, "peer");
            assert_eq!(content, "dm msg");
            assert_eq!(nickname, Some("Alice".to_string()));
            assert_eq!(msg_id, Some("msg-1".to_string()));
            assert_eq!(ack_for, Some("prev-msg".to_string()));
            assert!(reply_to.is_none());
        }
        SwarmCommand::Publish { .. }
        | SwarmCommand::PublishGroup { .. }
        | SwarmCommand::SubscribeGroup { .. }
        | SwarmCommand::UnsubscribeGroup { .. }
        | SwarmCommand::SendDeviceBinding { .. }
        | SwarmCommand::SendCallSignal { .. }
        | SwarmCommand::Dial { .. }
        | SwarmCommand::LookupPeer { .. }
        | SwarmCommand::SendFriendRequest { .. }
        | SwarmCommand::RespondFriendRequest { .. }
        | SwarmCommand::SendTyping { .. }
        | SwarmCommand::SendSeenReceipt { .. }
        | SwarmCommand::SendGroupSeenReceipt { .. }
        | SwarmCommand::SendReaction { .. }
        | SwarmCommand::DisconnectPeer { .. }
        | SwarmCommand::StartCallMedia { .. }
        | SwarmCommand::StopCallMedia
        | SwarmCommand::SendCallMedia { .. }
        | SwarmCommand::SetCallMediaMute { .. }
        | SwarmCommand::ListShares { .. }
        | SwarmCommand::RequestShareManifest { .. }
        | SwarmCommand::SendShareOffer { .. }
        | SwarmCommand::PublishShareSnapshot { .. }
        | SwarmCommand::RetryOutbox { .. }
        | SwarmCommand::ApplyDhtMode => panic!("expected SendDm"),
    }
}

#[cfg(feature = "kad")]
#[test]
fn test_parse_bootstrap_addrs_trims_dedupes_and_skips_garbage() {
    let parsed = parse_bootstrap_addrs(
        " /ip4/1.2.3.4/tcp/4001 ,, /ip4/1.2.3.4/tcp/4001 , not-a-multiaddr , /ip4/5.6.7.8/tcp/4001 ",
    );
    let expected: Vec<libp2p::Multiaddr> = vec![
        "/ip4/1.2.3.4/tcp/4001".parse().expect("parse"),
        "/ip4/5.6.7.8/tcp/4001".parse().expect("parse"),
    ];
    assert_eq!(parsed, expected);
    assert_eq!(parse_bootstrap_addrs("  ,  "), Vec::new());
}

#[cfg(feature = "kad")]
#[test]
#[serial]
fn test_bootstrap_addrs_honor_persisted_public_dht_choice_and_lan_only() {
    with_test_db(|| {
        unsafe {
            std::env::remove_var("P2P_BOOTSTRAP");
            std::env::remove_var("P2P_PUBLIC_DHT");
        }
        assert!(
            bootstrap_addrs().is_empty(),
            "an unanswered first-run prompt keeps the node local"
        );

        crate::settings::set_public_dht_enabled(true).expect("enable public DHT");
        let public = bootstrap_addrs();
        assert_eq!(public.len(), 4, "all public bootstrap peers are returned");

        unsafe { std::env::set_var("P2P_PUBLIC_DHT", "0") };
        assert!(
            bootstrap_addrs().is_empty(),
            "a falsey env override disables the persisted choice"
        );
        unsafe { std::env::remove_var("P2P_PUBLIC_DHT") };

        crate::settings::set_lan_only(true).expect("enable LAN-only");
        assert!(
            bootstrap_addrs().is_empty(),
            "LAN-only wins over the persisted public choice"
        );
    });
}

#[test]
fn test_is_nickname_only_group_msg_detects_name_update() {
    let msg = crate::GroupMessage {
        group_id: "g1".into(),
        content: String::new(),
        sent_at: None,
        nickname: Some("Alice".into()),
        msg_id: None,
        attachment: None,
        reply_to: None,
        ack_for: None,
        seen_for: None,
    };
    assert!(is_nickname_only_group_msg(&msg));
}

#[test]
fn test_is_nickname_only_group_msg_rejects_real_messages() {
    let base = crate::GroupMessage {
        group_id: "g1".into(),
        content: String::new(),
        sent_at: None,
        nickname: Some("Alice".into()),
        msg_id: None,
        attachment: None,
        reply_to: None,
        ack_for: None,
        seen_for: None,
    };
    assert!(!is_nickname_only_group_msg(&crate::GroupMessage {
        content: "hello".into(),
        ..base.clone()
    }));
    assert!(!is_nickname_only_group_msg(&crate::GroupMessage {
        nickname: None,
        ..base.clone()
    }));
    assert!(!is_nickname_only_group_msg(&crate::GroupMessage {
        attachment: Some(crate::files::MessageAttachment {
            file_id: "f".into(),
            name: "n".into(),
            size: 1,
            mime: None,
        }),
        ..base.clone()
    }));
    assert!(!is_nickname_only_group_msg(&crate::GroupMessage {
        reply_to: Some(crate::ReplyRef::new("r1".into(), "p1".into(), "hi",)),
        ..base
    }));
}
