//! Integration coverage for shared mobile/web sorting helpers.

use p2p_app::mobile_api::sort_peer_ids;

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
