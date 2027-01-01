use std::collections::HashMap;
use std::time::SystemTime;

use p2p_app::{
    BroadcastMessage, DirectMessage, NetworkSize, SwarmCommand, SwarmEvent,
    build_broadcast_message, current_timestamp, format_latency, format_system_time, gen_msg_id,
    now_timestamp, peer_display_name, short_peer_id,
};

// ---------------------------------------------------------------------------
// SwarmEvent tests
// ---------------------------------------------------------------------------

#[test]
fn swarm_event_broadcast_message() {
    let ev = SwarmEvent::BroadcastMessage(p2p_app::MessageEvent {
        content: "hello".into(),
        peer_id: "12D3KooWABC".into(),
        latency: Some("42ms".into()),
        nickname: Some("alice".into()),
        msg_id: Some("id1".into()),
        attachment: None,
        reply_to: None,
        encrypted: false,
    });
    assert!(format!("{ev:?}").contains("BroadcastMessage"));
}

#[test]
fn swarm_event_direct_message() {
    let ev = SwarmEvent::DirectMessage(p2p_app::MessageEvent {
        content: "dm".into(),
        peer_id: "12D3KooWABC".into(),
        latency: None,
        nickname: None,
        msg_id: None,
        attachment: None,
        reply_to: None,
        encrypted: false,
    });
    assert!(format!("{ev:?}").contains("DirectMessage"));
}

#[test]
fn swarm_event_receipt() {
    let ev = SwarmEvent::Receipt {
        peer_id: "12D3KooWABC".into(),
        ack_for: "msg-001".into(),
        kind: p2p_app::messages::RECEIPT_KIND_DELIVERY_DM,
        received_at: Some(1_234_567_890.0),
    };
    assert!(format!("{ev:?}").contains("Receipt"));
}

#[test]
fn swarm_event_peer_connected() {
    let ev = SwarmEvent::PeerConnected("12D3KooWABC".into());
    assert_eq!(format!("{ev:?}"), "PeerConnected(\"12D3KooWABC\")");
}

#[test]
fn swarm_event_peer_disconnected() {
    let ev = SwarmEvent::PeerDisconnected {
        peer_id: "12D3KooWABC".into(),
        at: 1.0,
    };
    assert_eq!(
        format!("{ev:?}"),
        "PeerDisconnected { peer_id: \"12D3KooWABC\", at: 1.0 }"
    );
}

#[test]
fn swarm_event_listen_addr_established() {
    let ev = SwarmEvent::ListenAddrEstablished("/ip4/0.0.0.0".into());
    assert_eq!(format!("{ev:?}"), "ListenAddrEstablished(\"/ip4/0.0.0.0\")");
}

#[cfg(feature = "mdns")]
#[test]
fn swarm_event_peer_discovered() {
    use libp2p::Multiaddr;
    let ev = SwarmEvent::PeerDiscovered {
        peer_id: "12D3KooWABC".into(),
        addresses: vec!["/ip4/127.0.0.1/tcp/9999".parse::<Multiaddr>().unwrap()],
    };
    assert!(format!("{ev:?}").contains("PeerDiscovered"));
}

#[cfg(feature = "mdns")]
#[test]
fn swarm_event_peer_expired() {
    let ev = SwarmEvent::PeerExpired {
        peer_id: "12D3KooWABC".into(),
    };
    assert!(format!("{ev:?}").contains("PeerExpired"));
}

// ---------------------------------------------------------------------------
// SwarmCommand tests
// ---------------------------------------------------------------------------

#[test]
fn swarm_command_publish() {
    let cmd = SwarmCommand::Publish {
        content: "hello".into(),
        nickname: Some("alice".into()),
        msg_id: Some("id1".into()),
        attachment: None,
        reply_to: None,
    };
    assert!(format!("{cmd:?}").contains("Publish"));
}

#[test]
fn swarm_command_send_dm() {
    let cmd = SwarmCommand::SendDm {
        peer_id: "12D3KooWABC".into(),
        content: "hello".into(),
        nickname: None,
        msg_id: None,
        ack_for: None,
        attachment: None,
        reply_to: None,
    };
    assert!(format!("{cmd:?}").contains("SendDm"));
}

// ---------------------------------------------------------------------------
// BroadcastMessage
// ---------------------------------------------------------------------------

#[test]
fn broadcast_message_fields() {
    let msg = BroadcastMessage {
        content: "hello".into(),
        sent_at: Some(1000.0),
        nickname: Some("alice".into()),
        msg_id: Some("id1".into()),
        attachment: None,
        reply_to: None,
    };
    assert_eq!(msg.content, "hello");
    assert_eq!(msg.sent_at, Some(1000.0));
    assert_eq!(msg.nickname, Some("alice".into()));
    assert_eq!(msg.msg_id, Some("id1".into()));
}

#[test]
fn broadcast_message_default() {
    let msg = BroadcastMessage::default();
    assert_eq!(msg.content, String::new());
    assert_eq!(msg.sent_at, None);
}

// ---------------------------------------------------------------------------
// DirectMessage
// ---------------------------------------------------------------------------

#[test]
fn direct_message_fields() {
    let msg = DirectMessage {
        content: "hi".into(),
        timestamp: 12345,
        sent_at: Some(1000.0),
        nickname: Some("bob".into()),
        msg_id: Some("id2".into()),
        ack_for: Some("orig_id".into()),
        seen_for: None,
        received_at: Some(2000.0),
        group_id: None,
        attachment: None,
        reply_to: None,
        encrypted: None,
    };
    assert_eq!(msg.content, "hi");
    assert_eq!(msg.timestamp, 12345);
    assert_eq!(msg.ack_for, Some("orig_id".into()));
}

#[test]
fn direct_message_default() {
    let msg = DirectMessage::default();
    assert_eq!(msg.content, String::new());
    assert_eq!(msg.timestamp, 0);
    assert_eq!(msg.ack_for, None);
}

// ---------------------------------------------------------------------------
// build_broadcast_message
// ---------------------------------------------------------------------------

#[test]
fn build_broadcast_message_sets_sent_at() {
    let msg = build_broadcast_message("hello".into(), None, None);
    assert_eq!(msg.content, "hello");
    assert!(msg.sent_at.is_some());
}

#[test]
fn build_broadcast_message_with_all_fields() {
    let msg = build_broadcast_message("hello".into(), Some("alice".into()), Some("msg42".into()));
    assert_eq!(msg.nickname, Some("alice".into()));
    assert_eq!(msg.msg_id, Some("msg42".into()));
}

// ---------------------------------------------------------------------------
// gen_msg_id
// ---------------------------------------------------------------------------

#[test]
fn gen_msg_id_is_non_empty() {
    assert_ne!(gen_msg_id(), "");
}

#[test]
fn gen_msg_ids_are_unique() {
    assert_ne!(gen_msg_id(), gen_msg_id());
}

// ---------------------------------------------------------------------------
// short_peer_id
// ---------------------------------------------------------------------------

#[test]
fn short_peer_id_last_8_chars() {
    assert_eq!(short_peer_id("12D3KooWHashABCD1234"), "ABCD1234");
}

#[test]
fn short_peer_id_shorter_than_8() {
    assert_eq!(short_peer_id("abc"), "abc");
}

// ---------------------------------------------------------------------------
// peer_display_name
// ---------------------------------------------------------------------------

#[test]
fn peer_display_name_prefers_local_nickname() {
    let mut local = HashMap::new();
    local.insert("peer1".into(), "LocalName".into());
    let received = HashMap::new();
    assert_eq!(peer_display_name("peer1", &local, &received), "LocalName");
}

#[test]
fn peer_display_name_falls_back_to_received() {
    let local = HashMap::new();
    let mut received = HashMap::new();
    received.insert("peer1".into(), "ReceivedName".into());
    assert_eq!(
        peer_display_name("peer1", &local, &received),
        "ReceivedName"
    );
}

#[test]
fn peer_display_name_falls_back_to_short_id() {
    assert_eq!(
        peer_display_name("12D3KooWHashXYZ", &HashMap::new(), &HashMap::new()),
        "WHashXYZ"
    );
}

// ---------------------------------------------------------------------------
// format_latency
// ---------------------------------------------------------------------------

#[test]
fn format_latency_unknown() {
    assert_eq!(format_latency(None, SystemTime::now()), "?");
}

#[test]
fn format_latency_sub_ms() {
    let now = SystemTime::now();
    let sent = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    assert_eq!(format_latency(Some(sent), now), "<1ms");
}

// ---------------------------------------------------------------------------
// current_timestamp
// ---------------------------------------------------------------------------

#[test]
fn current_timestamp_is_positive() {
    assert!(current_timestamp() > 1_700_000_000.0);
}

// ---------------------------------------------------------------------------
// now_timestamp
// ---------------------------------------------------------------------------

#[test]
fn now_timestamp_is_19_chars() {
    assert_eq!(now_timestamp().len(), 19);
}

// ---------------------------------------------------------------------------
// format_system_time
// ---------------------------------------------------------------------------

#[test]
fn format_system_time_contains_time_separators() {
    let s = format_system_time(SystemTime::now());
    assert!(s.contains(':'));
}

// ---------------------------------------------------------------------------
// NetworkSize
// ---------------------------------------------------------------------------

#[test]
fn network_size_display() {
    assert_eq!(NetworkSize::Small.to_string(), "Small");
    assert_eq!(NetworkSize::Medium.to_string(), "Medium");
    assert_eq!(NetworkSize::Large.to_string(), "Large");
}

#[test]
fn network_size_from_peer_count_classifications() {
    assert_eq!(NetworkSize::from_peer_count(0.0), NetworkSize::Small);
    assert_eq!(NetworkSize::from_peer_count(3.0), NetworkSize::Small);
    assert_eq!(NetworkSize::from_peer_count(4.0), NetworkSize::Medium);
    assert_eq!(NetworkSize::from_peer_count(15.0), NetworkSize::Medium);
    assert_eq!(NetworkSize::from_peer_count(16.0), NetworkSize::Large);
    assert_eq!(NetworkSize::from_peer_count(100.0), NetworkSize::Large);
}

#[test]
fn network_size_equality() {
    assert_eq!(NetworkSize::Small, NetworkSize::Small);
    assert_ne!(NetworkSize::Small, NetworkSize::Large);
}
