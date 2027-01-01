//! Pure rendering helpers shared by the TUI binary and tests.

use super::{PeerRecord, TuiRenderState};
use crate::types::StringMap;
use std::collections::{HashMap, VecDeque};

/// Collapse a device list into single-device contact rows via the shared
/// grouping builder (no identity DB: tests have no bindings, so every device
/// stays an unbound single row — exactly the pre-contacts rendering).
#[must_use]
pub(super) fn contacts_for_peers(peers: &[PeerRecord]) -> Vec<crate::contacts::ContactRow> {
    let devices: Vec<crate::contacts::ContactDeviceInput> = peers
        .iter()
        .map(|p| crate::contacts::ContactDeviceInput {
            peer_id: p.peer_id.clone(),
            first_seen: p.first_seen.clone(),
            last_seen: p.last_seen.clone(),
            received_nickname: None,
            local_nickname: None,
        })
        .collect();
    let device_display_names: HashMap<String, String> = peers
        .iter()
        .map(|p| {
            (
                p.peer_id.clone(),
                crate::get_peer_display_name_or_short(&p.peer_id),
            )
        })
        .collect();
    let stats: HashMap<String, crate::messages::PeerMessageStats> = HashMap::new();
    crate::contacts::build_contact_rows(
        &devices,
        &device_display_names,
        &HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
        &stats,
    )
}

/// Calculate visible items and effective offset for string-based messages with auto/manual scroll
#[must_use]
pub fn calc_visible_strings(
    messages: &VecDeque<String>,
    auto_scroll: bool,
    scroll_offset: usize,
    text_width: usize,
    usable_height: usize,
) -> (usize, usize) {
    let msgs: Vec<String> = messages.iter().cloned().collect();
    calc_visible_impl(&msgs, auto_scroll, scroll_offset, usable_height, |m| {
        count_lines(m, text_width)
    })
}

/// Count wrapped lines of text, accounting for ANSI codes and terminal width.
///
/// Uses display width (CJK/wide characters count as two columns) rather than
/// byte length, so wide-character messages wrap like the terminal does.
#[must_use]
pub fn count_lines(text: &str, text_width: usize) -> usize {
    use unicode_width::UnicodeWidthStr;

    if text_width == 0 || text.is_empty() {
        return 1;
    }
    let clean_text = crate::logging::strip_ansi_codes(text);
    let lines: Vec<&str> = clean_text.split('\n').collect();

    let mut total: usize = 0;
    for (i, line) in lines.iter().enumerate() {
        if line.is_empty() {
            if i < lines.len().saturating_sub(1) {
                total = total.saturating_add(1);
            }
        } else {
            total = total.saturating_add(line.width().div_ceil(text_width));
        }
    }
    total.max(1)
}

const MIN_VISIBLE: usize = 1;

/// Number of terminal rows a `ListItem` occupies in a ratatui `List`.
///
/// `List` renders each newline-separated segment as one row and clips lines
/// that are longer than the pane (it never width-wraps), so the row count is
/// the number of newline-delimited segments, not `count_lines`' wrapped
/// estimate. Chat, DM, broadcast, and log panes all render their messages via
/// `List`, so the scroll math, the renderer, and the click hit-testing must
/// all agree on this count.
#[must_use]
pub fn list_item_lines(text: &str) -> usize {
    text.split('\n').count()
}

/// Maximum top-item index for a `List`-rendered pane.
///
/// Scrolling is bottom-aligned: the newest item can sit at most level with the
/// bottom of the pane, so the offset never exceeds `len - visible`, where
/// `visible` is how many leading items fit. A larger offset would only reveal
/// empty space below the newest message and would stop auto-scroll from
/// re-engaging when the user scrolls back down to the bottom.
#[must_use]
pub fn max_list_scroll_offset(line_counts: &[usize], usable_height: usize) -> usize {
    if line_counts.is_empty() {
        return 0;
    }
    let mut used: usize = 0;
    let mut visible: usize = 0;
    for &lines in line_counts {
        if used > 0 && used.saturating_add(lines) > usable_height {
            break;
        }
        used = used.saturating_add(lines);
        visible = visible.saturating_add(1);
    }
    line_counts.len().saturating_sub(visible.max(MIN_VISIBLE))
}

/// Compute the visible window for `List`-rendered panes (chat, DM, log).
///
/// Same `(visible, effective_offset)` contract as [`calc_visible_strings`],
/// but rows-per-item uses [`list_item_lines`] so it matches how ratatui's
/// `List` actually lays out items (no width wrapping).
#[must_use]
pub fn calc_visible_list_items(
    messages: &VecDeque<String>,
    auto_scroll: bool,
    scroll_offset: usize,
    usable_height: usize,
) -> (usize, usize) {
    let msgs: Vec<String> = messages.iter().cloned().collect();
    calc_visible_impl(
        &msgs,
        auto_scroll,
        scroll_offset,
        usable_height,
        list_item_lines,
    )
}

/// Translate a transcript's global selected row into the relative index
/// ratatui's `ListState` expects. `None` when no row is selected or the chosen
/// row is scrolled out of the visible window.
#[must_use]
pub const fn selected_visible_index(
    selected: Option<usize>,
    effective_offset: usize,
    visible: usize,
) -> Option<usize> {
    match selected {
        Some(index) if index >= effective_offset => {
            let relative = index.saturating_sub(effective_offset);
            if relative < visible {
                Some(relative)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn calc_visible_impl<F>(
    messages: &[String],
    auto_scroll: bool,
    scroll_offset: usize,
    usable_height: usize,
    get_lines: F,
) -> (usize, usize)
where
    F: Fn(&str) -> usize,
{
    let line_counts: Vec<usize> = messages.iter().map(|m| get_lines(m)).collect();
    calc_visible_counts(&line_counts, auto_scroll, scroll_offset, usable_height)
}

/// Shared `(visible, effective_offset)` window math over per-item line counts.
///
/// Both the string-based and `List`-based renderers funnel through this, so a
/// revealed cursor and the frame that highlights it cannot disagree on which
/// rows are on screen.
fn calc_visible_counts(
    line_counts: &[usize],
    auto_scroll: bool,
    scroll_offset: usize,
    usable_height: usize,
) -> (usize, usize) {
    let total = line_counts.len();
    if total == 0 {
        return (0, 0);
    }
    let mut used = 0usize;
    let mut visible = 0usize;
    if auto_scroll {
        for &lines in line_counts.iter().rev() {
            if used > 0 && used.saturating_add(lines) > usable_height {
                break;
            }
            used = used.saturating_add(lines);
            visible = visible.saturating_add(1);
        }
        (visible, total.saturating_sub(visible))
    } else {
        for &lines in line_counts.iter().skip(scroll_offset) {
            if used > 0 && used.saturating_add(lines) > usable_height {
                break;
            }
            used = used.saturating_add(lines);
            visible = visible.saturating_add(1);
        }
        (visible.max(MIN_VISIBLE), scroll_offset)
    }
}

/// New `(scroll_offset, auto_scroll)` that brings `target` into view.
///
/// Bare arrow scrolling never calls this: it is only used after the keyboard
/// cursor moves outside the visible window. Moving up pins the target at the
/// top; moving down walks back from it to find the smallest window that still
/// fits, re-engaging auto-scroll when that window is the newest one.
#[must_use]
pub fn reveal_list_item_offset(
    line_counts: &[usize],
    usable_height: usize,
    current_offset: usize,
    auto_scroll: bool,
    target: usize,
) -> (usize, bool) {
    let total = line_counts.len();
    if total == 0 {
        return (current_offset, auto_scroll);
    }
    let target = target.min(total.saturating_sub(1));
    let (visible, effective_offset) =
        calc_visible_counts(line_counts, auto_scroll, current_offset, usable_height);
    if target >= effective_offset && target < effective_offset.saturating_add(visible) {
        return (current_offset, auto_scroll);
    }
    if target < effective_offset {
        return (target, false);
    }
    let mut used = 0usize;
    let mut start = target;
    // Walk backwards over the target's *prefix*, not the transcript tail:
    // `distance` is how far an earlier item sits from the target. Iterating the
    // tail would sum unrelated newer rows and could leave the target outside
    // the window when messages have uneven heights.
    for (distance, lines) in line_counts
        .iter()
        .take(target.saturating_add(1))
        .rev()
        .copied()
        .enumerate()
    {
        if used > 0 && used.saturating_add(lines) > usable_height {
            break;
        }
        used = used.saturating_add(lines);
        start = target.saturating_sub(distance);
    }
    // Compare against the renderer's actual bottom window, not
    // `max_list_scroll_offset`: with uneven message heights the largest legal
    // offset can show fewer rows than the auto-scrolled tail. Reaching the
    // tail must re-engage auto-scroll so the next message still follows.
    let (_, bottom_offset) = calc_visible_counts(line_counts, true, 0, usable_height);
    if start >= bottom_offset {
        (bottom_offset, true)
    } else {
        (start, false)
    }
}

/// Return a checkmark prefix (`"v "`) if any peer has acknowledged the given
/// broadcast message, or two spaces otherwise.
#[must_use]
pub fn broadcast_receipt_prefix(
    msg_id: Option<&str>,
    broadcast_receipts: &StringMap<StringMap<f64>>,
) -> &'static str {
    msg_id.map_or("  ", |msg_id| {
        let confirmed = broadcast_receipts
            .get(msg_id)
            .map_or(0, std::collections::HashMap::len);
        if confirmed == 0 { "  " } else { "v " }
    })
}

/// Return a checkmark prefix (`"v "`) if the recipient has acknowledged the
/// given direct message, or two spaces otherwise.
#[must_use]
pub fn dm_receipt_prefix(
    msg_id: Option<&str>,
    dm_receipts: &StringMap<(String, f64)>,
) -> &'static str {
    match msg_id {
        Some(msg_id) if dm_receipts.contains_key(msg_id) => "v ",
        _ => "  ",
    }
}

/// Read-receipt suffix for one outgoing DM: `" (seen)"` when a recipient
/// marked it read (kind-2), empty otherwise. Appended after the body so the
/// line reads `v hello (seen)`.
#[must_use]
pub fn dm_seen_suffix<S: std::hash::BuildHasher>(
    msg_id: Option<&str>,
    dm_seen: &std::collections::HashSet<String, S>,
) -> &'static str {
    match msg_id {
        Some(msg_id) if dm_seen.contains(msg_id) => " (seen)",
        _ => "",
    }
}

/// Render the aggregated reactions on one message as a compact inline suffix,
/// e.g. `"  [👍 2] [❤️ 1*]"`.
///
/// A trailing `*` marks a chip this install reacted with. Returns an empty
/// string when the message has no reactions, so callers can append it verbatim
/// to a rendered message line (US-008).
#[must_use]
pub fn reaction_suffix<S: std::hash::BuildHasher>(
    msg_id: Option<&str>,
    reactions: &HashMap<String, Vec<crate::reactions::ReactionSummary>, S>,
) -> String {
    let Some(summaries) = msg_id.and_then(|id| reactions.get(id)) else {
        return String::new();
    };
    let mut out = String::new();
    for summary in summaries {
        out.push_str(" [");
        out.push_str(&summary.emoji);
        out.push(' ');
        out.push_str(&summary.count.to_string());
        if summary.mine {
            out.push('*');
        }
        out.push(']');
    }
    out
}

/// Maps a clicked terminal row to the message index it falls within.
///
/// Uses each message's rendered line count and the starting content row to
/// locate the message. Returns `None` if the click was above the content area
/// or past the last message.
#[must_use]
pub fn row_to_visible_index(
    line_counts: &[usize],
    first_content_row: usize,
    click_row: usize,
) -> Option<usize> {
    if click_row < first_content_row {
        return None;
    }
    let mut current_row = first_content_row;

    for (idx, line_count) in line_counts.iter().copied().enumerate() {
        let message_end_row = current_row.saturating_add(line_count);
        if click_row < message_end_row {
            return Some(idx);
        }
        current_row = message_end_row;
    }

    None
}

/// Get the tab content based on active tab index
#[must_use]
pub fn get_tab_content(state: &TuiRenderState) -> crate::tui_tabs::TabContent {
    let tab_title = state
        .tab_titles
        .get(state.active_tab)
        .cloned()
        .unwrap_or_default();

    if tab_title.starts_with("DM: ") {
        let peer = tab_title.trim_start_matches("DM: ").to_string();
        crate::tui_tabs::TabContent::Direct(peer)
    } else if tab_title.starts_with("Group: ") {
        let group_id = tab_title.trim_start_matches("Group: ").to_string();
        crate::tui_tabs::TabContent::GroupChat(group_id)
    } else if tab_title.starts_with("Info: ") {
        let peer = tab_title.trim_start_matches("Info: ").to_string();
        crate::tui_tabs::TabContent::PeerInfo(peer)
    } else if tab_title == "Contacts" {
        crate::tui_tabs::TabContent::Contacts
    } else if tab_title == "Groups" {
        crate::tui_tabs::TabContent::Groups
    } else if tab_title == "Log" {
        crate::tui_tabs::TabContent::Log
    } else if tab_title == "Settings" {
        crate::tui_tabs::TabContent::Settings
    } else if tab_title == "Shares" {
        crate::tui_tabs::TabContent::Shares
    } else {
        crate::tui_tabs::TabContent::Chat
    }
}
