//! TUI rendering functions for both binary and tests.

mod chat;
mod groups;
mod peer_info;
mod peers;
mod settings;
mod shares;

pub use chat::{render_chat_content, render_dm_content};
pub use groups::{render_group_chat_content, render_groups_content};
pub use peer_info::render_peer_info_content;
pub use peers::render_peers_content;
pub use settings::{
    SettingsLine, render_settings_content, settings_click_peer_target, settings_pane_rects,
    settings_pane_visual_lines, settings_peer_target, settings_visual_lines,
    sorted_settings_device_ids, sorted_settings_peer_ids,
};
pub use shares::render_shares_content;

use crate::fmt::short_peer_id;
use crate::tui_render_state::{TuiRenderState, calc_visible_list_items, get_tab_content};
use crate::tui_tabs::TabContent;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Tabs, Wrap},
};

/// Render the shared "N new — End: jump to latest" overlay at the bottom of a
/// message pane. Broadcast chat, DM and group panes all call this so the
/// wording and placement cannot drift. A count of zero is a no-op.
pub(crate) fn render_unread_banner(
    f: &mut ratatui::Frame,
    area: Rect,
    count: usize,
    accent: ratatui::style::Color,
) {
    if count == 0 {
        return;
    }
    let label = if count == 1 {
        "▼ 1 new message — End: jump to latest".to_string()
    } else {
        format!("▼ {count} new messages — End: jump to latest")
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

/// Render log content.
pub fn render_log_content(f: &mut ratatui::Frame, area: Rect, state: &TuiRenderState) {
    let log_list = if state.log_messages.is_empty() {
        List::new(vec![ListItem::new("No logs yet")])
    } else {
        let usable_height = usize::from(area.height.saturating_sub(2));
        let (visible, effective_offset) = calc_visible_list_items(
            &state.log_messages,
            state.auto_scroll.log,
            state.log_scroll_offset,
            usable_height,
        );
        let visible_logs: Vec<ListItem> = state
            .log_messages
            .iter()
            .skip(effective_offset)
            .take(visible)
            .map(|line| ListItem::new(line.as_str()))
            .collect();
        List::new(visible_logs)
    }
    .block(Block::default().title("Logs").borders(Borders::ALL));
    f.render_widget(log_list, area);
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
        format!("{label} ({})", short_peer_id(&state.nickname_peer_id))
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
/// Bindings are documented only where they are active: Ctrl+Up/Down moves the
/// message cursor on the three chat tabs (verbs then act on the selected row,
/// newest if none selected), Ctrl+P on every tab with a peer target (Contacts,
/// Direct, Chat, Group, Info), Ctrl+I (kitty) on a Direct/DM tab, `i` on
/// Contacts, `Ctrl+N` (owner-side contact name) on Contacts, `n` (local
/// nickname) on a Peer Info tab, `Ctrl+G` (canonical map link) on the three
/// chat tabs, `Ctrl+G`/`Ctrl+V` (generate/accept direct invite) on Settings,
/// `Ctrl+L` (GPX export) on a Direct tab, `Del` on the three chat tabs.
#[must_use]
pub const fn shortcuts_text(tab_content: &TabContent, kitty: bool) -> &'static str {
    match tab_content {
        TabContent::Contacts => {
            "Tab: next | Up/Down: select | Enter: open DM | i/Ctrl+P: Peer Info | c: call | d: link device | Ctrl+N: contact name | /: search | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::PeerInfo(_) => {
            "Tab: next | Enter: open DM | c: call | d: link device | b: block/unblock | n: set local nickname | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Groups => {
            "Tab: next | Up/Down: select | Enter: open chat | g: create/join | d: leave | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Settings => {
            "Tab: next | n: nickname | Ctrl+P: peer info | d: dial | Ctrl+D: find peer ID | Ctrl+F: friend request | Ctrl+G: generate invite | Ctrl+V: accept invite | b/r: add bootstrap/relay | x: remove | l: LAN | p: public DHT | a: any IP | e: edit IPs | t: theme | c: accent | s: sound | o: desktop alert | E: db encryption | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Direct(_) if kitty => {
            "Tab: next | Ctrl+Up/Down: select | Ctrl+I/Ctrl+P: Peer Info | Ctrl+R: reply | Ctrl+Y: react | Ctrl+C: copy | Ctrl+O: open file | Ctrl+G: open map | Ctrl+L: export GPX | PgUp/PgDn: scroll | Home/End: jump | Enter: send | Del: delete sent | Ctrl+E: edit sent | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Direct(_) => {
            "Tab: next | Ctrl+Up/Down: select | Ctrl+P: Peer Info | Ctrl+R: reply | Ctrl+Y: react | Ctrl+C: copy | Ctrl+O: open file | Ctrl+G: open map | Ctrl+L: export GPX | PgUp/PgDn: scroll | Home/End: jump | Enter: send | Del: delete sent | Ctrl+E: edit sent | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Chat | TabContent::GroupChat(_) => {
            "Tab: next | Ctrl+Up/Down: select | Ctrl+P: Peer Info | Ctrl+R: reply | Ctrl+Y: react | Ctrl+C: copy | Ctrl+O: open file | Ctrl+G: open map | PgUp/PgDn: scroll | Home/End: jump | Enter: send | Del: delete sent | Ctrl+E: edit sent | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Log => {
            "Tab: next | PgUp/PgDn: scroll | Home/End: jump | Ctrl+C: copy all | c: clear logs | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Shares => {
            "Tab: next | Up/Down: share | Left/Right: peer | Ctrl+Up/Down: grant | Ctrl+Left/Right: file | j/k: offer | Enter: accept | c: create | b: bind folder | A: add file | R: rename | s: snapshot | u: publish | f: discover | d: mark delete | Ctrl+D: publish deletions | D: delete share | a: add grant | x: revoke grant | m: refresh manifest | o: re-advertise | r: refresh | F12: mouse | ?: help | Ctrl+Q: quit"
        }
    }
}

/// Compact modal table shown when the TUI receives `?`.
///
/// Kept here (rather than in the binary) so the exact payload is testable and
/// the popup can be recognized when rendering. It deliberately names only
/// bindings that are live somewhere in the TUI; the full per-tab reference is
/// `KEYBOARD_SHORTCUTS.md`.
#[must_use]
pub const fn shortcuts_help_text() -> &'static str {
    r"Tab / Shift+Tab  Next / previous tab      Ctrl+W  Close transient tab
?  This help                             F12  Mouse   Ctrl+Q  Quit
Up/Down  Move   PgUp/PgDn  Page   Home/End  First / last
Ctrl+Up/Down  Message cursor (clamped; Esc clears)
Enter  Send / open / save   Shift+Enter  Newline   Esc  Cancel / back

Chat / DM / Group: click a message -> sender's Peer Info
Chat / DM / Group: verbs act on the selected row (newest if none selected)
DM: cursor targets the bottom DM pane; bare arrows/wheel still scroll the hovered pane
Chat / DM / Group: Ctrl+R -> reply | Ctrl+Y -> react | Ctrl+C -> copy (OSC 52)
Reaction prompt: 1-6 quick emoji | Enter custom token | Esc cancel
Chat / DM / Group: Ctrl+O -> open attachment | Ctrl+G -> open the selected row's canonical map | Del -> delete sent (local) | Ctrl+E -> edit sent (local)
Chat / DM / Group: /file <path> -> attach and send a local file
DM: Ctrl+I (kitty) / Ctrl+P -> partner's Peer Info
DM: Ctrl+L -> export this device's location track to GPX
Chat / Group: Ctrl+P -> newest/sender target (unchanged by selection) | Contacts: Ctrl+P -> selected peer
Info: Ctrl+P -> connected peer / bound device | click a peer row for its Peer Info

Contacts: i Info | e expand | c call | d link device | Ctrl+N edit contact name | / search | 1-5 sort | o reverse
Groups: g create/join | d leave | y confirm leave
Peer Info: n local nickname | c call | d link device | b block / unblock
Shares: Up/Down share | Left/Right peer | Ctrl+Up/Down grant | Ctrl+Left/Right file | c create | b bind/clear folder | A add file | R rename | s snapshot | u publish | p private/public | w anon writes | f discover | j/k offer | Enter accept | d mark delete | Ctrl+D publish deletions | D delete share | a add grant | x revoke | m manifest | o re-advertise | r refresh
Log: Ctrl+C copy all logs | c clear logs
Settings: n nickname | d dial | Ctrl+D find peer ID | Ctrl+F friend request | Ctrl+G generate invite | Ctrl+V accept invite | b/r add peer | x remove | l LAN only | p public DHT | a any IP | e edit IPs | t dark/light | c accent | s sound | o desktop alert

Prompts own the input; Esc unwinds one layer: active prompt/editor -> reply draft -> message selection -> Chat. Full reference: KEYBOARD_SHORTCUTS.md"
}

/// Render the dedicated, larger popup used by [`shortcuts_help_text`].
pub fn render_shortcuts_help_popup(
    f: &mut ratatui::Frame,
    text: String,
    palette: crate::theme::Palette,
) {
    render_bordered_popup(
        f,
        text,
        90,
        80,
        "Keyboard shortcuts — any key to close",
        palette,
    );
}

/// Render shortcuts help, tailored to the active tab
pub fn render_shortcuts(f: &mut ratatui::Frame, area: Rect, tab_content: &TabContent, kitty: bool) {
    let shortcuts = Paragraph::new(shortcuts_text(tab_content, kitty));
    f.render_widget(shortcuts, area);
}

/// Render status bar
pub fn render_status_bar(f: &mut ratatui::Frame, area: Rect, state: &TuiRenderState) {
    let mouse = if state.mouse_capture { "ON" } else { "OFF" };
    let status = Paragraph::new(format!("Connected [Mouse: {mouse}]"));
    f.render_widget(status, area);
}

/// Render an ordinary informational popup.
pub fn render_popup(f: &mut ratatui::Frame, text: String, palette: crate::theme::Palette) {
    render_bordered_popup(f, text, 70, 40, "Details", palette);
}

/// Shared centered popup geometry for notices and the shortcut-help overlay.
fn render_bordered_popup(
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
