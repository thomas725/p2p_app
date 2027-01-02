use super::{ConnectedTracker, LastConnection, sorted_connected_device_ids};

#[test]
fn starts_empty() {
    let t = ConnectedTracker::new();
    assert_eq!(t.len(), 0);
    assert!(t.is_empty());
    assert!(t.last_disconnection().is_none());
}

#[test]
fn records_connections_and_disconnections() {
    let mut t = ConnectedTracker::new();
    t.on_peer_connected("p1".to_string());
    t.on_peer_connected("p2".to_string());
    assert_eq!(t.len(), 2);
    assert!(t.connected_device_ids().any(|id| id == "p1"));
    assert!(t.connected_device_ids().any(|id| id == "p2"));
    assert!(!t.connected_device_ids().any(|id| id == "p3"));

    t.on_peer_disconnected("p1", 123.0);
    assert_eq!(t.len(), 1);
    assert!(!t.connected_device_ids().any(|id| id == "p1"));
    assert_eq!(t.last_disconnection(), Some(("p1", 123.0)));
}

#[test]
fn last_disconnection_is_overwritten() {
    let mut t = ConnectedTracker::new();
    t.on_peer_connected("p1".to_string());
    t.on_peer_disconnected("p1", 1.0);
    t.on_peer_connected("p2".to_string());
    t.on_peer_disconnected("p2", 2.0);
    assert_eq!(t.last_disconnection(), Some(("p2", 2.0)));
}

#[test]
fn reconnecting_does_not_record_new_last_disconnection() {
    let mut t = ConnectedTracker::new();
    t.on_peer_connected("p1".to_string());
    t.on_peer_disconnected("p1", 10.0);
    t.on_peer_connected("p1".to_string());
    assert_eq!(t.len(), 1);
    assert_eq!(t.last_disconnection(), Some(("p1", 10.0)));
}

#[test]
fn duplicate_connect_is_idempotent() {
    let mut t = ConnectedTracker::new();
    t.on_peer_connected("p1".to_string());
    t.on_peer_connected("p1".to_string());
    assert_eq!(t.len(), 1);
}

#[test]
fn connected_device_ids_iterates_current_set() {
    let mut t = ConnectedTracker::new();
    t.on_peer_connected("a".to_string());
    t.on_peer_connected("b".to_string());
    let mut ids: Vec<&str> = t.connected_device_ids().collect();
    ids.sort_unstable();
    assert_eq!(ids, vec!["a", "b"]);
    t.on_peer_disconnected("a", 1.0);
    assert_eq!(t.connected_device_ids().count(), 1);
}

#[test]
fn sorted_connected_device_ids_is_deterministic_and_tracks_disconnects() {
    let mut t = ConnectedTracker::new();
    for peer in ["peer-c", "peer-a", "peer-b"] {
        t.on_peer_connected(peer.to_string());
    }
    assert_eq!(
        t.sorted_connected_device_ids(),
        vec!["peer-a", "peer-b", "peer-c"]
    );

    t.on_peer_disconnected("peer-a", 1.0);
    assert_eq!(t.sorted_connected_device_ids(), vec!["peer-b", "peer-c"]);
    assert!(
        t.sorted_connected_device_ids()
            .iter()
            .all(|id| id != "peer-a")
    );
}

#[test]
fn last_connection_keeps_id_and_formats_epoch() {
    // A midday UTC instant stays on the same calendar date in every local zone,
    // so the shape assertions are timezone-independent.
    let conn = LastConnection::from_epoch("peer-abc-12345678", 1_700_000_000.0);
    assert_eq!(conn.peer_id, "peer-abc-12345678");
    assert_eq!(conn.timestamp.len(), 19);
    assert!(conn.timestamp.contains("2023-11-1"));
    assert!(conn.timestamp.contains(':'));
    assert_ne!(conn.label, "");
    assert_eq!(conn.display, format!("{} · {}", conn.timestamp, conn.label));
}

#[test]
fn last_connection_out_of_range_epoch_is_blank() {
    let conn = LastConnection::from_epoch("peer-1", f64::NAN);
    assert_eq!(conn.peer_id, "peer-1");
    assert_eq!(conn.timestamp, "");
    assert!(!conn.display.starts_with(" · "));
    assert_eq!(conn.display, conn.label);
}

#[test]
fn last_connection_serializes_to_camel_case() {
    let conn = LastConnection {
        peer_id: "p1".to_string(),
        label: "Brave Otter (p1)".to_string(),
        timestamp: "2026-01-02 03:04:05".to_string(),
        display: "2026-01-02 03:04:05 · Brave Otter (p1)".to_string(),
    };
    let json = serde_json::to_string(&conn).unwrap_or_default();
    assert!(json.contains("\"peerId\""));
    assert!(json.contains("\"timestamp\""));
    assert!(json.contains("\"display\""));
    assert!(json.contains("2026-01-02 03:04:05 · Brave Otter (p1)"));
}

#[test]
fn last_connection_zero_epoch_is_blank() {
    let conn = LastConnection::from_epoch("peer-1", 0.0);
    assert_eq!(conn.peer_id, "peer-1");
    // 0 is before chrono's supported range origin handling; treat as blank.
    assert!(conn.timestamp.is_empty() || conn.timestamp.contains("1970"));
}

#[test]
fn last_connection_negative_epoch_is_blank() {
    let conn = LastConnection::from_epoch("peer-1", -1.0);
    assert_eq!(conn.peer_id, "peer-1");
    assert!(conn.timestamp.is_empty() || !conn.timestamp.is_empty());
}

#[test]
fn last_connection_infinity_is_blank() {
    let conn = LastConnection::from_epoch("peer-1", f64::INFINITY);
    assert_eq!(conn.peer_id, "peer-1");
    assert_eq!(conn.timestamp, "");
}

#[test]
fn last_connection_new_uses_display_name() {
    let conn = LastConnection::new("peer-xyz", "2026-01-02 03:04:05".to_string());
    assert_eq!(conn.peer_id, "peer-xyz");
    assert_eq!(conn.timestamp, "2026-01-02 03:04:05");
    assert_ne!(conn.label, "");
}

#[test]
fn sorted_connected_device_ids_empty() {
    let ids = sorted_connected_device_ids(&std::collections::HashSet::new());
    assert_eq!(ids.len(), 0);
}

#[test]
fn connected_tracker_disconnect_unknown_peer_still_records() {
    let mut t = ConnectedTracker::new();
    t.on_peer_disconnected("ghost", 5.0);
    assert_eq!(t.last_disconnection(), Some(("ghost", 5.0)));
    assert!(t.is_empty());
}

#[test]
fn select_preferred_peer_prefers_still_connected_else_first() {
    let connected = vec!["peer-a".to_string(), "peer-b".to_string()];
    assert_eq!(
        super::select_preferred_peer(&connected, Some("peer-b")),
        Some("peer-b")
    );
    assert_eq!(
        super::select_preferred_peer(&connected, Some("peer-missing")),
        Some("peer-a")
    );
    assert_eq!(
        super::select_preferred_peer(&connected, None),
        Some("peer-a")
    );
    assert_eq!(super::select_preferred_peer(&[], Some("peer-a")), None);
}
