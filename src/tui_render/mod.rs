//! TUI rendering functions for both binary and tests.

mod chat;
mod groups;
mod log;
mod peer_info;
mod peers;
mod settings;
mod shares;
mod shortcuts;

pub use chat::{render_chat_content, render_dm_content};
pub use groups::{render_group_chat_content, render_groups_content};
pub use log::render_log_content;
pub use peer_info::render_peer_info_content;
pub use peers::render_peers_content;
pub use settings::{
    SettingsLine, render_settings_content, settings_click_device_target, settings_device_target,
    settings_pane_rects, settings_pane_visual_lines, settings_visual_lines,
    sorted_settings_device_ids, sorted_settings_peer_ids,
};
pub use shares::render_shares_content;
pub use shortcuts::{
    render_shortcuts, render_shortcuts_help_popup, shortcuts_help_text, shortcuts_text,
};

use crate::fmt::short_peer_id;
use crate::tui_render_state::{TuiRenderState, get_tab_content};
use crate::tui_tabs::TabContent;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, Clear, Paragraph, Tabs, Wrap},
};

/// Label for the shared unread-message banner. `None` means nothing to show.
#[must_use]
pub fn unread_banner_label(count: usize) -> Option<String> {
    crate::fmt::unread_count_label(count).map(|label| format!("▼ {label} — End: jump to latest"))
}

/// Render the shared "N new — End: jump to latest" overlay at the bottom of a
/// message pane. Broadcast chat, DM and group panes all call this so the
/// wording and placement cannot drift. A count of zero is a no-op.
pub(crate) fn render_unread_banner(
    f: &mut ratatui::Frame,
    area: Rect,
    count: usize,
    accent: ratatui::style::Color,
) {
    let Some(label) = unread_banner_label(count) else {
        return;
    };
    let banner_y = area.y.saturating_add(area.height.saturating_sub(2));
    let banner_area = Rect::new(
        area.x.saturating_add(1),
        banner_y,
        area.width.saturating_sub(2),
        1,
    );
    let banner =
        Paragraph::new(label).style(Style::default().fg(accent).add_modifier(Modifier::BOLD));
    f.render_widget(banner, banner_area);
}

/// Render a full TUI frame
pub fn render_frame(f: &mut ratatui::Frame, state: &mut TuiRenderState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(f.area());

    let default_rect = Rect::default();
    let tab_area = chunks.first().unwrap_or(&default_rect);
    let content_area = chunks.get(1).unwrap_or(&default_rect);
    let input_area = chunks.get(2).unwrap_or(&default_rect);
    let shortcut_area = chunks.get(3).unwrap_or(&default_rect);
    let status_area = chunks.get(4).unwrap_or(&default_rect);

    render_tabs(f, *tab_area, state);

    let tab_content = get_tab_content(state);
    render_tab_content(f, *content_area, &tab_content, state);

    render_input_section(f, *input_area, state, &tab_content);
    render_shortcuts(f, *shortcut_area, &tab_content, state.kitty_keyboard_active);
    render_status_bar(f, *status_area, state);

    if let Some(ref text) = state.popup {
        if text.as_str() == shortcuts_help_text() {
            render_shortcuts_help_popup(f, text.clone(), state.palette);
        } else {
            render_popup(f, text.clone(), state.palette);
        }
    }

    render_message_search_overlay(f, state);
}

/// Message-search results overlay (TUI `Ctrl+F`).
///
/// A centered, bordered list of the canonical transcript previews with the
/// highlighted hit. An empty result still shows, so a "no matches" answer is
/// visible feedback.
pub fn render_message_search_overlay(f: &mut ratatui::Frame, state: &TuiRenderState) {
    use ratatui::widgets::{Clear, List, ListItem, ListState};

    let Some(view) = state.message_search.as_ref() else {
        return;
    };
    let area = f.area();
    let w = area.width.saturating_mul(70) / 100;
    let h = area.height.saturating_mul(40) / 100;
    let popup = Rect {
        x: area.x.saturating_add(area.width.saturating_sub(w) / 2),
        y: area.y.saturating_add(area.height.saturating_sub(h) / 2),
        width: w.max(20).min(area.width),
        height: h.max(6).min(area.height),
    };

    f.render_widget(Clear, popup);
    let title = if view.lines.is_empty() {
        format!("Search: no matches for \"{}\"", view.query)
    } else {
        format!(
            "Search \"{}\" - {} hit(s) - j/k move, Enter jumps, Esc closes",
            view.query,
            view.lines.len()
        )
    };
    let items: Vec<ListItem> = view
        .lines
        .iter()
        .map(|line| ListItem::new(line.as_str()))
        .collect();
    let list = List::new(items)
        .block(bordered_block(title))
        .highlight_style(Style::default().bg(state.palette.selection_bg()));
    let mut list_state = ListState::default();
    list_state.select(
        (!view.lines.is_empty()).then(|| view.cursor.min(view.lines.len().saturating_sub(1))),
    );
    f.render_stateful_widget(list, popup, &mut list_state);
}

/// Render the tab bar
pub fn render_tabs(f: &mut ratatui::Frame, area: Rect, state: &TuiRenderState) {
    let titles: Vec<&str> = state
        .tab_titles
        .iter()
        .map(std::string::String::as_str)
        .collect();
    let tabs = Tabs::new(titles)
        .style(Style::default().fg(state.palette.accent()))
        .select(state.active_tab)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    f.render_widget(tabs, area);
}

/// Render tab content
pub fn render_tab_content(
    f: &mut ratatui::Frame,
    area: Rect,
    tab_content: &TabContent,
    state: &mut TuiRenderState,
) {
    match tab_content {
        TabContent::Chat => render_chat_content(f, area, state),
        TabContent::Contacts => render_peers_content(f, area, state),
        TabContent::Groups => render_groups_content(f, area, state),
        TabContent::GroupChat(group_id) => render_group_chat_content(f, area, group_id, state),
        TabContent::Direct(peer_id) => render_dm_content(f, area, peer_id, state),
        TabContent::Log => render_log_content(f, area, state),
        TabContent::Settings => render_settings_content(f, area, state),
        TabContent::Shares => render_shares_content(f, area, state),
        TabContent::PeerInfo(peer_id) => render_peer_info_content(f, area, peer_id, state),
    }
}

/// Shared bordered list/paragraph block with the given title.
pub(crate) fn bordered_block(title: String) -> Block<'static> {
    Block::default().title(title).borders(Borders::ALL)
}

/// Render input section
pub fn render_input_section(
    f: &mut ratatui::Frame,
    area: Rect,
    state: &TuiRenderState,
    tab_content: &TabContent,
) {
    let title = if state.is_adding_reaction() {
        "Reaction emoji".to_string()
    } else if state.is_editing_message() {
        "Edit message (local only)".to_string()
    } else if state.is_editing_share_grant() {
        let action = state.share_grant_action.unwrap_or("Share grant");
        state.share_grant_mode.map_or_else(
            || action.to_string(),
            |mode| format!("{action} ({})", crate::shares::mode_label(mode)),
        )
    } else if state.is_dialing_peer() {
        "Dial peer address".to_string()
    } else if state.is_looking_up_peer() {
        "Look up peer ID".to_string()
    } else if state.input_mode == crate::InputMode::AcceptingDirectInvite {
        "Accept direct invite".to_string()
    } else if state.is_adding_network_peer() {
        format!(
            "Add {} multiaddr",
            state.network_peer_kind.as_deref().unwrap_or("network peer")
        )
    } else if state.is_editing_public_dht_addresses() {
        "Published DHT addresses (comma-separated IPs)".to_string()
    } else if state.input_mode == crate::InputMode::AddingShareFiles {
        "Add local file".to_string()
    } else if state.input_mode == crate::InputMode::RenamingShareEntry {
        "Rename share file".to_string()
    } else if state.input_mode == crate::InputMode::BindingShare {
        "Bind share folder".to_string()
    } else if state.input_mode == crate::InputMode::CreatingShare {
        "Create share".to_string()
    } else if state.input_mode == crate::InputMode::ExportingLocationTrack {
        "Export location track (from;to)".to_string()
    } else if state.is_creating_group() {
        "Create or Join Group".to_string()
    } else if state.is_searching_contacts() {
        "Search Contacts".to_string()
    } else if state.is_searching_messages() {
        "Search Messages".to_string()
    } else if state.is_editing_contact_nickname() {
        let label = state
            .contact_nickname_target
            .as_deref()
            .unwrap_or("contact");
        format!("Contact Nickname ({label})")
    } else if state.is_editing_nickname() {
        let label = if state.is_editing_local_nickname() {
            "Local Nickname"
        } else {
            "Edit Nickname"
        };
        format!("{label} ({})", short_peer_id(&state.nickname_device_id))
    } else if let Some(preview) = state.reply_preview.as_deref() {
        format!("Reply: {preview}")
    } else {
        "Input".to_string()
    };

    let input_block = Block::default().title(title).borders(Borders::ALL);

    if tab_content.is_input_enabled() || state.is_modal_editor() || state.is_searching_contacts() {
        let inner_area = input_block.inner(area);
        f.render_widget(input_block, area);
        let input = Paragraph::new(state.input_text.as_str());
        f.render_widget(input, inner_area);
    } else {
        f.render_widget(input_block, area);
    }
}

/// Shortcut hint line for the given tab.
///
/// Status bar text shared by renderers.
#[must_use]
pub fn status_bar_text(connected: bool, mouse_capture: bool) -> String {
    let mouse = if mouse_capture { "ON" } else { "OFF" };
    let conn = if connected {
        "Connected"
    } else {
        "Disconnected"
    };
    format!("{conn} [Mouse: {mouse}]")
}

/// Render status bar
pub fn render_status_bar(f: &mut ratatui::Frame, area: Rect, state: &TuiRenderState) {
    let connected = !state.connected_device_ids.is_empty()
        || (!state.local_peer_id.is_empty() && state.local_peer_id != "unknown");
    let status = Paragraph::new(status_bar_text(connected, state.mouse_capture));
    f.render_widget(status, area);
}

/// Render an ordinary informational popup.
pub fn render_popup(f: &mut ratatui::Frame, text: String, palette: crate::theme::Palette) {
    render_bordered_popup(f, text, 70, 40, "Details", palette);
}

/// Shared centered popup geometry for notices and the shortcut-help overlay.
pub(super) fn render_bordered_popup(
    f: &mut ratatui::Frame,
    text: String,
    width_percent: u16,
    height_percent: u16,
    title: &'static str,
    palette: crate::theme::Palette,
) {
    let area = f.area();
    let w = area.width.saturating_mul(width_percent) / 100;
    let h = area.height.saturating_mul(height_percent) / 100;
    let popup = Rect {
        x: area.x.saturating_add(area.width.saturating_sub(w) / 2),
        y: area.y.saturating_add(area.height.saturating_sub(h) / 2),
        width: w.max(20).min(area.width),
        height: h.max(6).min(area.height),
    };

    f.render_widget(Clear, popup);
    let p = Paragraph::new(text)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .style(Style::default().bg(palette.popup_bg())),
        )
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: false });
    f.render_widget(p, popup);
}
