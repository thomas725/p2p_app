use p2p_app_test_support as test_utils;
use test_utils::with_test_db;

#[test]
fn external_transport_names_are_stable() {
    assert_eq!(
        p2p_app::interop::ExternalTransport::TelegramBot.as_str(),
        "telegram_bot"
    );
    assert_eq!(
        p2p_app::interop::ExternalTransport::SignalBridge.as_str(),
        "signal_bridge"
    );
    assert_eq!(
        p2p_app::interop::ExternalTransport::WhatsAppBridge.as_str(),
        "whatsapp_bridge"
    );
    assert_eq!(p2p_app::interop::ExternalTransport::Tox.as_str(), "tox");
}

#[test]
fn inbound_external_message_round_trips() {
    with_test_db(|| {
        let msg = p2p_app::interop::InboundMessage {
            from: p2p_app::interop::ExternalIdentity {
                transport: p2p_app::interop::ExternalTransport::Tox,
                external_id: "ABCDEF0123".to_owned(),
                display: "Trifa peer".to_owned(),
            },
            body: "hello".to_owned(),
        };
        let id = p2p_app::interop::store::record_inbound_external_message(&msg).expect("record");
        assert!(id > 0);
        let rows = p2p_app::interop::store::list_external_messages(
            p2p_app::interop::ExternalTransport::Tox,
            "ABCDEF0123",
        )
        .expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].body, "hello");
        assert_eq!(rows[0].direction, "in");
        assert_eq!(rows[0].transport, "tox");
    });
}
