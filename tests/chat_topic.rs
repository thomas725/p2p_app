#[test]
fn chat_topic_matches_constant() {
    assert_eq!(p2p_app::api::chat_topic(), p2p_app::CHAT_TOPIC);
}

#[cfg(feature = "mobile")]
#[test]
fn mobile_chat_topic_matches_constant() {
    assert_eq!(p2p_app::mobile_api::chat_topic(), p2p_app::CHAT_TOPIC);
}
