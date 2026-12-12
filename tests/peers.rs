//! Tests for peers.rs module

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

use p2p_app_test_support as test_utils;
use serial_test::serial;
use test_utils::with_test_db;

// ── save_peer / load_peers ────────────────────────────────────────────────────

#[serial]
#[test]
fn test_save_peer_creates_record() {
    with_test_db(|| {
        let peer = p2p_app::save_peer("peer-001", &["addr1".to_string()]).unwrap();
        assert_eq!(peer.peer_id, "peer-001");
        assert_eq!(peer.addresses, "addr1");
    });
}

#[serial]
#[test]
fn test_save_peer_multiple_addresses() {
    with_test_db(|| {
        let addrs = vec!["addr1".to_string(), "addr2".to_string()];
        let peer = p2p_app::save_peer("peer-002", &addrs).unwrap();
        assert_eq!(peer.addresses, "addr1,addr2");
    });
}

#[serial]
#[test]
fn test_save_peer_upserts_on_conflict() {
    with_test_db(|| {
        p2p_app::save_peer("peer-003", &["old-addr".to_string()]).unwrap();
        let peer = p2p_app::save_peer("peer-003", &["new-addr".to_string()]).unwrap();
        assert_eq!(peer.peer_id, "peer-003");
        assert_eq!(peer.addresses, "new-addr");
    });
}

#[serial]
#[test]
fn test_load_peers_empty() {
    with_test_db(|| {
        let peers = p2p_app::load_peers().unwrap();
        assert!(peers.is_empty());
    });
}

#[serial]
#[test]
fn test_load_peers_returns_all() {
    with_test_db(|| {
        p2p_app::save_peer("peer-a", &[]).unwrap();
        p2p_app::save_peer("peer-b", &[]).unwrap();
        let peers = p2p_app::load_peers().unwrap();
        assert_eq!(peers.len(), 2);
    });
}

#[serial]
#[test]
fn test_load_peers_ordered_by_last_seen_desc() {
    with_test_db(|| {
        p2p_app::save_peer("peer-first", &[]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        p2p_app::save_peer("peer-second", &[]).unwrap();
        let peers = p2p_app::load_peers().unwrap();
        assert_eq!(peers[0].peer_id, "peer-second");
        assert_eq!(peers[1].peer_id, "peer-first");
    });
}

#[serial]
#[test]
fn test_existing_local_peer_id_does_not_provision() {
    with_test_db(|| {
        // `init_database` provisions an identity, so drop it to model a read
        // against a database that has none.
        {
            use diesel::RunQueryDsl as _;
            let mut conn = p2p_app::sqlite_connect().unwrap();
            diesel::sql_query("DELETE FROM identities")
                .execute(&mut conn)
                .unwrap();
        }
        assert!(
            p2p_app::db::existing_local_peer_id().is_none(),
            "a read must not generate an identity"
        );
        assert!(
            p2p_app::db::existing_local_peer_id().is_none(),
            "repeated reads must still not generate one"
        );

        // Generating one explicitly is visible to the read helper afterwards.
        let local = p2p_app::get_local_peer_id().unwrap();
        assert_eq!(p2p_app::db::existing_local_peer_id(), Some(local));
    });
}

#[serial]
#[test]
fn test_load_peers_excludes_local_peer() {
    with_test_db(|| {
        let local = p2p_app::get_local_peer_id().unwrap().to_string();
        p2p_app::save_peer(&local, &[]).unwrap();
        p2p_app::save_peer("peer-remote", &[]).unwrap();

        let peers = p2p_app::load_peers().unwrap();
        assert!(
            peers.iter().all(|p| p.peer_id != local),
            "the local device must never be listed as a peer"
        );
        assert!(peers.iter().any(|p| p.peer_id == "peer-remote"));
    });
}

// ── load_known_peers ──────────────────────────────────────────────────────────

#[serial]
#[test]
fn test_load_known_peers_empty() {
    with_test_db(|| {
        let peers = p2p_app::load_known_peers().unwrap();
        assert!(peers.is_empty());
    });
}

#[serial]
#[test]
fn test_load_known_peers_from_peers_table() {
    with_test_db(|| {
        p2p_app::save_peer("peer-known", &[]).unwrap();
        let peers = p2p_app::load_known_peers().unwrap();
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0].peer_id, "peer-known");
    });
}

#[serial]
#[test]
fn test_load_known_peers_from_messages_table() {
    with_test_db(|| {
        p2p_app::save_message("msg", Some("peer-msg-only"), "topic", false, None).unwrap();
        let peers = p2p_app::load_known_peers().unwrap();
        assert!(peers.iter().any(|p| p.peer_id == "peer-msg-only"));
    });
}

#[serial]
#[test]
fn test_load_known_peers_merges_both_tables() {
    with_test_db(|| {
        p2p_app::save_peer("peer-in-table", &[]).unwrap();
        p2p_app::save_message("msg", Some("peer-in-messages"), "topic", false, None).unwrap();
        let peers = p2p_app::load_known_peers().unwrap();
        assert_eq!(peers.len(), 2);
        let ids: Vec<&str> = peers.iter().map(|p| p.peer_id.as_str()).collect();
        assert!(ids.contains(&"peer-in-table"));
        assert!(ids.contains(&"peer-in-messages"));
    });
}

#[serial]
#[test]
fn test_load_known_peers_deduplicates() {
    with_test_db(|| {
        p2p_app::save_peer("peer-dup", &[]).unwrap();
        p2p_app::save_message("msg", Some("peer-dup"), "topic", false, None).unwrap();
        let peers = p2p_app::load_known_peers().unwrap();
        let count = peers.iter().filter(|p| p.peer_id == "peer-dup").count();
        assert_eq!(count, 1);
    });
}

#[serial]
#[test]
fn test_load_known_peers_excludes_local_peer() {
    with_test_db(|| {
        let local = p2p_app::get_local_peer_id().unwrap().to_string();
        p2p_app::save_peer(&local, &[]).unwrap();

        let peers = p2p_app::load_known_peers().unwrap();
        assert!(
            peers.iter().all(|p| p.peer_id != local),
            "the local device must never be listed as a known peer"
        );
    });
}

// ── get_average_peer_count ────────────────────────────────────────────────────

#[serial]
#[test]
fn test_get_average_peer_count_zero_when_empty() {
    with_test_db(|| {
        let avg = p2p_app::get_average_peer_count().unwrap();
        assert!(avg.abs() < f64::EPSILON);
    });
}

// ── save_listen_ports / load_listen_ports ────────────────────────────────────

#[serial]
#[test]
fn test_load_listen_ports_defaults_none() {
    with_test_db(|| {
        p2p_app::get_libp2p_identity().unwrap();
        let (tcp, quic) = p2p_app::load_listen_ports().unwrap();
        assert!(tcp.is_none());
        assert!(quic.is_none());
    });
}

#[serial]
#[test]
fn test_save_and_load_listen_ports() {
    with_test_db(|| {
        p2p_app::get_libp2p_identity().unwrap();
        p2p_app::save_listen_ports(Some(4001), Some(4002)).unwrap();
        let (tcp, quic) = p2p_app::load_listen_ports().unwrap();
        assert_eq!(tcp, Some(4001));
        assert_eq!(quic, Some(4002));
    });
}

#[serial]
#[test]
fn test_save_listen_ports_overwrite() {
    with_test_db(|| {
        p2p_app::get_libp2p_identity().unwrap();
        p2p_app::save_listen_ports(Some(4001), Some(4002)).unwrap();
        p2p_app::save_listen_ports(Some(5001), None).unwrap();
        let (tcp, quic) = p2p_app::load_listen_ports().unwrap();
        assert_eq!(tcp, Some(5001));
        assert!(quic.is_none());
    });
}

// ── get_network_size ──────────────────────────────────────────────────────────

#[serial]
#[test]
fn test_get_network_size_small_when_empty() {
    with_test_db(|| {
        let size = p2p_app::get_network_size().unwrap();
        assert_eq!(size, p2p_app::network::NetworkSize::Small);
    });
}

// ── Additional peer management edge cases ───────────────────────────────────────

#[serial]
#[test]
fn test_save_peer_update_overwrites() {
    with_test_db(|| {
        let peer_id = "peer-update-test";

        p2p_app::save_peer(peer_id, &[]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        p2p_app::save_peer(peer_id, &[]).unwrap();

        let peers = p2p_app::load_peers().unwrap();
        let found = peers.iter().find(|p| p.peer_id == peer_id);
        assert!(found.is_some());
        let found = found.unwrap();
        let year = found.last_seen.format("%Y").to_string();
        assert_eq!(year.len(), 4, "last_seen should have a valid year");
    });
}

#[serial]
#[test]
fn test_load_known_peers_includes_saved() {
    with_test_db(|| {
        p2p_app::save_peer("known-peer", &[]).unwrap();

        let known = p2p_app::load_known_peers().unwrap();
        let has_peer = known.iter().any(|p| p.peer_id == "known-peer");
        assert!(has_peer);
    });
}

#[serial]
#[test]
fn test_get_average_peer_count_with_data() {
    with_test_db(|| {
        p2p_app::save_peer("p1", &[]).unwrap();
        p2p_app::save_peer("p2", &[]).unwrap();

        let avg = p2p_app::get_average_peer_count().unwrap();
        assert!(avg >= 0.0);
    });
}

#[serial]
#[test]
fn test_get_network_size_thresholds() {
    with_test_db(|| {
        for i in 0..5 {
            p2p_app::save_peer(&format!("p{i}"), &[]).unwrap();
        }
        let size_small = p2p_app::get_network_size().unwrap();
        assert_eq!(size_small, p2p_app::network::NetworkSize::Small);
    });
}
