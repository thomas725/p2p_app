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
    assert_eq!(local.detail, "You set this nickname for the peer.");

    let received = name_origin(false, true);
    assert_eq!(received.kind, NameOriginKind::ReceivedNickname);
    assert_eq!(received.label, "Received nickname");
    assert_eq!(
        received.detail,
        "Announced by the peer. (Receipt time is not tracked.)"
    );

    let generated = name_origin(false, false);
    assert_eq!(generated.kind, NameOriginKind::GeneratedPetname);
    assert_eq!(generated.label, "Generated petname");
    assert_eq!(
        generated.detail,
        "No nickname was known, so a petname was assigned locally."
    );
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

#[test]
fn dht_mode_parse_and_label_round_trip() {
    use p2p_app::settings::DhtMode;
    assert_eq!(DhtMode::parse("off"), Some(DhtMode::Off));
    assert_eq!(DhtMode::parse(" public "), Some(DhtMode::Public));
    assert_eq!(DhtMode::parse("PRIVATE"), Some(DhtMode::Private));
    assert_eq!(DhtMode::parse("Off"), Some(DhtMode::Off));
    assert_eq!(DhtMode::parse("unknown"), None);
    assert_eq!(DhtMode::Off.as_str(), "off");
    assert_eq!(DhtMode::Public.as_str(), "public");
    assert_eq!(DhtMode::Private.as_str(), "private");
    assert_eq!(DhtMode::Off.label(), "Off");
    assert_eq!(DhtMode::Public.label(), "Public");
    assert_eq!(DhtMode::Private.label(), "Private");
    assert_eq!(DhtMode::Off.next(), DhtMode::Public);
    assert_eq!(DhtMode::Public.next(), DhtMode::Private);
    assert_eq!(DhtMode::Private.next(), DhtMode::Off);
}

#[test]
fn dht_mode_label_api_matches_fmt_for_all_modes() {
    for mode in ["off", "private", "public", "unknown"] {
        assert_eq!(
            p2p_app::api::dht_mode_label(mode),
            p2p_app::fmt::dht_mode_label(mode).to_owned()
        );
    }
}

#[test]
fn dht_mode_subtitle_api_matches_fmt_for_all_modes() {
    for mode in ["off", "private", "public", "unknown"] {
        assert_eq!(
            p2p_app::api::dht_mode_subtitle(mode),
            p2p_app::fmt::dht_mode_subtitle(mode).to_owned()
        );
    }
}

#[test]
fn dht_mode_subtitle_is_distinct_for_each_mode() {
    use p2p_app::settings::DhtMode;
    let off = p2p_app::fmt::dht_mode_subtitle(DhtMode::Off.as_str());
    let public = p2p_app::fmt::dht_mode_subtitle(DhtMode::Public.as_str());
    let private = p2p_app::fmt::dht_mode_subtitle(DhtMode::Private.as_str());
    assert_ne!(off, public);
    assert_ne!(off, private);
    assert_ne!(public, private);
    assert!(off.starts_with("Off:"));
    assert!(public.starts_with("Public:"));
    assert!(private.starts_with("Private:"));
}

#[test]
fn dht_mode_api_rejects_invalid_mode_before_db_write() {
    let err = p2p_app::api::set_dht_mode("not-a-mode").unwrap_err();
    assert!(err.contains("invalid DHT mode"));
}

#[test]
fn parse_relay_addrs_blank_input_has_no_default_relay() {
    // Decision (2026-12-20): no default third-party relay ships; an unset or
    // blank relay config must yield no relays, never a built-in endpoint.
    assert_eq!(p2p_app::relay::parse_relay_addrs(""), Vec::<_>::new());
    assert_eq!(p2p_app::relay::parse_relay_addrs(" ,  ,"), Vec::<_>::new());
}

#[test]
fn direct_invite_accept_rejects_invalid_invite() {
    assert!(p2p_app::direct_invite::accept("not-a-valid-invite").is_err());
}

#[test]
fn direct_invite_generated_notice_mentions_copy_and_invite() {
    let summary = p2p_app::direct_invite::DirectInviteSummary {
        invite: "SIGNED-INVITE".to_string(),
        peer_id: "12D3KooW".to_string(),
        addresses: vec!["/ip4/1.2.3.4/tcp/1".to_string()],
        issued_at: 10,
        expires_at: 20,
    };
    let notice = p2p_app::direct_invite::generated_notice(&summary);
    assert!(notice.contains("copied to clipboard"));
    assert!(notice.contains("valid until 20 unix seconds"));
    assert!(notice.contains("1 address(es)"));
    assert!(notice.contains("SIGNED-INVITE"));
}

#[test]
fn reply_ref_canonicalized_collapses_preview_to_one_line() {
    let r = p2p_app::reply::ReplyRef {
        msg_id: "m1".to_string(),
        sender: "Alice".to_string(),
        preview: "hello\nworld".to_string(),
    }
    .canonicalized();
    assert_eq!(r.preview, "hello world");
    assert_eq!(r.sender, "Alice");
}

#[test]
fn preview_line_collapses_whitespace() {
    assert_eq!(
        p2p_app::mobile_api::preview_line("hello\n  world"),
        "hello world"
    );
}
