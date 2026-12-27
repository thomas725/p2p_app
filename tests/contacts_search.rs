//! Integration coverage for the canonical contact-search match rule.

use p2p_app::contacts::{ContactDevice, ContactRow, contact_matches_fields, sort_canonical_rows};
use p2p_app::mobile_api::{ContactFilterInput, filter_contacts};

fn row(contact_id: &str, display_name: &str, peer_id: &str) -> ContactRow {
    ContactRow {
        contact_id: contact_id.to_string(),
        is_user: true,
        display_name: display_name.to_string(),
        device_count: 1,
        device_rows: vec![ContactDevice {
            peer_id: peer_id.to_string(),
            display_name: display_name.to_string(),
            first_seen: "2024-01-01 00:00:00".to_string(),
            last_seen: "2024-01-01 00:00:00".to_string(),
            received_nickname: None,
            local_nickname: None,
        }],
        first_seen: "2024-01-01 00:00:00".to_string(),
        last_seen: "2024-01-01 00:00:00".to_string(),
        dm_count: 0,
        broadcast_sent_to_peer: 0,
    }
}

#[test]
fn contact_search_matches_name_id_and_device_fields_case_insensitively() {
    let r = row("user-a", "Alice", "peer-abc-123");
    assert!(contact_matches_fields(
        "ALICE",
        &r.contact_id,
        &r.display_name,
        r.device_rows.iter().map(|d| d.peer_id.as_str()),
        r.device_rows.iter().map(|d| d.display_name.as_str())
    ));
    assert!(contact_matches_fields(
        "user-a",
        &r.contact_id,
        &r.display_name,
        r.device_rows.iter().map(|d| d.peer_id.as_str()),
        r.device_rows.iter().map(|d| d.display_name.as_str())
    ));
    assert!(contact_matches_fields(
        "abc-123",
        &r.contact_id,
        &r.display_name,
        r.device_rows.iter().map(|d| d.peer_id.as_str()),
        r.device_rows.iter().map(|d| d.display_name.as_str())
    ));
    assert!(!contact_matches_fields(
        "zzz",
        &r.contact_id,
        &r.display_name,
        r.device_rows.iter().map(|d| d.peer_id.as_str()),
        r.device_rows.iter().map(|d| d.display_name.as_str())
    ));
    assert!(contact_matches_fields(
        "   ",
        &r.contact_id,
        &r.display_name,
        r.device_rows.iter().map(|d| d.peer_id.as_str()),
        r.device_rows.iter().map(|d| d.display_name.as_str())
    ));
}

#[test]
fn contact_search_filter_then_sort_preserves_visible_rows() {
    let mut rows = vec![row("b", "Bob", "peer-b"), row("a", "Alice", "peer-a")];
    rows.retain(|r| {
        contact_matches_fields(
            "alice",
            &r.contact_id,
            &r.display_name,
            r.device_rows.iter().map(|d| d.peer_id.as_str()),
            r.device_rows.iter().map(|d| d.display_name.as_str()),
        )
    });
    let rows = sort_canonical_rows(&rows, 0, true);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].contact_id, "a");
}

#[test]
fn mobile_api_filter_contacts_uses_canonical_rule() {
    let rows = vec![
        ContactFilterInput {
            contact_id: "user-a".to_string(),
            contact_display_name: "Alice".to_string(),
            device_peer_ids: vec!["peer-abc-123".to_string()],
            device_display_names: vec!["Alice Phone".to_string()],
        },
        ContactFilterInput {
            contact_id: "user-b".to_string(),
            contact_display_name: "Bob".to_string(),
            device_peer_ids: vec!["peer-xyz-999".to_string()],
            device_display_names: vec!["Bob Laptop".to_string()],
        },
    ];

    // Matches by device peer id (case-insensitive).
    let filtered = filter_contacts(rows.clone(), "ABC-123".to_string());
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].contact_id, "user-a");

    // Matches by device display name.
    let by_device_name = filter_contacts(rows.clone(), "laptop".to_string());
    assert_eq!(by_device_name.len(), 1);
    assert_eq!(by_device_name[0].contact_id, "user-b");

    // Matches by contact id.
    let by_contact_id = filter_contacts(rows.clone(), "USER-B".to_string());
    assert_eq!(by_contact_id.len(), 1);
    assert_eq!(by_contact_id[0].contact_id, "user-b");

    // Blank query returns all rows.
    let all = filter_contacts(rows, "  ".to_string());
    assert_eq!(all.len(), 2);
}

#[test]
fn sort_canonical_rows_returns_sorted_copy() {
    let rows = vec![row("b", "Bob", "peer-b"), row("a", "Alice", "peer-a")];
    let sorted = sort_canonical_rows(&rows, 0, true);
    let ids: Vec<&str> = sorted.iter().map(|r| r.contact_id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);
    // Original order is unchanged (function returns a sorted copy).
    let original_ids: Vec<&str> = rows.iter().map(|r| r.contact_id.as_str()).collect();
    assert_eq!(original_ids, vec!["b", "a"]);
}

#[test]
fn contacts_search_simulation_filter_sort_clear_is_idempotent() {
    // Simulates the Contacts-tab flow: type a query, sort, clear query.
    let all = vec![
        row("c", "Carol", "peer-c"),
        row("a", "Alice", "peer-a"),
        row("b", "Bob", "peer-b"),
    ];

    let mut visible = all.clone();
    visible.retain(|r| {
        contact_matches_fields(
            "a",
            &r.contact_id,
            &r.display_name,
            r.device_rows.iter().map(|d| d.peer_id.as_str()),
            r.device_rows.iter().map(|d| d.display_name.as_str()),
        )
    });
    let visible = sort_canonical_rows(&visible, 0, true);
    let ids: Vec<&str> = visible.iter().map(|r| r.contact_id.as_str()).collect();
    assert_eq!(ids, vec!["a", "c"]);

    // Clearing the query restores the full roster (sorted canonically).
    let mut restored = all.clone();
    restored.retain(|r| {
        contact_matches_fields(
            "   ",
            &r.contact_id,
            &r.display_name,
            r.device_rows.iter().map(|d| d.peer_id.as_str()),
            r.device_rows.iter().map(|d| d.display_name.as_str()),
        )
    });
    let restored = sort_canonical_rows(&restored, 0, true);
    let restored_ids: Vec<&str> = restored.iter().map(|r| r.contact_id.as_str()).collect();
    assert_eq!(restored_ids, vec!["a", "b", "c"]);
}
