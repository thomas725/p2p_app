//! Integration coverage for shared contact sorting (TUI/Flutter/web parity).

use p2p_app::mobile_api::{ContactSortInput, sort_contacts};

fn row(contact_id: &str, display_name: &str, last_seen: &str) -> ContactSortInput {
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
        row("b", "Bob", "2026-01-01 00:00:01"),
        row("a", "Alice", "2026-01-01 00:00:02"),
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
        row("old", "Old", "2026-01-01 00:00:01"),
        row("new", "New", "2026-01-01 00:00:02"),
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
        row("b", "Bob", "2026-01-01 00:00:01"),
        row("a", "Alice", "2026-01-01 00:00:02"),
    ];
    let sorted = sort_contacts(rows, 99, true);
    let ids: Vec<_> = sorted.into_iter().map(|r| r.contact_id).collect();
    assert_eq!(ids, vec!["a", "b"]);
}
