//! Integration coverage for shared contact sorting/filtering (TUI/Flutter/web parity).

use p2p_app::mobile_api::{ContactFilterInput, ContactSortInput, filter_contacts, sort_contacts};

fn sort_row(contact_id: &str, display_name: &str, last_seen: &str) -> ContactSortInput {
    ContactSortInput {
        contact_id: contact_id.to_string(),
        display_name: display_name.to_string(),
        last_seen: last_seen.to_string(),
        first_seen: "2026-01-01 00:00:00".to_string(),
        dm_count: 0,
        broadcast_sent_to_peer: 0,
    }
}

#[test]
fn sort_contacts_reverses_whole_order_for_descending() {
    let rows = vec![
        sort_row("b", "Bob", "2026-01-01 00:00:01"),
        sort_row("a", "Alice", "2026-01-01 00:00:02"),
    ];
    let asc = sort_contacts(rows.clone(), 0, true);
    let desc = sort_contacts(rows, 0, false);
    let asc_ids: Vec<_> = asc.into_iter().map(|r| r.contact_id).collect();
    let desc_ids: Vec<_> = desc.into_iter().map(|r| r.contact_id).collect();
    assert_eq!(asc_ids, vec!["a", "b"]);
    assert_eq!(desc_ids, vec!["b", "a"]);
}

#[test]
fn sort_contacts_by_last_seen_uses_parsed_timestamp() {
    let rows = vec![
        sort_row("old", "Old", "2026-01-01 00:00:01"),
        sort_row("new", "New", "2026-01-01 00:00:02"),
    ];
    let asc = sort_contacts(rows.clone(), 3, true);
    let desc = sort_contacts(rows, 3, false);
    let asc_ids: Vec<_> = asc.into_iter().map(|r| r.contact_id).collect();
    let desc_ids: Vec<_> = desc.into_iter().map(|r| r.contact_id).collect();
    assert_eq!(asc_ids, vec!["old", "new"]);
    assert_eq!(desc_ids, vec!["new", "old"]);
}

#[test]
fn sort_contacts_unknown_column_falls_back_safely() {
    let rows = vec![
        sort_row("b", "Bob", "2026-01-01 00:00:01"),
        sort_row("a", "Alice", "2026-01-01 00:00:02"),
    ];
    let sorted = sort_contacts(rows, 99, true);
    let ids: Vec<_> = sorted.into_iter().map(|r| r.contact_id).collect();
    assert_eq!(ids, vec!["a", "b"]);
}

fn filter_row(
    contact_id: &str,
    display_name: &str,
    peer_id: &str,
    peer_name: &str,
) -> ContactFilterInput {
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
        filter_row("alice-id", "Alice", "peer-1", "Laptop"),
        filter_row("bob-id", "Bob", "peer-2", "Desk"),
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
    let rows = vec![
        filter_row("a", "A", "p1", "D1"),
        filter_row("b", "B", "p2", "D2"),
    ];
    let filtered = filter_contacts(rows.clone(), "   ".to_string());
    assert_eq!(filtered.len(), rows.len());
}
