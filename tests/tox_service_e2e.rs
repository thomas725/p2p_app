#![cfg(feature = "tox")]

use p2p_app::interop::{ExternalTransport, service, store, tox::ToxNode};
use p2p_app_test_support as test_utils;
use std::time::{Duration, Instant};

#[test]
fn tox_service_receives_and_persists_mapped_message() {
    test_utils::with_test_db(|| {
        let service_pk = service::start_tox_service().expect("start service");
        let service_port = service::tox_service_udp_port().expect("service port");
        let service_pk_bytes = p2p_app::interop::tox::hex_decode(&service_pk).expect("pk hex");
        let service_pk_arr: [u8; 32] = service_pk_bytes.try_into().expect("pk len");

        let mut peer = ToxNode::new().expect("peer");
        let peer_pk = peer.public_key();
        let peer_pk_hex = peer.public_key_hex();
        let peer_port = peer.udp_port().expect("peer port");

        peer.bootstrap("127.0.0.1", service_port, &service_pk_arr)
            .expect("peer bootstrap service");
        service::tox_service_bootstrap("127.0.0.1", peer_port, peer_pk)
            .expect("service bootstrap peer");
        service::tox_service_add_friend(&peer_pk_hex).expect("service add peer");
        peer.add_friend_norequest(&service_pk_arr)
            .expect("peer add service");

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut sent = false;
        while Instant::now() < deadline {
            peer.iterate();
            let _ = peer.send_message(0, "hello via tox service");
            // message may fail until connected; keep trying
            let msgs = store::list_external_messages(ExternalTransport::Tox, "friend:0")
                .unwrap_or_default();
            if msgs.iter().any(|m| m.body == "hello via tox service") {
                sent = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        service::stop_tox_service().expect("stop service");
        assert!(sent, "service did not persist received tox message");
    });
}
