use super::*;
use crossterm::event::KeyCode;
use std::collections::VecDeque;

#[test]
fn parse_last_seen_ms_parses_flutter_format() {
    use crate::fmt::parse_last_seen_ms;
    let ms = parse_last_seen_ms("2024-01-01 00:00:01");
    let direct = parse_last_seen_ms("2024-01-01T00:00:01");
    assert_eq!(ms, direct);
    assert!(ms > 0);
    assert_eq!(parse_last_seen_ms("not-a-date"), 0);
}

#[test]
fn peer_sort_and_upsert_keep_selection() {
    let mut peers = VecDeque::from([
        PeerRecord {
            peer_id: "a".to_string(),
            first_seen: "t1".to_string(),
            last_seen: "2024-01-01T00:00:01".to_string(),
        },
        PeerRecord {
            peer_id: "b".to_string(),
            first_seen: "t1".to_string(),
            last_seen: "2024-01-01T00:00:02".to_string(),
        },
    ]);
    let idx = sort_peers_by_last_seen(&mut peers, 0);
    assert_eq!(idx, 1);
    let idx2 = upsert_peer_last_seen(&mut peers, idx, "a", "2024-01-01T00:00:03");
    assert_eq!(peers[0].peer_id, "a");
    assert_eq!(idx2, 0);
}

#[test]
fn peer_sort_none_selected_and_upsert_insert_branch() {
    let mut peers: VecDeque<PeerRecord> = VecDeque::new();
    let idx = sort_peers_by_last_seen(&mut peers, 5);
    assert_eq!(idx, 0);

    let idx2 = upsert_peer_last_seen(&mut peers, 0, "x", "2024-01-01T00:00:00");
    assert_eq!(idx2, 0);
    assert_eq!(peers.len(), 1);
}

#[test]
fn peer_item_and_lines_helpers() {
    assert_eq!(crate::count_lines("x", 0), 1);
    assert_eq!(crate::count_lines("abcdefghij", 5), 2);
}

#[test]
fn scroll_helpers() {
    let mut auto = true;
    let mut off = 2;
    disable_auto_scroll_to_max(&mut auto, &mut off, 9);
    assert!(!auto);
    assert_eq!(off, 9);

    scroll_up_lines(&mut off, 3);
    assert_eq!(off, 6);
    scroll_down_lines(&mut off, &mut auto, 3, 9);
    assert!(auto);
    assert_eq!(off, 9);

    assert_eq!(key_code_to_scroll_action(KeyCode::Up), Some("Up"));
    assert_eq!(key_code_to_scroll_action(KeyCode::Down), Some("Down"));
    assert_eq!(key_code_to_scroll_action(KeyCode::PageUp), Some("PageUp"));
    assert_eq!(
        key_code_to_scroll_action(KeyCode::PageDown),
        Some("PageDown")
    );
    assert_eq!(key_code_to_scroll_action(KeyCode::Home), Some("Home"));
    assert_eq!(key_code_to_scroll_action(KeyCode::End), Some("End"));
    assert_eq!(key_code_to_scroll_action(KeyCode::Char('x')), None);

    assert_eq!(handle_scroll_key_for_section("Up", 9, true, 9), (8, false));
    assert_eq!(
        handle_scroll_key_for_section("Down", 0, false, 9),
        (1, false)
    );
    assert_eq!(
        handle_scroll_key_for_section("PageUp", 9, false, 9),
        (1, false)
    );
    assert_eq!(
        handle_scroll_key_for_section("PageDown", 0, false, 9),
        (8, false)
    );
    assert_eq!(
        handle_scroll_key_for_section("Home", 4, true, 9),
        (0, false)
    );
    assert_eq!(handle_scroll_key_for_section("End", 4, false, 9), (9, true));
    assert_eq!(
        handle_scroll_key_for_section("Unknown", 3, false, 9),
        (3, false)
    );
}

#[test]
fn transcript_helpers() {
    let mut lines = VecDeque::from(["[old] hello".to_string(), "[other] keep".to_string()]);
    relabel_dm_transcript(&mut lines, "old", "new");
    assert_eq!(lines[0], "[new] hello");
}

#[test]
fn peer_table_headers_mark_active_column() {
    assert_eq!(peer_sort_indicator(true), " ▲");
    assert_eq!(peer_sort_indicator(false), " ▼");
    assert_eq!(
        peer_table_header_labels(3, false),
        vec!["Name", "DM", "Broadcast", "Last Seen ▼", "First Seen"]
    );
    assert_eq!(
        peer_table_header_labels(3, true),
        vec!["Name", "DM", "Broadcast", "Last Seen ▲", "First Seen"]
    );
    assert_eq!(
        peer_table_header_labels(0, false),
        vec!["Name ▼", "DM", "Broadcast", "Last Seen", "First Seen"]
    );
    // First Seen can be the active sort column too.
    assert_eq!(
        peer_table_header_labels(4, false),
        vec!["Name", "DM", "Broadcast", "Last Seen", "First Seen ▼"]
    );
}

#[test]
fn peer_table_column_widths_fit_longest_content() {
    use crate::tui_helpers::{PeerTableRow, peer_table_column_widths};

    // No peers: columns are only as wide as their headers.
    let empty: Vec<PeerTableRow> = Vec::new();
    assert_eq!(
        peer_table_column_widths(&empty, 3, false),
        vec![4, 2, 9, 11, 10]
    ); // "Last Seen ▼", "First Seen"
    // The sort indicator stays inside the column it marks.
    assert_eq!(
        peer_table_column_widths(&empty, 0, false),
        vec![6, 2, 9, 9, 10]
    ); // "Name ▼"
    assert_eq!(
        peer_table_column_widths(&empty, 4, false),
        vec![4, 2, 9, 9, 12]
    ); // "First Seen ▼"

    // Long cells grow their column; short cells do not.
    let rows = vec![
        PeerTableRow::new(
            "p1",
            "Bob",
            12,
            3,
            "2024-01-01 00:00:03",
            "2023-01-01 00:00:00",
        ),
        PeerTableRow::new(
            "p2",
            "Avery-TestName",
            9999,
            1000,
            "2024-01-01 00:00:02",
            "2023-01-01 00:00:00",
        ),
    ];
    assert_eq!(
        peer_table_column_widths(&rows, 3, false),
        vec![14, 4, 9, 19, 19]
    );
    // The table spans only its content: every column is far narrower than a
    // typical terminal width.
    assert!(
        peer_table_column_widths(&rows, 3, false)
            .iter()
            .all(|w| *w < 100)
    );
}

#[test]
fn peer_table_column_widths_count_wide_chars() {
    use crate::tui_helpers::{PeerTableRow, peer_table_column_widths};
    let rows = vec![PeerTableRow::new("j", "飛鳥龍", 0, 0, "t", "t")];
    let widths = peer_table_column_widths(&rows, 0, false);
    // 飛鳥龍 is 3 chars but 6 terminal columns wide (1 wide char + 2 wide chars).
    assert_eq!(widths[0], 6);
    assert_ne!(widths[0], 3);
}

#[test]
fn peer_table_visible_range_window_follows_selection() {
    // One full page from the start: rows 0..5.
    assert_eq!(peer_table_visible_range(0, Some(2), 10, 5), (0, 5));
    // Selection on the next page scrolls down exactly one page.
    assert_eq!(peer_table_visible_range(0, Some(9), 10, 5), (5, 10));
    // The offset anchors the window when the selection is already visible.
    assert_eq!(peer_table_visible_range(3, Some(6), 10, 5), (3, 8));
    // Fill downward from the offset, then scroll until the selection shows.
    assert_eq!(peer_table_visible_range(0, Some(6), 10, 5), (2, 7));
    // A page larger than the list shows everything from the start.
    assert_eq!(peer_table_visible_range(0, Some(9), 10, 20), (0, 10));
    // PageUp then PageDown (selection -10 then +10) restores a full-page jump.
    assert_eq!(peer_table_visible_range(0, Some(19), 30, 10), (10, 20));
}

#[test]
fn peer_table_visible_range_empty_and_clamped() {
    // Empty list: an empty window.
    assert_eq!(peer_table_visible_range(0, Some(0), 0, 5), (0, 0));
    // Selection beyond the list clamps to the last row.
    assert_eq!(peer_table_visible_range(0, Some(999), 10, 5), (5, 10));
    // An offset past the last row clamps to it.
    assert_eq!(peer_table_visible_range(999, Some(9), 10, 5), (9, 10));
    // A page height of zero still shows something, not a hang.
    assert_eq!(peer_table_visible_range(0, Some(9), 10, 0), (9, 10));
}

// ── Flattened Contacts table (device-row expand) ─────────────────────────

use crate::contacts::{ContactDevice, ContactRow};

fn contact_fixture(
    contact_id: &str,
    name: &str,
    devices: Vec<(&str, &str, &str, &str)>,
) -> ContactRow {
    ContactRow {
        contact_id: contact_id.to_string(),
        is_user: false,
        display_name: name.to_string(),
        device_count: devices.len(),
        device_rows: devices
            .into_iter()
            .map(
                |(peer_id, display_name, first_seen, last_seen)| ContactDevice {
                    peer_id: peer_id.to_string(),
                    display_name: display_name.to_string(),
                    first_seen: first_seen.to_string(),
                    last_seen: last_seen.to_string(),
                    received_nickname: None,
                    local_nickname: None,
                },
            )
            .collect(),
        first_seen: "2024-01-01 00:00:00".to_string(),
        last_seen: "2024-01-02 00:00:00".to_string(),
        dm_count: 3,
        broadcast_sent_to_peer: 2,
    }
}

#[test]
fn contact_table_plan_collapses_and_expands() {
    use crate::tui_helpers::{ContactTableRowRef, contact_table_plan};
    use std::collections::HashSet;

    let contacts = vec![
        contact_fixture("alice", "Alice", vec![("a1", "Phone", "s", "l")]),
        contact_fixture(
            "bob",
            "Bob",
            vec![("b1", "Laptop", "s", "l"), ("b2", "Phone", "s", "l")],
        ),
    ];
    let collapsed = contact_table_plan(&contacts, &HashSet::new());
    assert_eq!(
        collapsed,
        vec![
            ContactTableRowRef::Contact(0),
            ContactTableRowRef::Contact(1),
        ]
    );

    let expanded = contact_table_plan(&contacts, &HashSet::from(["bob".to_string()]));
    assert_eq!(
        expanded,
        vec![
            ContactTableRowRef::Contact(0),
            ContactTableRowRef::Contact(1),
            ContactTableRowRef::Device {
                contact_idx: 1,
                device_idx: 0,
            },
            ContactTableRowRef::Device {
                contact_idx: 1,
                device_idx: 1,
            },
        ]
    );
}

#[test]
fn contact_row_ref_resolves_peer_and_contact_ids() {
    use crate::tui_helpers::ContactTableRowRef;

    let contacts = vec![
        contact_fixture("alice", "Alice", vec![("a1", "Phone", "s", "l")]),
        contact_fixture(
            "bob",
            "Bob",
            vec![("b1", "Laptop", "s", "l"), ("b2", "Phone", "s", "l")],
        ),
    ];
    assert_eq!(
        ContactTableRowRef::Contact(0).device_id(&contacts),
        Some("a1")
    );
    assert_eq!(
        ContactTableRowRef::Contact(0).contact_id(&contacts),
        Some("alice")
    );
    let device = ContactTableRowRef::Device {
        contact_idx: 1,
        device_idx: 1,
    };
    assert_eq!(device.device_id(&contacts), Some("b2"));
    assert_eq!(device.contact_id(&contacts), Some("bob"));
    assert_eq!(ContactTableRowRef::Contact(9).device_id(&contacts), None);
}

#[test]
fn contact_to_peer_table_row_marks_multidevice_expansion() {
    use crate::tui_helpers::contact_to_peer_table_row;

    let single = contact_fixture("alice", "Alice", vec![("a1", "Phone", "s", "l")]);
    let row = contact_to_peer_table_row(&single, false);
    assert_eq!(row.display_name, "Alice");

    let multi = contact_fixture(
        "bob",
        "Bob",
        vec![("b1", "L", "s", "l"), ("b2", "P", "s", "l")],
    );
    let collapsed = contact_to_peer_table_row(&multi, false);
    assert!(
        collapsed.display_name.starts_with("\u{25b8}"),
        "got: {}",
        collapsed.display_name
    );
    assert!(
        collapsed.display_name.contains("\u{00d7}2"),
        "got: {}",
        collapsed.display_name
    );
    let expanded = contact_to_peer_table_row(&multi, true);
    assert!(
        expanded.display_name.starts_with("\u{25be}"),
        "got: {}",
        expanded.display_name
    );
}

#[test]
fn contact_table_row_maps_device_subrows() {
    use crate::tui_helpers::{DEVICE_ROW_STATS_MARKER, contact_table_row, peer_count_display};
    use std::collections::HashSet;

    let contacts = vec![contact_fixture(
        "bob",
        "Bob",
        vec![("b1", "Laptop", "s1", "l1"), ("b2", "Phone", "s2", "l2")],
    )];
    let expanded = HashSet::from(["bob".to_string()]);

    let contact_row = contact_table_row(
        &contacts,
        &expanded,
        crate::tui_helpers::ContactTableRowRef::Contact(0),
    );
    assert!(contact_row.display_name.starts_with("\u{25be}"));

    let device1 = contact_table_row(
        &contacts,
        &expanded,
        crate::tui_helpers::ContactTableRowRef::Device {
            contact_idx: 0,
            device_idx: 0,
        },
    );
    assert_eq!(device1.device_id, "b1");
    assert_eq!(device1.display_name, "  Laptop");
    assert_eq!(device1.last_seen, "l1");
    assert_eq!(device1.first_seen, "s1");
    // DM/broadcast stats aren't aggregated per device: render as a dash.
    assert_eq!(device1.dm_count, DEVICE_ROW_STATS_MARKER);
    assert_eq!(device1.broadcast_count, DEVICE_ROW_STATS_MARKER);
    assert_eq!(peer_count_display(device1.dm_count), "\u{2013}");

    let device2 = contact_table_row(
        &contacts,
        &expanded,
        crate::tui_helpers::ContactTableRowRef::Device {
            contact_idx: 0,
            device_idx: 1,
        },
    );
    assert_eq!(device2.device_id, "b2");
    assert_eq!(device2.display_name, "  Phone");
    assert_eq!(device2.last_seen, "l2");
}

#[test]
fn contact_table_rows_range_is_flattened_and_windowed() {
    use crate::tui_helpers::{contact_table_rows_range, peer_count_display};
    use std::collections::HashSet;

    let contacts = vec![
        contact_fixture("alice", "Alice", vec![("a1", "P", "s", "l")]),
        contact_fixture(
            "bob",
            "Bob",
            vec![("b1", "L", "s", "l"), ("b2", "P", "s", "l")],
        ),
    ];
    let expanded = HashSet::from(["bob".to_string()]);
    let rows = contact_table_rows_range(&contacts, &expanded, 0, 4);
    let names: Vec<&str> = rows.iter().map(|r| r.display_name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Alice", "\u{25be} Bob \u{00d7}2", "  L", "  P"],
        "got: {names:?}"
    );
    assert_eq!(
        rows[2].dm_count,
        crate::tui_helpers::DEVICE_ROW_STATS_MARKER
    );
    assert_eq!(peer_count_display(rows[2].broadcast_count), "\u{2013}");

    // A window can skip contact rows and land entirely on device sub-rows.
    let window = contact_table_rows_range(&contacts, &expanded, 2, 4);
    assert_eq!(window.len(), 2);
    assert!(window[0].display_name.starts_with("  "));
}

#[test]
fn contacts_requests_block_height_matches_render_click_layout() {
    use crate::tui_helpers::contacts_requests_block_height;

    // Empty requests are still shown (Flutter parity) as a compact block.
    assert_eq!(contacts_requests_block_height(40, 0, 1), 3);
    assert_eq!(contacts_requests_block_height(40, 2, 1), 3);
    assert_eq!(contacts_requests_block_height(40, 2, 4), 6);
    // Never starve the contacts table below.
    assert_eq!(contacts_requests_block_height(8, 2, 10), 2);
}

#[test]
fn contact_table_friends_plan_len_counts_friend_prefix() {
    use crate::tui_helpers::contact_table_friends_plan_len;
    use std::collections::HashSet;

    let mut contacts = vec![
        contact_fixture("friend", "Friend", vec![("f1", "Phone", "s", "l")]),
        contact_fixture(
            "disc",
            "Discovered",
            vec![("d1", "Laptop", "s", "l"), ("d2", "Phone", "s", "l")],
        ),
    ];
    contacts[0].is_user = true;
    contacts[1].is_user = false;

    assert_eq!(
        contact_table_friends_plan_len(&contacts, &HashSet::new()),
        1
    );
    let expanded = HashSet::from(["friend".to_string()]);
    assert_eq!(contact_table_friends_plan_len(&contacts, &expanded), 2);
}

#[test]
fn contacts_visual_plan_mapping_round_trips_and_skips_headers() {
    use crate::tui_helpers::{
        contacts_plan_to_visual, contacts_visual_row_count, contacts_visual_to_plan,
    };

    let friend_len = 2;
    let discovered_len = 1;
    assert_eq!(contacts_visual_row_count(friend_len, discovered_len), 5);

    // Headers
    assert_eq!(contacts_visual_to_plan(0, friend_len, discovered_len), None);
    assert_eq!(contacts_visual_to_plan(3, friend_len, discovered_len), None);

    // Friend rows
    assert_eq!(contacts_plan_to_visual(0, friend_len), 1);
    assert_eq!(contacts_plan_to_visual(1, friend_len), 2);
    assert_eq!(
        contacts_visual_to_plan(1, friend_len, discovered_len),
        Some(0)
    );
    assert_eq!(
        contacts_visual_to_plan(2, friend_len, discovered_len),
        Some(1)
    );

    // Discovered rows
    assert_eq!(contacts_plan_to_visual(2, friend_len), 4);
    assert_eq!(
        contacts_visual_to_plan(4, friend_len, discovered_len),
        Some(2)
    );
}

#[test]
fn contacts_visual_plan_mapping_includes_empty_section_placeholders() {
    use crate::tui_helpers::{
        contacts_plan_to_visual, contacts_visual_row_count, contacts_visual_to_plan,
    };

    // No friends, two discovered: Friends header + "No friends yet" + Discovered header + 2 rows.
    assert_eq!(contacts_visual_row_count(0, 2), 5);
    assert_eq!(contacts_visual_to_plan(0, 0, 2), None); // Friends header
    assert_eq!(contacts_visual_to_plan(1, 0, 2), None); // No friends yet
    assert_eq!(contacts_visual_to_plan(2, 0, 2), None); // Discovered header
    assert_eq!(contacts_visual_to_plan(3, 0, 2), Some(0));
    assert_eq!(contacts_visual_to_plan(4, 0, 2), Some(1));
    assert_eq!(contacts_plan_to_visual(0, 0), 3);
    assert_eq!(contacts_plan_to_visual(1, 0), 4);

    // Two friends, no discovered.
    assert_eq!(contacts_visual_row_count(2, 0), 5);
    assert_eq!(contacts_visual_to_plan(3, 2, 0), None); // Discovered header
    assert_eq!(contacts_visual_to_plan(4, 2, 0), None); // No discovered peers yet
    assert_eq!(contacts_plan_to_visual(0, 2), 1);
    assert_eq!(contacts_plan_to_visual(1, 2), 2);
}
