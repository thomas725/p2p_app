//! Integration coverage for shared mobile/web sorting helpers.

use p2p_app::mobile_api::{MobileDeviceInfo, sort_devices, sort_peer_ids};

#[test]
fn sort_peer_ids_uses_canonical_ascii_order() {
    let ids = vec![
        "peer-B".to_string(),
        "peer-a".to_string(),
        "peer-A2".to_string(),
    ];
    assert_eq!(
        sort_peer_ids(ids),
        vec![
            "peer-A2".to_string(),
            "peer-B".to_string(),
            "peer-a".to_string()
        ]
    );
}

#[test]
fn sort_devices_orders_by_peer_then_bound_at() {
    let mk = |peer: &str, bound: &str| MobileDeviceInfo {
        claim_id: "c".to_string(),
        user_id: "u".to_string(),
        peer_id: peer.to_string(),
        display_name: peer.to_string(),
        device_pubkey: vec![1, 2, 3],
        bound_at: bound.to_string(),
    };
    let sorted = sort_devices(vec![
        mk("b", "2026-01-02 00:00:00"),
        mk("a", "2026-01-02 00:00:00"),
        mk("a", "2026-01-01 00:00:00"),
    ]);
    let got: Vec<(String, String)> = sorted
        .into_iter()
        .map(|d| (d.peer_id, d.bound_at))
        .collect();
    assert_eq!(
        got,
        vec![
            ("a".to_string(), "2026-01-01 00:00:00".to_string()),
            ("a".to_string(), "2026-01-02 00:00:00".to_string()),
            ("b".to_string(), "2026-01-02 00:00:00".to_string())
        ]
    );
}
