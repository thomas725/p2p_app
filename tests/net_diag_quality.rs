//! Integration coverage for live peer-quality diagnostics.

use p2p_app::net_diag::{
    clear_peer_quality, peer_quality, record_ping_failure, record_ping_rtt, reset,
};

#[test]
#[serial_test::serial]
fn peer_quality_tracks_rtt_and_loss() {
    reset();
    record_ping_rtt("peer-a", 12.0);
    record_ping_failure("peer-a");
    let q = peer_quality("peer-a");
    assert_eq!(q.peer_id, "peer-a");
    assert_eq!(q.ping_successes, 1);
    assert_eq!(q.ping_failures, 1);
    assert!(q.rtt_ms.is_some());
    assert!(q.rtt_label.contains("ms"));
    assert!(q.loss_label.contains("50%"));

    clear_peer_quality("peer-a");
    let cleared = peer_quality("peer-a");
    assert_eq!(cleared.ping_successes, 0);
    assert_eq!(cleared.ping_failures, 0);
    reset();
}

#[test]
#[serial_test::serial]
fn dht_recorders_update_snapshot_and_announce_payload() {
    use p2p_app::net_diag::{
        announce_record_json, record_dht_bootstrap, record_dht_mode, record_dht_routing_peers,
        snapshot,
    };
    reset();
    record_dht_mode("Server");
    record_dht_routing_peers(3);
    record_dht_bootstrap(true);
    record_dht_bootstrap(false);
    let snap = snapshot();
    assert_eq!(snap.dht_mode, "Server");
    assert_eq!(snap.dht_routing_peers, 3);
    assert!(snap.dht_connected);
    assert_eq!(snap.dht_bootstrap_successes, 1);
    assert_eq!(snap.dht_bootstrap_failures, 1);

    let json = announce_record_json("peer-1", &["/ip4/1.2.3.4/tcp/4001".to_string()], true)
        .expect("record json");
    let text = String::from_utf8(json).expect("utf8");
    assert!(text.contains("\"peerId\":\"peer-1\""));
    reset();
}

#[test]
#[serial_test::serial]
fn upnp_expiry_keeps_shared_external_addr() {
    use p2p_app::net_diag::{
        expire_external_addr, record_upnp_mapped, record_upnp_mapping_expired, reset, snapshot,
    };
    reset();
    let external = "/ip4/203.0.113.7/tcp/4001";
    record_upnp_mapped("/ip4/192.168.1.99/tcp/4001", external);
    record_upnp_mapped("/ip4/10.201.0.1/tcp/4001", external);

    let still_used = record_upnp_mapping_expired("/ip4/10.201.0.1/tcp/4001", external);
    assert!(
        still_used,
        "real mapping still forwards to the external addr"
    );
    let snap = snapshot();
    assert_eq!(snap.upnp_mappings.len(), 1);
    assert!(snap.external_addrs.iter().any(|a| a == external));

    expire_external_addr(external);
    assert!(
        snapshot().external_addrs.iter().any(|a| a == external),
        "generic expiry keeps an addr a live UPnP mapping still uses"
    );

    let still_used = record_upnp_mapping_expired("/ip4/192.168.1.99/tcp/4001", external);
    assert!(!still_used);
    let snap = snapshot();
    assert_eq!(snap.upnp_mappings, Vec::<String>::new());
    assert_eq!(snap.external_addrs, Vec::<String>::new());
    reset();
}

#[test]
#[serial_test::serial]
fn reachability_recorders_update_snapshot() {
    use p2p_app::net_diag::{
        record_external_addr, record_hole_punch, record_listen_addr, record_nat_probe,
        record_nat_status, record_upnp_mapped, snapshot,
    };
    reset();
    record_listen_addr("/ip4/127.0.0.1/tcp/4001");
    record_listen_addr("/ip4/127.0.0.1/tcp/4001");
    record_external_addr("/ip4/203.0.113.7/tcp/4001");
    record_nat_status("Public", Some("/ip4/203.0.113.7/tcp/4001"));
    record_nat_probe(true);
    record_nat_probe(false);
    record_hole_punch(true);
    record_upnp_mapped("/ip4/192.168.1.2:4001", "/ip4/203.0.113.7:4001");

    let snap = snapshot();
    assert_eq!(snap.listen_addrs.len(), 1, "duplicate listen addr deduped");
    assert!(
        snap.external_addrs
            .iter()
            .any(|a| a == "/ip4/203.0.113.7/tcp/4001")
    );
    assert_eq!(snap.nat_status, "Public");
    assert_eq!(snap.nat_probe_successes, 1);
    assert_eq!(snap.nat_probe_failures, 1);
    assert_eq!(snap.hole_punch_attempts, 1);
    assert_eq!(snap.hole_punch_successes, 1);
    assert_eq!(snap.upnp_mappings.len(), 1);
    assert!(snap.upnp_status.contains("Mapping"));
    reset();
}

#[test]
#[serial_test::serial]
fn interfaces_are_sorted_by_name() {
    use p2p_app::net_diag::interfaces;
    reset();
    let ifs = interfaces();
    let names: Vec<&str> = ifs.iter().map(|i| i.name.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    reset();
}

#[test]
#[serial_test::serial]
fn relay_recorders_and_loopback_helper() {
    use p2p_app::net_diag::{
        expire_relay_reservation, is_loopback_addr, record_relay_reservation, record_relay_status,
        snapshot,
    };
    reset();
    record_relay_reservation("12D3KooWRelay");
    record_relay_reservation("12D3KooWRelay");
    let snap = snapshot();
    assert_eq!(
        snap.relay_reservations.len(),
        1,
        "duplicate reservation deduped"
    );
    assert_eq!(snap.relay_status, "Reserved via 12D3KooWRelay");

    record_relay_status("Renewal failed");
    assert_eq!(snapshot().relay_status, "Renewal failed");

    expire_relay_reservation("12D3KooWRelay");
    let snap = snapshot();
    assert_eq!(snap.relay_reservations, Vec::<String>::new());
    assert_eq!(snap.relay_status, "No relay reservation");

    assert!(is_loopback_addr("/ip4/127.0.0.1/tcp/4001"));
    assert!(is_loopback_addr("/ip6/::1/tcp/4001"));
    assert!(!is_loopback_addr("/ip4/203.0.113.7/tcp/4001"));
    reset();
}

#[test]
#[serial_test::serial]
fn snapshot_defaults_after_reset() {
    use p2p_app::net_diag::{reset, snapshot};
    reset();
    let snap = snapshot();
    assert_eq!(snap.listen_addrs, Vec::<String>::new());
    assert_eq!(snap.external_addrs, Vec::<String>::new());
    assert_eq!(snap.nat_status, "Unknown");
    assert_eq!(snap.reachability, "Unknown");
    assert_eq!(snap.relay_status, "No relay reservation");
    assert_eq!(snap.dht_mode, "Unknown");
    assert!(!snap.dht_connected);
    assert!(!snap.dht_announced);
    reset();
}

#[test]
#[serial_test::serial]
fn network_details_summaries_and_announce_addresses() {
    use p2p_app::net_diag::NetworkDetails;
    let mut details = NetworkDetails {
        dht_connected: true,
        dht_mode: "Server".to_string(),
        dht_routing_peers: 7,
        dht_routing_cache_hints: 3,
        dht_bootstrap_successes: 2,
        dht_bootstrap_failures: 1,
        external_addrs: vec![
            "/ip4/203.0.113.7/tcp/4001".to_string(),
            "/ip4/127.0.0.1/tcp/4001".to_string(),
        ],
        listen_addrs: vec!["/ip4/192.168.1.2/tcp/4001".to_string()],
        ..NetworkDetails::default()
    };
    assert_eq!(
        details.dht_status_summary(),
        "connected (Server, 7 routing peers, 3 cached hints; bootstrap 2 ok / 1 failed)"
    );
    details.refresh_summaries();
    assert_eq!(
        details.dht_status,
        "connected (Server, 7 routing peers, 3 cached hints; bootstrap 2 ok / 1 failed)"
    );

    let reachable = details.reachable_addresses();
    assert!(
        !reachable.iter().any(|a| a.contains("127.0.0.1")),
        "loopback excluded"
    );
    assert!(reachable.iter().any(|a| a == "/ip4/203.0.113.7/tcp/4001"));

    // Behind NAT with a relay reservation, only circuit addresses announce.
    details.nat_status = "Private".to_string();
    details.relay_reservations = vec!["relay-1".to_string()];
    details.external_addrs = vec!["/ip4/198.51.100.9/tcp/4001/p2p/relay-1/p2p-circuit".to_string()];
    let announced = details.announce_addresses("self-peer");
    assert_eq!(
        announced,
        vec!["/ip4/198.51.100.9/tcp/4001/p2p/relay-1/p2p-circuit/p2p/self-peer".to_string()]
    );
}
