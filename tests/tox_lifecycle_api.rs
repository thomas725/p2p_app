#![cfg(feature = "tox")]

use p2p_app::api;
use p2p_app::interop::{self, ExternalTransport, tox::ToxNode};
use p2p_app_test_support as test_utils;
use std::time::{Duration, Instant};

#[test]
fn tox_service_lifecycle_api_receives_and_lists_message() {
    test_utils::with_test_db(|| {
        let service_pk = api::interop::start_tox_service().expect("start tox service");
        let service_port = interop::service::tox_service_udp_port().expect("service port");
        let service_pk_bytes = interop::tox::hex_decode(&service_pk).expect("pk hex");
        let service_pk_arr: [u8; 32] = service_pk_bytes.try_into().expect("pk len");

        let mut peer = ToxNode::new().expect("peer");
        let peer_pk = peer.public_key();
        let peer_pk_hex = peer.public_key_hex();
        let peer_port = peer.udp_port().expect("peer port");

        peer.bootstrap("127.0.0.1", service_port, &service_pk_arr)
            .expect("peer bootstrap service");
        api::interop::tox_service_bootstrap("127.0.0.1", peer_port, &peer_pk_hex)
            .expect("service bootstrap peer");
        api::interop::tox_service_add_friend(&peer_pk_hex).expect("service add peer");
        peer.add_friend_norequest(&service_pk_arr)
            .expect("peer add service");

        let deadline = Instant::now()
            .checked_add(Duration::from_secs(10))
            .expect("deadline overflow");
        let mut delivered = false;
        while Instant::now() < deadline {
            peer.iterate();
            let _ = peer.send_message(0, "hello via lifecycle api");
            let msgs =
                api::interop::list_external_messages("tox", &peer_pk_hex).unwrap_or_default();
            if msgs.iter().any(|m| m.body == "hello via lifecycle api") {
                delivered = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        api::interop::stop_tox_service().expect("stop tox service");
        assert!(delivered, "tox lifecycle API flow did not persist message");

        let msgs = api::interop::list_external_messages("tox", &peer_pk_hex).expect("list");
        assert_eq!(msgs[0].transport, "tox");
        assert_eq!(msgs[0].external_id, peer_pk_hex);
        assert_eq!(msgs[0].direction, "in");
    });
}
