//! Contacts-table rendering (stateful `Table` + sort hint).
//!
//! The Contacts tab rows are canonical `ContactRow`s (from
//! `contacts::build_contact_rows`); they render through the same 5-column
//! `PeerTableRow` layout as the old peer list. Expanded multi-device contacts
//! contribute one device sub-row each, so the cursor and the scrolling
//! viewport index into the flattened `contact_table_plan`.

use crate::tui_helpers::{
    ContactTableRowRef, contact_table_plan, contact_table_row, contacts_requests_block_height,
    peer_count_display, peer_table_column_widths, peer_table_header_labels,
    peer_table_visible_range,
};
use crate::tui_render_state::TuiRenderState;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState},
};

fn render_friend_requests_block(
    f: &mut ratatui::Frame,
    area: Rect,
    pending_count: usize,
) -> Rect {
    let req_h = contacts_requests_block_height(area.height, pending_count, 1);
    if req_h == 0 {
        return area;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(req_h), Constraint::Min(5)])
        .split(area);
    let req = Paragraph::new(format!(
        "{pending_count} pending - press a to accept, d to decline"
    ))
    .block(
        Block::default()
            .title("Friend requests")
            .borders(Borders::ALL),
    );
    if let Some(req_area) = chunks.first() {
        f.render_widget(req, *req_area);
    }
    chunks.get(1).copied().unwrap_or(area)
}

/// Render the Contacts tab with selection support
pub fn render_peers_content(f: &mut ratatui::Frame, area: Rect, state: &TuiRenderState) {
    let contacts_area = render_friend_requests_block(f, area, state.pending_friend_request_count);

    // The table body is content_height - 1 (hint) - 2 (borders) - 1 (header)
    // rows tall; a stateful `TableState` scrolls the viewport to keep the
    // selected row visible, so PageUp/PageDown step the selection by a page.
    let page_height = usize::from(contacts_area.height.saturating_sub(4)).max(1);
    let plan = contact_table_plan(&state.contacts, &state.expanded_contact_ids);
    let total = plan.len();
    let selected = (total > 0).then(|| state.peer_selection.min(total.saturating_sub(1)));
    let (start, end) =
        peer_table_visible_range(state.peer_table_offset, selected, total, page_height);

    // Materialize only the visible window: display-name lookups are the
    // expensive per-frame cost, so paged rendering stays O(page) no matter how
    // many contacts are known.
    let rows: Vec<_> = plan
        .iter()
        .skip(start)
        .take(end.saturating_sub(start))
        .map(|&row| {
            let mut built = contact_table_row(&state.contacts, &state.expanded_contact_ids, row);
            if row_is_blocked(state, row) {
                built.display_name = format!("\u{2298} {}", built.display_name);
            }
            built
        })
        .collect();

    let header_cells: Vec<Cell> =
        peer_table_header_labels(state.peer_sort_column, state.peer_sort_ascending)
            .into_iter()
            .map(Cell::from)
            .collect();
    let header = Row::new(header_cells).style(Style::default().add_modifier(Modifier::BOLD));

    let body: Vec<Row> = rows
        .iter()
        .map(|r| {
            let cells = [
                Cell::from(r.display_name.clone()),
                Cell::from(peer_count_display(r.dm_count)),
                Cell::from(peer_count_display(r.broadcast_count)),
                Cell::from(r.last_seen.clone()),
                Cell::from(r.first_seen.clone()),
            ];
            Row::new(cells)
        })
        .collect();

    let widths: Vec<Constraint> =
        peer_table_column_widths(&rows, state.peer_sort_column, state.peer_sort_ascending)
            .into_iter()
            .map(|w| Constraint::Length(u16::try_from(w).unwrap_or(u16::MAX)))
            .collect();
    // Mirror Flutter's Contacts classification: friends (bound users) first,
    // discovered peers after. Counts make the split visible without breaking the
    // flat table selection/click mapping.
    let friends = state.contacts.iter().filter(|c| c.is_user).count();
    let discovered = state.contacts.len().saturating_sub(friends);
    let title = state.contact_search_total.map_or_else(
        || {
            format!(
                "Contacts ({}) - Friends {friends} / Discovered {discovered}",
                state.contacts.len()
            )
        },
        |all| {
            format!(
                "Contacts ({}/{all}) - Friends {friends} / Discovered {discovered}",
                state.contacts.len()
            )
        },
    );
    let table = Table::new(body, widths)
        .header(header)
        .block(Block::default().title(title).borders(Borders::ALL))
        .row_highlight_style(Style::default().bg(state.palette.selection_bg()));

    // Reserve the last row of the block's inner area for a sort hint.
    let inner = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(contacts_area);
    let table_area = *inner.first().unwrap_or(&contacts_area);
    let hint_area = *inner.get(1).unwrap_or(&contacts_area);

    let mut table_state = TableState::new();
    table_state.select(selected.map(|sel| sel.saturating_sub(start)));
    *table_state.offset_mut() = 0;
    f.render_stateful_widget(table, table_area, &mut table_state);

    // Match Flutter's empty-state hint: a no-match search says so explicitly;
    // an empty roster with no query says "No contacts yet.".
    let hint_text = if total == 0 {
        match state.contact_search_total {
            Some(_) => "No contacts match.",
            None => "No contacts yet.",
        }
    } else {
        "e: expand/collapse ×N · 1-5 (n/m/b/l/f): sort · o: order · click header · PgUp/PgDn: page"
    };
    let hint = Paragraph::new(hint_text).style(Style::default().add_modifier(Modifier::DIM));
    f.render_widget(hint, hint_area);
}

/// Whether a flattened Contacts row is muted (US-054).
///
/// A contact row is marked only when *every* device under it is blocked — a
/// partially muted contact shows the marker on its device sub-rows instead, so
/// the row never claims more than is true.
fn row_is_blocked(state: &TuiRenderState, row: ContactTableRowRef) -> bool {
    match row {
        ContactTableRowRef::Contact(idx) => state.contacts.get(idx).is_some_and(|contact| {
            !contact.device_rows.is_empty()
                && contact
                    .device_rows
                    .iter()
                    .all(|device| state.blocked_peers.contains(&device.peer_id))
        }),
        ContactTableRowRef::Device {
            contact_idx,
            device_idx,
        } => state
            .contacts
            .get(contact_idx)
            .and_then(|contact| contact.device_rows.get(device_idx))
            .is_some_and(|device| state.blocked_peers.contains(&device.peer_id)),
    }
}
