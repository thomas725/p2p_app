//! Tests for behavior.rs module via libp2p behavior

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

use p2p_app_test_support as test_utils;
use serial_test::serial;
use test_utils::with_test_db;

#[test]
fn test_behavior_constants() {
    assert_eq!(p2p_app::behavior::DM_PROTOCOL_NAME, "/p2p-chat/dm/1.0.0");
    assert_eq!(p2p_app::behavior::CHAT_TOPIC, "test-net");
}

#[test]
fn test_direct_message_default() {
    let dm = p2p_app::behavior::DirectMessage::default();
    assert_eq!(dm.content, "");
    assert_eq!(dm.timestamp, 0);
}

#[test]
fn test_broadcast_message_default() {
    let bm = p2p_app::behavior::BroadcastMessage::default();
    assert_eq!(bm.content, "");
}

#[test]
fn test_direct_message_serialization() {
    use serde_json;
    let dm = p2p_app::behavior::DirectMessage {
        content: "hello".to_string(),
        timestamp: 12345,
        sent_at: Some(1_234_567_890.0),
        nickname: Some("Alice".to_string()),
        msg_id: Some("msg-1".to_string()),
        ack_for: None,
        seen_for: None,
        received_at: None,
        group_id: None,
        reply_to: None,
        attachment: None,
        encrypted: None,
    };
    let json = serde_json::to_string(&dm).unwrap();
    assert!(json.contains("hello"));
}

#[test]
fn test_broadcast_message_serialization() {
    use serde_json;
    let bm = p2p_app::behavior::BroadcastMessage {
        content: "broadcast test".to_string(),
        sent_at: Some(1_234_567_890.0),
        nickname: Some("Bob".to_string()),
        msg_id: Some("bcast-1".to_string()),
        reply_to: None,
        attachment: None,
    };
    let json = serde_json::to_string(&bm).unwrap();
    assert!(json.contains("broadcast test"));
}

#[serial]
#[test]
fn test_build_behaviour_creates_app_behaviour() {
    with_test_db(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let keypair = p2p_app::get_libp2p_identity().unwrap();
                let _behaviour = p2p_app::build_behaviour(
                    &keypair,
                    p2p_app::network::NetworkSize::Small,
                    libp2p::relay::client::new(keypair.public().to_peer_id()).1,
                );
            });
    });
}

#[serial]
#[test]
fn test_build_behaviour_medium_network() {
    with_test_db(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let keypair = p2p_app::get_libp2p_identity().unwrap();
                let _behaviour = p2p_app::build_behaviour(
                    &keypair,
                    p2p_app::network::NetworkSize::Medium,
                    libp2p::relay::client::new(keypair.public().to_peer_id()).1,
                );
            });
    });
}

#[serial]
#[test]
fn test_build_behaviour_large_network() {
    with_test_db(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let keypair = p2p_app::get_libp2p_identity().unwrap();
                let _behaviour = p2p_app::build_behaviour(
                    &keypair,
                    p2p_app::network::NetworkSize::Large,
                    libp2p::relay::client::new(keypair.public().to_peer_id()).1,
                );
            });
    });
}

#[test]
fn test_direct_message_fields() {
    let dm = p2p_app::behavior::DirectMessage {
        content: "test".to_string(),
        timestamp: 99,
        sent_at: Some(1.0),
        nickname: Some("nick".to_string()),
        msg_id: Some("id".to_string()),
        ack_for: Some("orig".to_string()),
        seen_for: None,
        received_at: Some(2.0),
        group_id: None,
        reply_to: None,
        attachment: None,
        encrypted: None,
    };
    assert_eq!(dm.content, "test");
    assert_eq!(dm.timestamp, 99);
    assert_eq!(dm.ack_for.as_deref(), Some("orig"));
    assert_eq!(dm.received_at, Some(2.0));
}

#[test]
fn test_broadcast_message_fields() {
    let bm = p2p_app::behavior::BroadcastMessage {
        content: "hello".to_string(),
        sent_at: Some(3.0),
        nickname: None,
        msg_id: Some("bm-id".to_string()),
        reply_to: None,
        attachment: None,
    };
    assert_eq!(bm.content, "hello");
    assert!(bm.nickname.is_none());
}

#[serial]
#[test]
fn test_direct_message_clone() {
    let dm = p2p_app::behavior::DirectMessage {
        content: "test".to_string(),
        timestamp: 100,
        sent_at: Some(1.0),
        nickname: Some("nick".to_string()),
        msg_id: Some("id".to_string()),
        ack_for: None,
        seen_for: None,
        received_at: Some(2.0),
        group_id: None,
        reply_to: None,
        attachment: None,
        encrypted: None,
    };
    let cloned = dm.clone();
    assert_eq!(dm.content, cloned.content);
    assert_eq!(dm.timestamp, cloned.timestamp);
}

#[serial]
#[test]
fn test_broadcast_message_clone() {
    let bm = p2p_app::behavior::BroadcastMessage {
        content: "broadcast".to_string(),
        sent_at: Some(1.5),
        nickname: Some("sender".to_string()),
        msg_id: Some("b-id".to_string()),
        reply_to: None,
        attachment: None,
    };
    let cloned = bm.clone();
    assert_eq!(bm.content, cloned.content);
}

#[serial]
#[test]
fn test_build_behaviour_returns_valid_behaviour() {
    with_test_db(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let keypair = p2p_app::get_libp2p_identity().unwrap();
                let _behaviour = p2p_app::build_behaviour(
                    &keypair,
                    p2p_app::network::NetworkSize::Small,
                    libp2p::relay::client::new(keypair.public().to_peer_id()).1,
                );
            });
    });
}

#[serial]
#[test]
fn test_build_swarm_small_network() {
    with_test_db(|| {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _guard = rt.enter();
        let result = p2p_app::behavior::build_swarm(p2p_app::network::NetworkSize::Small);
        assert!(result.is_ok());
    });
}

#[serial]
#[test]
fn test_build_swarm_supports_dnsaddr_bootstrap_multiaddrs() {
    with_test_db(|| {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _guard = rt.enter();
        let mut swarm = p2p_app::behavior::build_swarm(p2p_app::network::NetworkSize::Small)
            .expect("swarm should build");

        // Regression: the default public bootstrap peers use /dnsaddr/ multiaddrs.
        // Without libp2p DNS support the transport rejects them as "Multiaddr is
        // not supported" before any network attempt, which broke public bootstrap.
        let addr: libp2p::Multiaddr =
            "/dnsaddr/bootstrap.libp2p.io/p2p/QmNnooDu7bfjPFoTZYxMNLWUQJyrVwtbZg5gBMjTezGAJN"
                .parse()
                .expect("dnsaddr multiaddr should parse");

        match swarm.dial(addr) {
            Ok(()) => {}
            Err(e) => {
                let msg = e.to_string();
                assert!(
                    !msg.contains("Multiaddr is not supported"),
                    "dnsaddr bootstrap multiaddr should be supported by the swarm transport, got: {msg}"
                );
                assert!(
                    !msg.contains("no protocol"),
                    "dnsaddr bootstrap multiaddr should be supported by the swarm transport, got: {msg}"
                );
            }
        }
    });
}

#[test]
fn test_direct_message_serialization_roundtrip() {
    use p2p_app::behavior::DirectMessage;
    let dm = DirectMessage {
        content: "roundtrip".to_string(),
        timestamp: 999,
        sent_at: Some(1.5),
        nickname: Some("Bob".to_string()),
        msg_id: Some("dm-42".to_string()),
        ack_for: Some("orig-7".to_string()),
        seen_for: None,
        received_at: Some(3.0),
        group_id: None,
        reply_to: None,
        attachment: None,
        encrypted: None,
    };
    let json = serde_json::to_string(&dm).unwrap();
    let parsed: DirectMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.content, "roundtrip");
    assert_eq!(parsed.timestamp, 999);
    assert_eq!(parsed.nickname.as_deref(), Some("Bob"));
    assert_eq!(parsed.ack_for.as_deref(), Some("orig-7"));
}

#[cfg(feature = "upnp")]
#[serial]
#[test]
fn upnp_behaviour_is_off_in_lan_only_mode_and_on_otherwise() {
    with_test_db(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let keypair = p2p_app::get_libp2p_identity().unwrap();

                p2p_app::settings::set_lan_only(true).unwrap();
                let lan_only = p2p_app::build_behaviour(
                    &keypair,
                    p2p_app::network::NetworkSize::Small,
                    libp2p::relay::client::new(keypair.public().to_peer_id()).1,
                )
                .unwrap();
                assert!(!lan_only.upnp.is_enabled(), "LAN-only must not map ports");

                p2p_app::settings::set_lan_only(false).unwrap();
                let normal = p2p_app::build_behaviour(
                    &keypair,
                    p2p_app::network::NetworkSize::Small,
                    libp2p::relay::client::new(keypair.public().to_peer_id()).1,
                )
                .unwrap();
                assert!(normal.upnp.is_enabled(), "UPnP stays on outside LAN-only");
            });
    });
}
