// TUI message-search key-mapping tests: the Ctrl+F chord and the result
// overlay's navigation keys.

use super::*;
use crate::tui::state::{MessageSearchHit, MessageSearchState, MessageSelection};
use crate::tui::test_helpers::test_app_state;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use p2p_app::tui_tabs::TabContent;

fn key(code: KeyCode, ctrl: bool) -> KeyEvent {
    KeyEvent::new(
        code,
        if ctrl {
            KeyModifiers::CONTROL
        } else {
            KeyModifiers::NONE
        },
    )
}

fn overlay() -> MessageSearchState {
    MessageSearchState {
        query: "q".to_string(),
        hits: (0..3)
            .map(|i| MessageSearchHit {
                anchor: Some(MessageSelection::WireId(format!("hit-{i}"))),
                line: format!("row {i}"),
            })
            .collect(),
        cursor: 2,
    }
}

#[test]
fn ctrl_f_opens_the_query_box_on_chat_tabs_only() {
    let mut state = test_app_state();
    assert!(handle_chat_search_chord(
        &key(KeyCode::Char('f'), true),
        true,
        &TabContent::Chat,
        &mut state
    ));
    assert!(state.is_searching_messages());

    // Not on non-chat tabs, not without the modifier, not over a modal editor.
    let mut state = test_app_state();
    assert!(!handle_chat_search_chord(
        &key(KeyCode::Char('f'), true),
        true,
        &TabContent::Contacts,
        &mut state
    ));
    assert!(!handle_chat_search_chord(
        &key(KeyCode::Char('f'), false),
        false,
        &TabContent::Chat,
        &mut state
    ));
    state.begin_message_search();
    assert!(
        !handle_chat_search_chord(
            &key(KeyCode::Char('f'), true),
            true,
            &TabContent::Chat,
            &mut state
        ),
        "a modal editor keeps the keyboard"
    );
}

#[test]
fn overlay_arrows_and_jk_move_the_highlight() {
    let mut state = test_app_state();
    state.message_search = Some(overlay());
    assert!(handle_message_search_key(
        &key(KeyCode::Char('k'), false),
        &TabContent::Chat,
        &mut state
    ));
    assert_eq!(state.message_search.as_ref().unwrap().cursor, 1);
    assert!(handle_message_search_key(
        &key(KeyCode::Down, false),
        &TabContent::Chat,
        &mut state
    ));
    assert_eq!(state.message_search.as_ref().unwrap().cursor, 2);
    // Clamped at the bottom edge: consumed so the transcript never scrolls
    // behind the overlay.
    assert!(handle_message_search_key(
        &key(KeyCode::Down, false),
        &TabContent::Chat,
        &mut state
    ));
    assert_eq!(state.message_search.as_ref().unwrap().cursor, 2);
}

#[test]
fn overlay_enter_jumps_and_closes() {
    let mut state = test_app_state();
    state.message_search = Some(overlay());
    // A wire-id anchor that is not in the loaded transcript still records the
    // selection; the reveal is a no-op when it cannot resolve.
    assert!(handle_message_search_key(
        &key(KeyCode::Enter, false),
        &TabContent::Chat,
        &mut state
    ));
    assert!(state.message_search.is_none(), "jump closes the overlay");
    assert_eq!(
        state.message_selection.get("chat"),
        Some(&MessageSelection::WireId("hit-2".to_string()))
    );
}

#[test]
fn overlay_other_keys_close_it_and_fall_through() {
    let mut state = test_app_state();
    state.message_search = Some(overlay());
    // A composer character dismisses the overlay and returns false so the
    // same event continues into the text editor.
    assert!(!handle_message_search_key(
        &key(KeyCode::Char('x'), false),
        &TabContent::Chat,
        &mut state
    ));
    assert!(state.message_search.is_none());
}

#[test]
fn no_overlay_means_no_interception() {
    let mut state = test_app_state();
    assert!(!handle_message_search_key(
        &key(KeyCode::Char('j'), false),
        &TabContent::Chat,
        &mut state
    ));
}
