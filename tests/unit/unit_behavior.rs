use super::*;

#[test]
fn constants_are_stable() {
    assert_eq!(DM_PROTOCOL_NAME, "/p2p-chat/dm/1.0.0");
    assert_eq!(CHAT_TOPIC, "test-net");
}

#[test]
fn call_protocol_name_is_stable() {
    assert_eq!(CALL_PROTOCOL_NAME, "/p2p-chat/call/1.0.0");
}

#[test]
fn typing_protocol_name_is_stable() {
    assert_eq!(TYPING_PROTOCOL_NAME, "/p2p-chat/typing/1.0.0");
}

#[test]
fn typing_signal_builder_and_json_roundtrip() {
    let started = TypingSignal::new(true);
    assert!(started.is_typing);
    assert!(started.timestamp > 0.0);
    let json = serde_json::to_string(&started).expect("serialize");
    let parsed: TypingSignal = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(parsed.is_typing, started.is_typing);
    // JSON round-trips of an f64 can lose a few ULPs; compare with a tolerance.
    assert!((parsed.timestamp - started.timestamp).abs() < f64::EPSILON * started.timestamp);

    let stopped: TypingSignal =
        serde_json::from_str(r#"{"is_typing":false}"#).expect("default timestamp");
    assert!(!stopped.is_typing);
    assert_eq!(stopped.timestamp, 0.0);
    assert!(!TypingAck::default().ok, "the wire handler sends ok = true");
}

#[test]
fn call_signal_builder_and_json_roundtrip() {
    let sig = CallSignal::new(CallSignalKind::Invite, "c1".into());
    assert_eq!(sig.kind, CallSignalKind::Invite);
    assert_eq!(sig.call_id, "c1");
    assert!(sig.descriptor.is_none());
    let json = serde_json::to_string(&sig).expect("serialize");
    let parsed: CallSignal = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(parsed.kind, CallSignalKind::Invite);
    assert_eq!(parsed.call_id, "c1");
    assert!(parsed.descriptor.is_none());
}

/// The wire tokens are part of the protocol: every kind serializes to its
/// lowercase name, parses back, and the text boundary used by the Dart/web
/// callers round-trips through `FromStr`/`Display`.
#[test]
fn call_signal_kind_tokens_are_stable() {
    for (kind, token) in [
        (CallSignalKind::Invite, "invite"),
        (CallSignalKind::Accept, "accept"),
        (CallSignalKind::Reject, "reject"),
        (CallSignalKind::End, "end"),
    ] {
        assert_eq!(kind.as_str(), token);
        assert_eq!(kind.to_string(), token);
        assert_eq!(token.parse::<CallSignalKind>(), Ok(kind));
        let encoded = serde_json::to_string(&kind).expect("serialize kind");
        assert_eq!(encoded, format!("\"{token}\""));
        assert_eq!(
            serde_json::from_str::<CallSignalKind>(&encoded).expect("deserialize kind"),
            kind
        );
    }
    assert!(
        "ring".parse::<CallSignalKind>().is_err(),
        "an unknown kind must not parse"
    );
}

/// An unknown `kind` token now fails at decode time instead of reaching the
/// handler as an unchecked string.
#[test]
fn call_signal_rejects_unknown_kind_on_decode() {
    let decoded = serde_json::from_str::<CallSignal>(
        r#"{"kind":"ring","call_id":"c1","timestamp":0.0,"descriptor":null}"#,
    );
    assert!(decoded.is_err(), "unknown kind must not deserialize");
    // A missing `kind` is likewise rejected — the field has no default.
    let missing = serde_json::from_str::<CallSignal>(r#"{"call_id":"c1"}"#);
    assert!(missing.is_err(), "kind is required");
}

#[test]
fn call_signal_ack_default_is_not_ok() {
    let ack = CallSignalAck::default();
    assert!(!ack.ok);
    assert!(ack.reason.is_none());
}

#[test]
fn direct_message_default_is_empty() {
    let dm = DirectMessage::default();
    assert_eq!(dm.content, "");
    assert_eq!(dm.timestamp, 0);
    assert!(dm.sent_at.is_none());
    assert!(dm.nickname.is_none());
    assert!(dm.msg_id.is_none());
    assert!(dm.ack_for.is_none());
    assert!(dm.received_at.is_none());
}

#[test]
fn broadcast_message_default_is_empty() {
    let msg = BroadcastMessage::default();
    assert_eq!(msg.content, "");
    assert!(msg.sent_at.is_none());
    assert!(msg.nickname.is_none());
    assert!(msg.msg_id.is_none());
}

#[test]
fn direct_message_json_roundtrip() {
    let dm = DirectMessage {
        content: "hello".to_string(),
        timestamp: 123,
        sent_at: Some(1.2),
        nickname: Some("nick".to_string()),
        msg_id: Some("m1".to_string()),
        ack_for: Some("ack".to_string()),
        seen_for: None,
        received_at: Some(3.4),
        group_id: None,
        attachment: None,
        reply_to: None,
        encrypted: None,
    };
    let json = serde_json::to_string(&dm).expect("serialize");
    let parsed: DirectMessage = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(parsed.content, "hello");
    assert_eq!(parsed.nickname.as_deref(), Some("nick"));
    assert_eq!(parsed.msg_id.as_deref(), Some("m1"));
    assert_eq!(parsed.ack_for.as_deref(), Some("ack"));
}

#[test]
fn build_behaviour_for_all_network_sizes() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let key = libp2p_identity::Keypair::generate_ed25519();
        let _small = build_behaviour(
            &key,
            NetworkSize::Small,
            libp2p::relay::client::new(key.public().to_peer_id()).1,
        );
        let _medium = build_behaviour(
            &key,
            NetworkSize::Medium,
            libp2p::relay::client::new(key.public().to_peer_id()).1,
        );
        let _large = build_behaviour(
            &key,
            NetworkSize::Large,
            libp2p::relay::client::new(key.public().to_peer_id()).1,
        );
    });
}
