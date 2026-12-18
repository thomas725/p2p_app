//! Pure helper functions for TUI modules that can be unit tested.
//! These functions avoid async state, channels, and external I/O.

use std::collections::VecDeque;

use crate::PeerRecord;

/// Sort peers by last seen time (descending)
pub fn sort_peers_by_last_seen(
    peers: &mut VecDeque<PeerRecord>,
    current_selection: usize,
) -> usize {
    let selected_peer_id = peers.get(current_selection).map(|p| p.peer_id.clone());

    let mut peers_vec: Vec<_> = peers.drain(..).collect();
    peers_vec.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
    *peers = peers_vec.into();

    selected_peer_id.map_or_else(
        || current_selection.min(peers.len().saturating_sub(1)),
        |sel_id| {
            peers
                .iter()
                .position(|p| p.peer_id == sel_id)
                .unwrap_or(0)
                .min(peers.len().saturating_sub(1))
        },
    )
}

/// Insert or update peer last seen time
pub fn upsert_peer_last_seen(
    peers: &mut VecDeque<PeerRecord>,
    current_selection: usize,
    peer_id: &str,
    seen_at: &str,
) -> usize {
    if let Some(p) = peers.iter_mut().find(|p| p.peer_id == peer_id) {
        p.last_seen = seen_at.to_string();
    } else {
        peers.push_back(PeerRecord {
            peer_id: peer_id.to_string(),
            first_seen: seen_at.to_string(),
            last_seen: seen_at.to_string(),
        });
    }
    sort_peers_by_last_seen(peers, current_selection)
}

// ============================================
// Scroll handler pure functions
// ============================================

/// Default page size for scrolling
pub const PAGE_SIZE: usize = 8;

/// Default wheel scroll lines
pub const WHEEL_SCROLL_LINES: usize = 3;

/// Disables auto-scroll and sets offset to max if auto-scroll was enabled
pub const fn disable_auto_scroll_to_max(
    auto_scroll: &mut bool,
    scroll_offset: &mut usize,
    max_offset: usize,
) {
    if *auto_scroll {
        *auto_scroll = false;
        *scroll_offset = max_offset;
    }
}

/// Scroll up by one line or page
pub const fn scroll_up_lines(scroll_offset: &mut usize, lines: usize) {
    *scroll_offset = scroll_offset.saturating_sub(lines);
}

/// Scroll down to target, enabling auto-scroll if reaching max
pub const fn scroll_down_lines(
    scroll_offset: &mut usize,
    auto_scroll: &mut bool,
    lines: usize,
    max_offset: usize,
) {
    let candidate = scroll_offset.saturating_add(lines);
    *scroll_offset = if candidate < max_offset {
        candidate
    } else {
        max_offset
    };
    if *scroll_offset >= max_offset {
        *auto_scroll = true;
    }
}

/// Convert crossterm `KeyCode` to scroll action string
#[must_use]
pub const fn key_code_to_scroll_action(
    key_code: crossterm::event::KeyCode,
) -> Option<&'static str> {
    match key_code {
        crossterm::event::KeyCode::Up => Some("Up"),
        crossterm::event::KeyCode::Down => Some("Down"),
        crossterm::event::KeyCode::PageUp => Some("PageUp"),
        crossterm::event::KeyCode::PageDown => Some("PageDown"),
        crossterm::event::KeyCode::Home => Some("Home"),
        crossterm::event::KeyCode::End => Some("End"),
        _ => None,
    }
}

/// Handle scroll key for a section - returns new (`scroll_offset`, `auto_scroll`)
#[must_use]
pub fn handle_scroll_key_for_section(
    key_code: &str,
    scroll_offset: usize,
    auto_scroll: bool,
    max_offset: usize,
) -> (usize, bool) {
    let mut new_offset = scroll_offset;
    let mut new_auto = auto_scroll;

    match key_code {
        "Up" => {
            disable_auto_scroll_to_max(&mut new_auto, &mut new_offset, max_offset);
            scroll_up_lines(&mut new_offset, 1);
        }
        "Down" => {
            disable_auto_scroll_to_max(&mut new_auto, &mut new_offset, max_offset);
            scroll_down_lines(&mut new_offset, &mut new_auto, 1, max_offset);
        }
        "PageUp" => {
            disable_auto_scroll_to_max(&mut new_auto, &mut new_offset, max_offset);
            scroll_up_lines(&mut new_offset, PAGE_SIZE);
        }
        "PageDown" => {
            disable_auto_scroll_to_max(&mut new_auto, &mut new_offset, max_offset);
            scroll_down_lines(&mut new_offset, &mut new_auto, PAGE_SIZE, max_offset);
        }
        "Home" => {
            new_auto = false;
            new_offset = 0;
        }
        "End" => {
            new_auto = true;
            new_offset = max_offset;
        }
        _ => {}
    }
    (new_offset, new_auto)
}

/// Rename sender labels in a DM transcript when a nickname changes.
///
/// Replaces all occurrences of `[old_nick] ` with `[new_nick] ` so the
/// conversation history stays consistent after a nickname update.
pub fn relabel_dm_transcript(
    messages: &mut std::collections::VecDeque<String>,
    old_nick: &str,
    new_nick: &str,
) {
    let from = format!("[{old_nick}] ");
    let to = format!("[{new_nick}] ");
    for line in messages.iter_mut() {
        if line.contains(&from) {
            *line = line.replace(&from, &to);
        }
    }
}

mod contacts_table;
pub use contacts_table::*;

#[cfg(test)]
#[path = "../tests/unit/unit_tui_helpers.rs"]
mod tests;
