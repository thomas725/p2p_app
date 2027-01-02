use p2p_app::sort::{BoundDeviceRow, sort_bound_devices, sort_device_ids};

#[derive(Clone)]
struct DeviceRow {
    peer_id: &'static str,
    bound_at: &'static str,
}

impl BoundDeviceRow for DeviceRow {
    fn device_id(&self) -> &str {
        self.peer_id
    }

    fn bound_at(&self) -> &str {
        self.bound_at
    }
}

#[test]
fn sort_device_ids_is_ascii_lexicographic() {
    let ids = vec![
        "peer-b".to_string(),
        "peer-a".to_string(),
        "peer-c".to_string(),
    ];
    assert_eq!(sort_device_ids(ids), vec!["peer-a", "peer-b", "peer-c"]);
}

#[test]
fn sort_bound_devices_orders_by_peer_then_bound_at() {
    let rows = vec![
        DeviceRow {
            peer_id: "b",
            bound_at: "2026-01-01 00:00:02",
        },
        DeviceRow {
            peer_id: "a",
            bound_at: "2026-01-01 00:00:02",
        },
        DeviceRow {
            peer_id: "a",
            bound_at: "2026-01-01 00:00:01",
        },
    ];
    let sorted = sort_bound_devices(rows);
    let got: Vec<(&str, &str)> = sorted
        .iter()
        .map(|r| (r.device_id(), r.bound_at()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("a", "2026-01-01 00:00:01"),
            ("a", "2026-01-01 00:00:02"),
            ("b", "2026-01-01 00:00:02"),
        ]
    );
}

#[test]
fn select_connected_peer_prefers_still_connected_else_first_sorted() {
    let selected = p2p_app::mobile_api::select_connected_peer(
        vec!["peer-b".to_string(), "peer-a".to_string()],
        Some("peer-b".to_string()),
    );
    assert_eq!(selected.as_deref(), Some("peer-b"));

    let fallback = p2p_app::mobile_api::select_connected_peer(
        vec!["peer-b".to_string(), "peer-a".to_string()],
        Some("missing".to_string()),
    );
    assert_eq!(fallback.as_deref(), Some("peer-a"));

    let none = p2p_app::mobile_api::select_connected_peer(vec![], Some("peer-a".to_string()));
    assert_eq!(none, None);
}

#[test]
fn select_connected_peer_sorts_and_dedupes_unsorted_input() {
    let selected = p2p_app::mobile_api::select_connected_peer(
        vec![
            "peer-b".to_string(),
            "peer-a".to_string(),
            "peer-b".to_string(),
        ],
        Some("missing".to_string()),
    );
    assert_eq!(selected.as_deref(), Some("peer-a"));
    let canonical = p2p_app::mobile_api::canonical_peer_ids(vec![
        "peer-b".to_string(),
        "peer-a".to_string(),
        "peer-b".to_string(),
    ]);
    assert_eq!(canonical, vec!["peer-a".to_string(), "peer-b".to_string()]);
}

#[test]
fn sorted_connected_device_ids_dedupes_and_sorts() {
    use std::collections::HashSet;
    let connected: HashSet<String> = ["peer-b", "peer-a", "peer-b"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        p2p_app::connected::sorted_connected_device_ids(&connected),
        vec!["peer-a".to_string(), "peer-b".to_string()]
    );
}

#[test]
fn select_preferred_peer_prefers_still_connected_else_first() {
    let connected = vec!["peer-a".to_string(), "peer-b".to_string()];
    assert_eq!(
        p2p_app::connected::select_preferred_peer(&connected, Some("peer-b")),
        Some("peer-b")
    );
    assert_eq!(
        p2p_app::connected::select_preferred_peer(&connected, Some("peer-missing")),
        Some("peer-a")
    );
    assert_eq!(
        p2p_app::connected::select_preferred_peer(&connected, None),
        Some("peer-a")
    );
    assert_eq!(
        p2p_app::connected::select_preferred_peer(&[], Some("peer-a")),
        None
    );
}

#[test]
fn select_connected_peer_keeps_preferred_across_changes_then_falls_back() {
    let first = p2p_app::mobile_api::select_connected_peer(
        vec!["peer-b".to_string(), "peer-a".to_string()],
        Some("peer-b".to_string()),
    );
    let after_join = p2p_app::mobile_api::select_connected_peer(
        vec![
            "peer-c".to_string(),
            "peer-a".to_string(),
            "peer-b".to_string(),
        ],
        Some("peer-b".to_string()),
    );
    let after_disconnect = p2p_app::mobile_api::select_connected_peer(
        vec!["peer-c".to_string(), "peer-a".to_string()],
        Some("peer-b".to_string()),
    );
    assert_eq!(first.as_deref(), Some("peer-b"));
    assert_eq!(after_join.as_deref(), Some("peer-b"));
    assert_eq!(after_disconnect.as_deref(), Some("peer-a"));
}

#[test]
fn canonical_peer_ids_dedupes_and_sorts() {
    let ids = p2p_app::mobile_api::canonical_peer_ids(vec![
        "peer-b".to_string(),
        "peer-a".to_string(),
        "peer-b".to_string(),
    ]);
    assert_eq!(ids, vec!["peer-a".to_string(), "peer-b".to_string()]);
}
