use p2p_app::nickname::{NameOriginKind, name_origin, validate_nickname};

#[test]
fn chat_topic_matches_constant() {
    assert_eq!(p2p_app::api::chat_topic(), p2p_app::CHAT_TOPIC);
}

#[cfg(feature = "mobile")]
#[test]
fn mobile_chat_topic_matches_constant() {
    assert_eq!(p2p_app::mobile_api::chat_topic(), p2p_app::CHAT_TOPIC);
}

#[test]
fn name_origin_prefers_local_then_received_then_generated() {
    let local = name_origin(true, true);
    assert_eq!(local.kind, NameOriginKind::LocalNickname);
    assert_eq!(local.label, "Local nickname");

    let received = name_origin(false, true);
    assert_eq!(received.kind, NameOriginKind::ReceivedNickname);
    assert_eq!(received.label, "Received nickname");

    let generated = name_origin(false, false);
    assert_eq!(generated.kind, NameOriginKind::GeneratedPetname);
    assert_eq!(generated.label, "Generated petname");
}

#[test]
fn reaction_emoji_validation_rejects_empty() {
    assert!(p2p_app::reactions::validate_emoji("👍").is_ok());
    assert!(p2p_app::reactions::validate_emoji("").is_err());
}

#[test]
fn validate_nickname_rejects_blank_and_accepts_normal_name() {
    assert!(!validate_nickname("   "));
    assert!(validate_nickname("Alice"));
}
