//! Message-search keyboard actions, split out of `input_processor`: the
//! `Ctrl+F` chord that opens the query box on chat tabs, and the result
//! overlay's cursor/jump/close keys. Policy (the query state machine, the
//! canonical SQL, the selection anchor) lives in `p2p_app` and
//! `state::message_search`; this is key mapping only.

use crossterm::event::{KeyCode, KeyEvent};
use p2p_app::p2plog_debug;
use p2p_app::tui_tabs::TabContent;

use super::scroll_handlers::reveal_message_selection;
use super::state::AppState;

/// Combined entry point for both message-search key phases, so the dispatcher
/// stays a single call: the `Ctrl+F` chord that opens the query box, then (once
/// results are shown) the overlay's navigation keys.
pub(super) fn handle_message_search_keys(
    key_event: &KeyEvent,
    is_ctrl: bool,
    tab: &TabContent,
    s: &mut AppState,
) -> bool {
    if handle_chat_search_chord(key_event, is_ctrl, tab, s) {
        return true;
    }
    handle_message_search_key(key_event, tab, s)
}

/// `Ctrl+F` opens the message-search query box on the chat tabs.
///
/// The Info tab owns its own `Ctrl+F` (a signed friend invite to the last
/// looked-up peer), so this chord is chat-tab-only and never fires there.
/// Modal editors keep their keyboard; a results overlay is replaced by the
/// new query.
pub(super) fn handle_chat_search_chord(
    key_event: &KeyEvent,
    is_ctrl: bool,
    tab: &TabContent,
    s: &mut AppState,
) -> bool {
    if !is_ctrl
        || s.is_modal_editor()
        || s.is_searching_contacts()
        || !matches!(
            tab,
            TabContent::Chat | TabContent::Direct(_) | TabContent::GroupChat(_)
        )
        || !matches!(key_event.code, KeyCode::Char('f' | 'F'))
    {
        return false;
    }
    s.begin_message_search();
    p2plog_debug("Opened message search".to_string());
    true
}

/// Keys for the message-search results overlay: `j`/`k` and the bare arrows
/// move the highlight, Enter jumps the transcript to the hit, Esc closes it
/// (handled by the generic Esc unwinder) and any other key closes the overlay
/// and falls through to the composer.
///
/// Returns `true` when the key was consumed.
pub(super) fn handle_message_search_key(
    key_event: &KeyEvent,
    tab: &TabContent,
    s: &mut AppState,
) -> bool {
    if s.is_modal_editor() || s.message_search.is_none() {
        return false;
    }
    let delta = match key_event.code {
        KeyCode::Up | KeyCode::Char('k') => -1,
        KeyCode::Down | KeyCode::Char('j') => 1,
        KeyCode::Enter => {
            if s.jump_to_message_search_hit(tab) {
                reveal_message_selection(s, tab);
                s.close_message_search();
                p2plog_debug("Jumped to message search hit".to_string());
            } else {
                s.close_message_search();
                p2plog_debug("Message search hit had no jump target".to_string());
            }
            return true;
        }
        // Any other key (Esc included — the global Esc unwinder closes the
        // overlay before dispatch ever gets here) dismisses the overlay so the
        // composer keeps working; returning `false` lets the same event flow
        // into the editor.
        _ => {
            s.close_message_search();
            return false;
        }
    };
    let moved = s.move_message_search_cursor(delta);
    if !moved {
        // Clamped at the edge: still consume the key — an arrow here must not
        // scroll the transcript behind the overlay.
        return true;
    }
    p2plog_debug("Moved message search cursor".to_string());
    true
}

#[cfg(test)]
#[path = "../../../tests/unit/unit_bin_tui_search_actions.rs"]
mod tests;
