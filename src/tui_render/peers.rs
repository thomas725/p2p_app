//! Contacts-table rendering (stateful `Table` + sort hint).
//!
//! The Contacts tab rows are canonical `ContactRow`s (from
//! `contacts::build_contact_rows`); they render through the same 5-column
//! `PeerTableRow` layout as the old peer list. Expanded multi-device contacts
//! contribute one device sub-row each, so the cursor and the scrolling
//! viewport index into the flattened `contact_table_plan`.

use crate::tui_helpers::{
    CONTACTS_EMPTY_LABEL, CONTACTS_NO_DISCOVERED_LABEL, CONTACTS_NO_FRIENDS_LABEL,
    CONTACTS_NO_MATCH_LABEL, ContactTableRowRef, contact_table_friends_plan_len,
    contact_table_plan, contact_table_row, contacts_discovered_section_label,
    contacts_friends_section_label, contacts_plan_to_visual, contacts_requests_block_height,
    contacts_visual_row_count, peer_count_display, peer_table_column_widths,
    peer_table_header_labels, peer_table_visible_range,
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
    pending_from: Option<&str>,
) -> Rect {
    let req_h = contacts_requests_block_height(area.height, pending_count, 1);
    if req_h == 0 {
        return area;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(req_h), Constraint::Min(5)])
        .split(area);
    let text = if pending_count == 0 {
        "No pending friend requests.".to_string()
    } else {
        let from = pending_from.unwrap_or("unknown");
        format!("{pending_count} pending (from {from}) - press a to accept, d to decline")
    };
    let req = Paragraph::new(text).block(
        Block::default()
            .title(crate::fmt::friend_requests_section_label(pending_count))
            .borders(Borders::ALL),
    );
    if let Some(req_area) = chunks.first() {
        f.render_widget(req, *req_area);
    }
    chunks.get(1).copied().unwrap_or(area)
}

fn contacts_section_header_row(label: &str) -> Row<'static> {
    Row::new([
        Cell::from(label.to_string()),
        Cell::from(String::new()),
        Cell::from(String::new()),
        Cell::from(String::new()),
        Cell::from(String::new()),
    ])
    .style(Style::default().add_modifier(Modifier::BOLD | Modifier::DIM))
}

fn contacts_width_rows(
    state: &TuiRenderState,
    plan: &[ContactTableRowRef],
    friend_plan_len: usize,
    discovered_plan_len: usize,
    start: usize,
    end: usize,
) -> Vec<crate::tui_helpers::PeerTableRow> {
    let friends = state.contacts.iter().filter(|c| c.is_user).count();
    let discovered = state.contacts.len().saturating_sub(friends);
    let friends_slot = if friend_plan_len == 0 {
        1
    } else {
        friend_plan_len
    };
    let friends_end = 1usize.saturating_add(friends_slot);
    let mut data_rows: Vec<_> = (start..end)
        .filter_map(|visual_idx| {
            let plan_idx = crate::tui_helpers::contacts_visual_to_plan(
                visual_idx,
                friend_plan_len,
                discovered_plan_len,
            )?;
            let row_ref = *plan.get(plan_idx)?;
            let mut built =
                contact_table_row(&state.contacts, &state.expanded_contact_ids, row_ref);
            if row_is_blocked(state, row_ref) {
                built.display_name = format!("\u{2298} {}", built.display_name);
            }
            Some(built)
        })
        .collect();
    if start == 0 {
        data_rows.push(crate::tui_helpers::PeerTableRow {
            peer_id: String::new(),
            display_name: contacts_friends_section_label(friends),
            dm_count: 0,
            broadcast_count: 0,
            last_seen: String::new(),
            first_seen: String::new(),
        });
    }
    if friend_plan_len == 0 && start <= 1 && 1 < end {
        data_rows.push(crate::tui_helpers::PeerTableRow {
            peer_id: String::new(),
            display_name: format!("  {CONTACTS_NO_FRIENDS_LABEL}"),
            dm_count: 0,
            broadcast_count: 0,
            last_seen: String::new(),
            first_seen: String::new(),
        });
    }
    let discovered_header = friends_end;
    if start <= discovered_header && discovered_header < end {
        data_rows.push(crate::tui_helpers::PeerTableRow {
            peer_id: String::new(),
            display_name: contacts_discovered_section_label(discovered),
            dm_count: 0,
            broadcast_count: 0,
            last_seen: String::new(),
            first_seen: String::new(),
        });
    }
    if discovered_plan_len == 0
        && start <= discovered_header.saturating_add(1)
        && discovered_header.saturating_add(1) < end
    {
        data_rows.push(crate::tui_helpers::PeerTableRow {
            peer_id: String::new(),
            display_name: format!("  {CONTACTS_NO_DISCOVERED_LABEL}"),
            dm_count: 0,
            broadcast_count: 0,
            last_seen: String::new(),
            first_seen: String::new(),
        });
    }
    data_rows
}

fn contacts_empty_row(label: &str) -> Row<'static> {
    Row::new([
        Cell::from(format!("  {label}")),
        Cell::from(String::new()),
        Cell::from(String::new()),
        Cell::from(String::new()),
        Cell::from(String::new()),
    ])
    .style(Style::default().add_modifier(Modifier::DIM))
}

fn render_contact_table_rows(
    state: &TuiRenderState,
    plan: &[ContactTableRowRef],
    friend_plan_len: usize,
    discovered_plan_len: usize,
    start: usize,
    end: usize,
) -> Vec<Row<'static>> {
    let friend_count = state.contacts.iter().filter(|c| c.is_user).count();
    let discovered_count = state.contacts.len().saturating_sub(friend_count);
    let friends_slot = if friend_plan_len == 0 {
        1
    } else {
        friend_plan_len
    };
    let friends_end = 1usize.saturating_add(friends_slot);
    let mut rows = Vec::new();
    for visual_idx in start..end {
        if visual_idx == 0 {
            rows.push(contacts_section_header_row(
                &crate::fmt::friends_section_label(friend_count),
            ));
            continue;
        }
        if visual_idx == friends_end {
            rows.push(contacts_section_header_row(
                &crate::fmt::discovered_peers_section_label(discovered_count),
            ));
            continue;
        }
        let Some(plan_idx) = crate::tui_helpers::contacts_visual_to_plan(
            visual_idx,
            friend_plan_len,
            discovered_plan_len,
        ) else {
            if friend_plan_len == 0 && visual_idx == 1 {
                rows.push(contacts_empty_row("No friends yet."));
            } else if discovered_plan_len == 0 && visual_idx == friends_end.saturating_add(1) {
                rows.push(contacts_empty_row("No discovered peers."));
            }
            continue;
        };
        let Some(&row_ref) = plan.get(plan_idx) else {
            continue;
        };
        let mut built = contact_table_row(&state.contacts, &state.expanded_contact_ids, row_ref);
        if row_is_blocked(state, row_ref) {
            built.display_name = format!("\u{2298} {}", built.display_name);
        }
        rows.push(Row::new([
            Cell::from(built.display_name),
            Cell::from(peer_count_display(built.dm_count)),
            Cell::from(peer_count_display(built.broadcast_count)),
            Cell::from(built.last_seen),
            Cell::from(built.first_seen),
        ]));
    }
    rows
}

fn contacts_title(state: &TuiRenderState, friends: usize, discovered: usize) -> String {
    state.contact_search_total.map_or_else(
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
    )
}
fn render_empty_peers_state(
    f: &mut ratatui::Frame,
    inner: &std::rc::Rc<[Rect]>,
    title: &str,
    search_active: bool,
) {
    let msg = if search_active {
        crate::fmt::no_contacts_match_placeholder()
    } else {
        crate::fmt::no_contacts_yet_placeholder()
    };
    let Some(main) = inner.first().copied() else {
        return;
    };
    let Some(hint_area) = inner.get(1).copied() else {
        return;
    };
    f.render_widget(
        ratatui::widgets::Paragraph::new(msg)
            .block(crate::tui_render::bordered_block(title.to_owned()))
            .wrap(ratatui::widgets::Wrap { trim: true }),
        main,
    );
    let hint = ratatui::widgets::Paragraph::new(ratatui::text::Line::from(
        ratatui::text::Span::styled(
            "Up/Down or wheel move  Enter opens DM  e expands/collapses  a accepts friend request  d rejects friend request  / searches  b blocks selected device  n sorts by name  1 sorts by DMs  2 sorts by broadcasts  3 sorts by last seen  4 sorts by first seen  c opens direct call  i opens Peer Info",
            ratatui::style::Style::default().fg(ratatui::style::Color::DarkGray),
        ),
    ))
    .wrap(ratatui::widgets::Wrap { trim: true });
    f.render_widget(hint, hint_area);
}
/// Render the Contacts tab with selection support
pub fn render_peers_content(f: &mut ratatui::Frame, area: Rect, state: &TuiRenderState) {
    let contacts_area = render_friend_requests_block(
        f,
        area,
        state.pending_friend_request_count,
        state.pending_friend_request_from.as_deref(),
    );
    let page_height = usize::from(contacts_area.height.saturating_sub(4)).max(1);
    let plan = contact_table_plan(&state.contacts, &state.expanded_contact_ids);
    let friend_plan_len =
        contact_table_friends_plan_len(&state.contacts, &state.expanded_contact_ids);
    let discovered_plan_len = plan.len().saturating_sub(friend_plan_len);
    let visual_total = contacts_visual_row_count(friend_plan_len, discovered_plan_len);
    let selected_plan =
        (!plan.is_empty()).then(|| state.peer_selection.min(plan.len().saturating_sub(1)));
    let selected_visual = selected_plan.map(|p| contacts_plan_to_visual(p, friend_plan_len));
    let (start, end) = peer_table_visible_range(
        state.peer_table_offset,
        selected_visual,
        visual_total,
        page_height,
    );

    let friends = state.contacts.iter().filter(|c| c.is_user).count();
    let discovered = state.contacts.len().saturating_sub(friends);
    let title = contacts_title(state, friends, discovered);

    let inner = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(contacts_area);

    if state.contacts.is_empty() {
        render_empty_peers_state(f, &inner, &title, state.contact_search_total.is_some());
        return;
    }
    let table_area = *inner.first().unwrap_or(&contacts_area);
    let hint_area = *inner.get(1).unwrap_or(&contacts_area);

    if plan.is_empty() {
        let msg = match state.contact_search_total {
            Some(_) => CONTACTS_NO_MATCH_LABEL,
            None => CONTACTS_EMPTY_LABEL,
        };
        let empty = Paragraph::new(msg)
            .block(Block::default().title(title).borders(Borders::ALL))
            .style(Style::default().add_modifier(Modifier::DIM));
        f.render_widget(empty, table_area);
        return;
    }

    let body = render_contact_table_rows(
        state,
        &plan,
        friend_plan_len,
        discovered_plan_len,
        start,
        end,
    );

    let header_cells: Vec<Cell> =
        peer_table_header_labels(state.peer_sort_column, state.peer_sort_ascending)
            .into_iter()
            .map(Cell::from)
            .collect();
    let header = Row::new(header_cells).style(Style::default().add_modifier(Modifier::BOLD));

    let data_rows = contacts_width_rows(
        state,
        &plan,
        friend_plan_len,
        discovered_plan_len,
        start,
        end,
    );
    let widths: Vec<Constraint> = peer_table_column_widths(
        &data_rows,
        state.peer_sort_column,
        state.peer_sort_ascending,
    )
    .into_iter()
    .map(|w| Constraint::Length(u16::try_from(w).unwrap_or(u16::MAX)))
    .collect();
    let table = Table::new(body, widths)
        .header(header)
        .block(Block::default().title(title).borders(Borders::ALL))
        .row_highlight_style(Style::default().bg(state.palette.selection_bg()));

    let mut table_state = TableState::new();
    table_state.select(selected_visual.map(|sel| sel.saturating_sub(start)));
    *table_state.offset_mut() = 0;
    f.render_stateful_widget(table, table_area, &mut table_state);

    let hint = Paragraph::new(
        "e: expand/collapse ×N · 1-5 (n/m/b/l/f): sort · o: order · click header · PgUp/PgDn: page",
    )
    .style(Style::default().add_modifier(Modifier::DIM));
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
