use super::*;
use libp2p::Multiaddr;

#[test]
fn test_swarm_event_broadcast_message() {
    let event = SwarmEvent::BroadcastMessage(MessageEvent {
        content: "hello".to_string(),
        peer_id: "peer1".to_string(),
        latency: Some("10ms".to_string()),
        nickname: Some("Alice".to_string()),
        msg_id: Some("msg-1".to_string()),
        attachment: None,
        reply_to: None,
        encrypted: false,
    });
    match event {
        SwarmEvent::BroadcastMessage(MessageEvent {
            content, peer_id, ..
        }) => {
            assert_eq!(content, "hello");
            assert_eq!(peer_id, "peer1");
        }
        _ => panic!("expected BroadcastMessage"),
    }
}

#[test]
fn test_swarm_event_direct_message() {
    let event = SwarmEvent::DirectMessage(MessageEvent {
        content: "hi".to_string(),
        peer_id: "peer2".to_string(),
        latency: None,
        nickname: None,
        msg_id: None,
        attachment: None,
        reply_to: None,
        encrypted: false,
    });
    match event {
        SwarmEvent::DirectMessage(MessageEvent {
            content, peer_id, ..
        }) => {
            assert_eq!(content, "hi");
            assert_eq!(peer_id, "peer2");
        }
        _ => panic!("expected DirectMessage"),
    }
}

#[test]
fn test_swarm_event_receipt() {
    let event = SwarmEvent::Receipt {
        peer_id: "peer1".to_string(),
        ack_for: "msg-1".to_string(),
        kind: crate::messages::RECEIPT_KIND_DELIVERY_DM,
        received_at: Some(123_456.0),
    };
    match event {
        SwarmEvent::Receipt {
            peer_id, ack_for, ..
        } => {
            assert_eq!(peer_id, "peer1");
            assert_eq!(ack_for, "msg-1");
        }
        _ => panic!("expected Receipt"),
    }
}

#[test]
fn test_swarm_event_peer_connected() {
    let event = SwarmEvent::PeerConnected("peer1".to_string());
    match event {
        SwarmEvent::PeerConnected(id) => assert_eq!(id, "peer1"),
        _ => panic!("expected PeerConnected"),
    }
}

#[test]
fn test_swarm_event_peer_disconnected() {
    let event = SwarmEvent::PeerDisconnected {
        peer_id: "peer1".to_string(),
        at: 1_700_000_000.0,
    };
    match event {
        SwarmEvent::PeerDisconnected { peer_id, at } => {
            assert_eq!(peer_id, "peer1");
            assert_eq!(at, 1_700_000_000.0);
        }
        _ => panic!("expected PeerDisconnected"),
    }
}

#[test]
fn test_swarm_event_listen_addr() {
    let event = SwarmEvent::ListenAddrEstablished("/ip4/127.0.0.1/tcp/1234".to_string());
    match event {
        SwarmEvent::ListenAddrEstablished(addr) => assert!(addr.contains("127.0.0.1")),
        _ => panic!("expected ListenAddrEstablished"),
    }
}

#[test]
fn test_swarm_command_publish() {
    let cmd = SwarmCommand::Publish {
        content: "hello".to_string(),
        nickname: Some("Alice".to_string()),
        msg_id: Some("msg-1".to_string()),
        attachment: None,
        reply_to: None,
    };
    match cmd {
        SwarmCommand::Publish {
            content,
            nickname,
            msg_id: _,
            attachment: _,
            reply_to: _,
        } => {
            assert_eq!(content, "hello");
            assert_eq!(nickname, Some("Alice".to_string()));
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
}

#[test]
fn test_swarm_command_send_dm() {
    let cmd = SwarmCommand::SendDm {
        peer_id: "peer1".to_string(),
        content: "hi".to_string(),
        nickname: Some("Bob".to_string()),
        msg_id: Some("dm-1".to_string()),
        ack_for: Some("orig-msg".to_string()),
        attachment: None,
        reply_to: None,
    };
    match cmd {
        SwarmCommand::SendDm {
            peer_id,
            content,
            ack_for,
            ..
        } => {
            assert_eq!(peer_id, "peer1");
            assert_eq!(content, "hi");
            assert_eq!(ack_for, Some("orig-msg".to_string()));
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

#[cfg(feature = "mdns")]
#[test]
fn test_swarm_event_peer_discovered() {
    let addr: Multiaddr = "/ip4/192.168.1.1/tcp/9000".parse().unwrap();
    let event = SwarmEvent::PeerDiscovered {
        peer_id: "peer1".to_string(),
        addresses: vec![addr.clone()],
    };
    match event {
        SwarmEvent::PeerDiscovered { peer_id, addresses } => {
            assert_eq!(peer_id, "peer1");
            assert_eq!(addresses, vec![addr]);
        }
        _ => panic!("expected PeerDiscovered"),
    }
}

#[cfg(feature = "mdns")]
#[test]
fn test_swarm_event_peer_expired() {
    let event = SwarmEvent::PeerExpired {
        peer_id: "peer1".to_string(),
    };
    match event {
        SwarmEvent::PeerExpired { peer_id } => assert_eq!(peer_id, "peer1"),
        _ => panic!("expected PeerExpired"),
    }
}

#[test]
fn test_swarm_event_clone() {
    let event = SwarmEvent::PeerConnected("peer1".to_string());
    let cloned = Clone::clone(&event);
    // Consume the original as well, so the clone is genuinely needed and the
    // test checks that cloning preserves the payload (not just that it builds).
    let SwarmEvent::PeerConnected(original_id) = event else {
        panic!("expected PeerConnected")
    };
    match cloned {
        SwarmEvent::PeerConnected(id) => assert_eq!(id, original_id),
        _ => panic!("expected PeerConnected"),
    }
}

#[test]
fn test_swarm_command_clone() {
    let cmd = SwarmCommand::Publish {
        content: "test".to_string(),
        nickname: None,
        msg_id: None,
        attachment: None,
        reply_to: None,
    };
    let cloned = Clone::clone(&cmd);
    let SwarmCommand::Publish {
        content: original, ..
    } = cmd
    else {
        panic!("expected Publish")
    };
    match cloned {
        SwarmCommand::Publish { content, .. } => assert_eq!(content, original),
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
}

#[test]
fn test_swarm_group_command_variants() {
    let publish = SwarmCommand::PublishGroup {
        group_id: "g1".to_string(),
        content: "hello group".to_string(),
        nickname: Some("Alice".to_string()),
        msg_id: Some("gm-1".to_string()),
        attachment: None,
        reply_to: None,
    };
    match publish {
        SwarmCommand::PublishGroup {
            group_id,
            content,
            nickname,
            msg_id,
            attachment: _,
            reply_to: _,
        } => {
            assert_eq!(group_id, "g1");
            assert_eq!(content, "hello group");
            assert_eq!(nickname, Some("Alice".to_string()));
            assert_eq!(msg_id, Some("gm-1".to_string()));
        }
        _ => panic!("expected PublishGroup"),
    }

    let subscribe = SwarmCommand::SubscribeGroup {
        group_id: "g1".to_string(),
    };
    match subscribe {
        SwarmCommand::SubscribeGroup { group_id } => assert_eq!(group_id, "g1"),
        _ => panic!("expected SubscribeGroup"),
    }

    let unsubscribe = SwarmCommand::UnsubscribeGroup {
        group_id: "g1".to_string(),
    };
    match unsubscribe {
        SwarmCommand::UnsubscribeGroup { group_id } => assert_eq!(group_id, "g1"),
        _ => panic!("expected UnsubscribeGroup"),
    }
}

#[test]
fn test_swarm_event_group_message() {
    let event = SwarmEvent::GroupMessage(GroupMessageEvent {
        group_id: "g1".to_string(),
        content: "hi".to_string(),
        peer_id: "peer1".to_string(),
        nickname: Some("Bob".to_string()),
        msg_id: Some("gm-2".to_string()),
        attachment: None,
        reply_to: None,
    });
    match event {
        SwarmEvent::GroupMessage(m) => {
            assert_eq!(m.group_id, "g1");
            assert_eq!(m.content, "hi");
            assert_eq!(m.peer_id, "peer1");
            assert_eq!(m.nickname, Some("Bob".to_string()));
            assert_eq!(m.msg_id, Some("gm-2".to_string()));
        }
        _ => panic!("expected GroupMessage"),
    }
}

#[test]
fn test_peer_record_display() {
    let record = PeerRecord {
        peer_id: "peer1".to_string(),
        first_seen: "2024-01-01 12:00:00".to_string(),
        last_seen: "2024-01-02 12:00:00".to_string(),
    };
    let formatted = format!("{record}");
    assert_eq!(formatted, "peer1 (2024-01-02 12:00:00)");
}

#[test]
fn test_display_message_self_sent() {
    let msg = DisplayMessage {
        text: "hello".to_string(),
        sender_peer_id: None,
    };
    assert_eq!(msg.text, "hello");
    assert!(msg.sender_peer_id.is_none());
}

#[test]
fn test_display_message_from_peer() {
    let msg = DisplayMessage {
        text: "hello".to_string(),
        sender_peer_id: Some("peer1".to_string()),
    };
    assert_eq!(msg.sender_peer_id, Some("peer1".to_string()));
}

#[test]
fn test_receipt_no_timestamp() {
    let event = SwarmEvent::Receipt {
        peer_id: "peer1".to_string(),
        ack_for: "msg-1".to_string(),
        kind: crate::messages::RECEIPT_KIND_DELIVERY_DM,
        received_at: None,
    };
    match event {
        SwarmEvent::Receipt {
            peer_id,
            ack_for,
            received_at,
            ..
        } => {
            assert_eq!(peer_id, "peer1");
            assert_eq!(ack_for, "msg-1");
            assert!(received_at.is_none());
        }
        _ => panic!("expected Receipt"),
    }
}

#[test]
fn test_input_mode_modal_editor_boundary() {
    use crate::InputMode;

    assert!(!InputMode::Chat.is_modal_editor());
    // Contacts search is an inline filter, not a modal prompt: Tab and arrows
    // must keep their roster/tab meanings while the query is being typed.
    assert!(!InputMode::SearchingContacts.is_modal_editor());

    for mode in [
        InputMode::EditingNickname,
        InputMode::EditingLocalNickname,
        InputMode::EditingMessage,
        InputMode::AddingReaction,
        InputMode::CreatingGroup,
        InputMode::DialingPeer,
        InputMode::AddingNetworkPeer,
        InputMode::EditingShareGrant,
        InputMode::CreatingShare,
        InputMode::BindingShare,
        InputMode::RenamingShareEntry,
        InputMode::EditingContactNickname,
        InputMode::ExportingLocationTrack,
    ] {
        assert!(mode.is_modal_editor(), "{mode:?} must own the keyboard");
    }
}

#[test]
fn test_message_event_empty_content() {
    let event = SwarmEvent::BroadcastMessage(MessageEvent {
        content: String::new(),
        peer_id: "peer1".to_string(),
        latency: None,
        nickname: None,
        msg_id: None,
        attachment: None,
        reply_to: None,
        encrypted: false,
    });
    match event {
        SwarmEvent::BroadcastMessage(me) => {
            assert_eq!(me.content, "");
            assert!(me.latency.is_none());
            assert!(me.nickname.is_none());
            assert!(me.msg_id.is_none());
        }
        _ => panic!("expected BroadcastMessage"),
    }
}

#[test]
fn test_is_nickname_only_predicate() {
    assert!(is_nickname_only("", Some("Alice"), false, false));
    assert!(is_nickname_only(" \t\n ", Some("Alice"), false, false));

    // No announced name means this is an empty body, not a name exchange.
    assert!(!is_nickname_only("", None, false, false));
    // Any real content or payload makes it a chat row on every lane.
    assert!(!is_nickname_only("hello", Some("Alice"), false, false));
    assert!(!is_nickname_only("", Some("Alice"), true, false));
    assert!(!is_nickname_only("", Some("Alice"), false, true));
}

#[test]
fn test_nickname_only_event_methods_agree_on_every_lane() {
    let attachment = crate::files::MessageAttachment {
        file_id: "file-1".to_string(),
        name: "notes.txt".to_string(),
        size: 4,
        mime: None,
    };
    let reply = crate::reply::ReplyRef::new("m0".to_string(), "Alice".to_string(), "hello");
    let message = |content: &str, nickname: Option<&str>, with_payload: bool| MessageEvent {
        content: content.to_string(),
        peer_id: "peer1".to_string(),
        latency: None,
        nickname: nickname.map(str::to_string),
        msg_id: None,
        attachment: with_payload.then(|| attachment.clone()),
        reply_to: with_payload.then(|| reply.clone()),
        encrypted: false,
    };
    let group = |content: &str, nickname: Option<&str>, with_payload: bool| GroupMessageEvent {
        group_id: "group-1".to_string(),
        content: content.to_string(),
        peer_id: "peer1".to_string(),
        nickname: nickname.map(str::to_string),
        msg_id: None,
        attachment: with_payload.then(|| attachment.clone()),
        reply_to: with_payload.then(|| reply.clone()),
    };

    assert!(message("", Some("Alice"), false).is_nickname_only());
    assert!(group(" \n ", Some("Alice"), false).is_nickname_only());
    assert!(SwarmEvent::BroadcastMessage(message("", Some("Alice"), false)).is_nickname_only());
    assert!(SwarmEvent::DirectMessage(message("", Some("Alice"), false)).is_nickname_only());
    assert!(SwarmEvent::GroupMessage(group("", Some("Alice"), false)).is_nickname_only());

    for with_payload in [false, true] {
        assert!(!message("hello", None, with_payload).is_nickname_only());
        assert!(!message("hello", Some("Alice"), with_payload).is_nickname_only());
        assert!(!message("", None, with_payload).is_nickname_only());
        assert!(!group("", None, with_payload).is_nickname_only());
        assert!(
            !SwarmEvent::Receipt {
                peer_id: "peer1".to_string(),
                ack_for: "m1".to_string(),
                kind: crate::messages::RECEIPT_KIND_DELIVERY_DM,
                received_at: None,
            }
            .is_nickname_only()
        );
    }
}

#[test]
fn test_usize_limit_to_i64_clamps_to_diesel_limit_domain() {
    assert_eq!(usize_limit_to_i64(0), 0);
    assert_eq!(usize_limit_to_i64(42), 42);
    if let Ok(max_usize) = usize::try_from(i64::MAX) {
        assert_eq!(usize_limit_to_i64(max_usize), i64::MAX);
    }
    assert_eq!(usize_limit_to_i64(usize::MAX), i64::MAX);
}
