#![cfg(feature = "tox")]

use p2p_app::api;
use p2p_app::interop::{
    self, ExternalTransport, store, tox::TOX_HASH_LENGTH, tox::TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK,
    tox::ToxNode,
};
use p2p_app_test_support as test_utils;
use std::time::{Duration, Instant};

#[test]
fn tox_service_msgv3_tracks_resends_and_auto_acks() {
    test_utils::with_test_db(|| {
        let service_pk = interop::service::start_tox_service().expect("start service");
        let service_port = interop::service::tox_service_udp_port().expect("service port");
        let service_pk_bytes = interop::tox::hex_decode(&service_pk).expect("pk hex");
        let service_pk_arr: [u8; 32] = service_pk_bytes.try_into().expect("pk len");

        let mut peer = ToxNode::new().expect("peer");
        let peer_pk_hex = peer.public_key_hex();
        let peer_port = peer.udp_port().expect("peer port");

        peer.bootstrap("127.0.0.1", service_port, &service_pk_arr)
            .expect("peer bootstrap service");
        api::interop::tox_service_bootstrap("127.0.0.1", peer_port, &peer_pk_hex)
            .expect("service bootstrap peer");
        api::interop::tox_service_add_friend(&peer_pk_hex).expect("service add peer");
        peer.add_friend_norequest(&service_pk_arr)
            .expect("peer add service");

        // Wait for connection.
        let deadline = Instant::now()
            .checked_add(Duration::from_secs(10))
            .expect("deadline overflow");
        while Instant::now() < deadline {
            peer.iterate();
            if peer.friend_connection_status(0).unwrap_or(0) != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        // 1) Send tracked from service; peer acks; pending should clear.
        let msg_id_hex = {
            let deadline = Instant::now()
                .checked_add(Duration::from_secs(10))
                .expect("deadline overflow");
            loop {
                peer.iterate();
                match api::interop::tox_send_tracked(&peer_pk_hex, "hello tracked") {
                    Ok(id) => break id,
                    Err(_) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(50))
                    }
                    Err(e) => panic!("send tracked: {e}"),
                }
            }
        };
        let pending = api::interop::list_tox_pending_msgv3().expect("pending");
        assert!(pending.iter().any(|p| p.msg_id_hex == msg_id_hex));

        let deadline = Instant::now()
            .checked_add(Duration::from_secs(10))
            .expect("deadline overflow");
        let mut cleared = false;
        while Instant::now() < deadline {
            peer.iterate();
            for m in peer.drain_messages() {
                let text = String::from_utf8_lossy(&m.body).into_owned();
                if let Some((id, body)) = ToxNode::parse_msgv3_payload(&text) {
                    assert_eq!(body, "hello tracked");
                    peer.send_high_level_ack(0, &id).expect("ack");
                }
            }
            let pending = api::interop::list_tox_pending_msgv3().expect("pending");
            if !pending.iter().any(|p| p.msg_id_hex == msg_id_hex) {
                cleared = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(cleared, "pending msgv3 was not cleared by ACK");

        // 2) Peer sends tracked message to service; service should auto-ack and store body.
        let mut tracker = interop::tox::MsgV3AckTracker::new();
        let _peer_msg_id = peer
            .send_msgv3_tracked(0, "hello from peer", &mut tracker)
            .expect("peer send tracked");
        let deadline = Instant::now()
            .checked_add(Duration::from_secs(10))
            .expect("deadline overflow");
        let mut stored = false;
        let mut acked = false;
        while Instant::now() < deadline {
            peer.iterate();
            for m in peer.drain_messages() {
                if m.message_type == TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK
                    && m.body.len() == TOX_HASH_LENGTH
                {
                    let mut id = [0_u8; TOX_HASH_LENGTH];
                    id.copy_from_slice(&m.body);
                    tracker.mark_acked(&id);
                    acked = tracker.pending_count() == 0;
                }
            }
            let msgs =
                api::interop::list_external_messages("tox", &peer_pk_hex).unwrap_or_default();
            if msgs.iter().any(|m| m.body == "hello from peer") {
                stored = true;
            }
            if stored && acked {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        api::interop::stop_tox_service().expect("stop service");
        assert!(stored, "service did not store incoming tracked message");
        assert!(acked, "service did not auto-ack tracked message");
    });
}

#[test]
fn tox_service_resends_pending_msgv3() {
    test_utils::with_test_db(|| {
        let msg_id = ToxNode::messagev3_new_id().expect("id");
        let msg_id_hex = interop::tox::hex_encode(&msg_id);

        let mut peer = ToxNode::new().expect("peer");
        let peer_pk_hex = peer.public_key_hex();
        let peer_port = peer.udp_port().expect("peer port");

        let service_pk = interop::service::start_tox_service().expect("start service");
        let service_port = interop::service::tox_service_udp_port().expect("service port");
        let service_pk_bytes = interop::tox::hex_decode(&service_pk).expect("pk hex");
        let service_pk_arr: [u8; 32] = service_pk_bytes.try_into().expect("pk len");

        peer.bootstrap("127.0.0.1", service_port, &service_pk_arr)
            .expect("peer bootstrap service");
        api::interop::tox_service_bootstrap("127.0.0.1", peer_port, &peer_pk_hex)
            .expect("service bootstrap peer");
        let friend_num =
            api::interop::tox_service_add_friend(&peer_pk_hex).expect("service add peer");
        peer.add_friend_norequest(&service_pk_arr)
            .expect("peer add service");

        let deadline = Instant::now()
            .checked_add(Duration::from_secs(10))
            .expect("deadline overflow");
        while Instant::now() < deadline {
            peer.iterate();
            if peer.friend_connection_status(0).unwrap_or(0) != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        // Insert pending before any send; service resend loop should deliver it.
        store::upsert_tox_pending_msgv3(&msg_id_hex, friend_num, "resent by service")
            .expect("upsert pending");

        let deadline = Instant::now()
            .checked_add(Duration::from_secs(12))
            .expect("deadline overflow");
        let mut received = false;
        while Instant::now() < deadline {
            peer.iterate();
            for m in peer.drain_messages() {
                let text = String::from_utf8_lossy(&m.body).into_owned();
                if let Some((id, body)) = ToxNode::parse_msgv3_payload(&text)
                    && interop::tox::hex_encode(&id) == msg_id_hex
                    && body == "resent by service"
                {
                    let _ = peer.send_high_level_ack(0, &id);
                    received = true;
                }
            }
            let pending = api::interop::list_tox_pending_msgv3().expect("pending");
            if received && !pending.iter().any(|p| p.msg_id_hex == msg_id_hex) {
                api::interop::stop_tox_service().expect("stop service");
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        api::interop::stop_tox_service().expect("stop service");
        panic!("service did not resend/clear pending msgv3 (received={received})");
    });
}
