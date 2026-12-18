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
