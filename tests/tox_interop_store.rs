use p2p_app::api;
use p2p_app::interop::{self, ExternalTransport};
use p2p_app_test_support as test_utils;

#[test]
fn mapped_incoming_tox_message_persists_and_lists_via_api() {
    test_utils::with_test_db(|| {
        let id = api::interop::record_inbound_external_message(
            "tox",
            "ABCDEF0123456789ABCDEF0123456789",
            "tox:ABCDEF012345",
            "hello from trifa interop",
        )
        .expect("store");
        assert!(id > 0);

        let msgs = api::interop::list_external_messages("tox", "ABCDEF0123456789ABCDEF0123456789")
            .expect("list");
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].transport, "tox");
        assert_eq!(msgs[0].direction, "in");
        assert_eq!(msgs[0].body, "hello from trifa interop");

        let contacts =
            interop::store::list_external_contacts(ExternalTransport::Tox).expect("contacts");
        assert_eq!(contacts.len(), 1);
        assert_eq!(contacts[0].external_id, "ABCDEF0123456789ABCDEF0123456789");
    });
}
