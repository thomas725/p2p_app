use p2p_app::mobile_api::{ContactFilterInput, filter_contacts};

fn row(contact_id: &str, display_name: &str, peer_id: &str, peer_name: &str) -> ContactFilterInput {
    ContactFilterInput {
        contact_id: contact_id.to_string(),
        contact_display_name: display_name.to_string(),
        device_peer_ids: vec![peer_id.to_string()],
        device_display_names: vec![peer_name.to_string()],
    }
}

#[test]
fn filter_contacts_matches_id_name_and_device_fields_case_insensitively() {
    let rows = vec![
        row("alice-id", "Alice", "peer-1", "Laptop"),
        row("bob-id", "Bob", "peer-2", "Desk"),
    ];

    let by_name = filter_contacts(rows.clone(), "ali".to_string());
    assert_eq!(by_name.len(), 1);
    assert_eq!(by_name[0].contact_id, "alice-id");

    let by_device_peer = filter_contacts(rows.clone(), "PEER-2".to_string());
    assert_eq!(by_device_peer.len(), 1);
    assert_eq!(by_device_peer[0].contact_id, "bob-id");

    let by_device_name = filter_contacts(rows, "desk".to_string());
    assert_eq!(by_device_name.len(), 1);
    assert_eq!(by_device_name[0].contact_id, "bob-id");
}

#[test]
fn filter_contacts_empty_query_returns_all_rows() {
    let rows = vec![row("a", "A", "p1", "D1"), row("b", "B", "p2", "D2")];
    let filtered = filter_contacts(rows.clone(), "   ".to_string());
    assert_eq!(filtered.len(), rows.len());
}
