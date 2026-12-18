//! Integration coverage for live peer-quality diagnostics.

use p2p_app::net_diag::{
    clear_peer_quality, peer_quality, record_ping_failure, record_ping_rtt, reset,
};

#[test]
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
