use p2p_app_test_support as test_utils;
use test_utils::with_test_db;

#[test]
fn external_transport_names_are_stable() {
    for (transport, name) in [
        (
            p2p_app::interop::ExternalTransport::TelegramBot,
            "telegram_bot",
        ),
        (
            p2p_app::interop::ExternalTransport::SignalBridge,
            "signal_bridge",
        ),
        (
            p2p_app::interop::ExternalTransport::WhatsAppBridge,
            "whatsapp_bridge",
        ),
        (p2p_app::interop::ExternalTransport::Tox, "tox"),
    ] {
        assert_eq!(transport.as_str(), name);
        assert_eq!(
            p2p_app::interop::ExternalTransport::parse(name),
            Some(transport)
        );
    }
    assert_eq!(p2p_app::interop::ExternalTransport::parse("unknown"), None);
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

#[test]
fn upsert_external_contact_updates_display() {
    with_test_db(|| {
        let id = p2p_app::interop::ExternalIdentity {
            transport: p2p_app::interop::ExternalTransport::Tox,
            external_id: "PK123".to_owned(),
            display: "old".to_owned(),
        };
        p2p_app::interop::store::upsert_external_contact(&id).expect("insert");
        let updated = p2p_app::interop::ExternalIdentity {
            display: "new".to_owned(),
            ..id
        };
        p2p_app::interop::store::upsert_external_contact(&updated).expect("update");

        let msg = p2p_app::interop::InboundMessage {
            from: updated,
            body: "hi".to_owned(),
        };
        p2p_app::interop::store::record_inbound_external_message(&msg).expect("record");
        let rows = p2p_app::interop::store::list_external_messages(
            p2p_app::interop::ExternalTransport::Tox,
            "PK123",
        )
        .expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].body, "hi");
    });
}

#[test]
fn message_direction_round_trips() {
    for (direction, name) in [
        (p2p_app::interop::MessageDirection::Inbound, "in"),
        (p2p_app::interop::MessageDirection::Outbound, "out"),
    ] {
        assert_eq!(direction.as_str(), name);
        assert_eq!(
            p2p_app::interop::MessageDirection::parse(name),
            Some(direction)
        );
    }
    assert_eq!(p2p_app::interop::MessageDirection::parse("sideways"), None);
}

#[test]
fn multiple_transports_are_isolated() {
    with_test_db(|| {
        let tox = p2p_app::interop::InboundMessage {
            from: p2p_app::interop::ExternalIdentity {
                transport: p2p_app::interop::ExternalTransport::Tox,
                external_id: "same-id".to_owned(),
                display: "tox".to_owned(),
            },
            body: "hello tox".to_owned(),
        };
        let tg = p2p_app::interop::InboundMessage {
            from: p2p_app::interop::ExternalIdentity {
                transport: p2p_app::interop::ExternalTransport::TelegramBot,
                external_id: "same-id".to_owned(),
                display: "tg".to_owned(),
            },
            body: "hello tg".to_owned(),
        };
        p2p_app::interop::store::record_inbound_external_message(&tox).expect("tox");
        p2p_app::interop::store::record_inbound_external_message(&tg).expect("tg");
        let tox_rows = p2p_app::interop::store::list_external_messages(
            p2p_app::interop::ExternalTransport::Tox,
            "same-id",
        )
        .expect("list tox");
        let tg_rows = p2p_app::interop::store::list_external_messages(
            p2p_app::interop::ExternalTransport::TelegramBot,
            "same-id",
        )
        .expect("list tg");
        assert_eq!(tox_rows.len(), 1);
        assert_eq!(tg_rows.len(), 1);
        assert_eq!(tox_rows[0].body, "hello tox");
        assert_eq!(tg_rows[0].body, "hello tg");
    });
}

#[test]
fn outbound_external_message_round_trips() {
    with_test_db(|| {
        let id = p2p_app::interop::ExternalIdentity {
            transport: p2p_app::interop::ExternalTransport::Tox,
            external_id: "PKOUT".to_owned(),
            display: "peer".to_owned(),
        };
        let row_id = p2p_app::interop::store::record_outbound_external_message(&id, "outbound")
            .expect("record");
        assert!(row_id > 0);
        let rows = p2p_app::interop::store::list_external_messages(
            p2p_app::interop::ExternalTransport::Tox,
            "PKOUT",
        )
        .expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].direction, "out");
        assert_eq!(rows[0].body, "outbound");
    });
}
