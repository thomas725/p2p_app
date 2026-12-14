//! Groups-tab actions split out of `input_processor`: creating/joining a public
//! group and arming the leave confirmation.
//!
//! Validation and persistence stay in `p2p_app::groups`; this only carries the
//! prompt text and opens the resulting chat tab.

use super::state::AppState;
use p2p_app::{InputMode, SwarmCommand, p2plog_debug, p2plog_error};
use tokio::sync::mpsc;

/// Creates or joins a public group by name: persists it, subscribes to its
/// topic, and opens its chat tab.
pub(super) async fn create_or_join_group(
    state: &mut AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    name: &str,
) {
    match p2p_app::groups::create_public_group(name.trim()) {
        Ok(group) => {
            let group_id = group.group_id.clone();
            let display_name = group.display_name.clone();
            let subscribe_ok = swarm_cmd_tx
                .send(SwarmCommand::SubscribeGroup {
                    group_id: group_id.clone(),
                })
                .await
                .is_ok();
            state.reload_group_summaries();
            state.group_selection = state
                .group_summaries
                .iter()
                .position(|g| g.group.group_id == group_id)
                .unwrap_or(0);
            super::click_handlers::open_group_chat(state, &group_id, &display_name);
            state.input_mode = InputMode::Chat;
            state.chat_input = super::TextArea::default();
            state.popup = if subscribe_ok {
                None
            } else {
                p2plog_error(format!(
                    "Failed to subscribe to created/joined group {group_id}"
                ));
                Some("Failed to subscribe group (node not running)".to_string())
            };
            p2plog_debug(format!("Created/joined group: {display_name} ({group_id})"));
        }
        // Rust is the single validation choke point for group names. Keep the
        // prompt open with a hint on bad input (same UX as nickname errors), so
        // the caller can correct the name instead of losing it.
        Err(e) => {
            let notice = p2p_app::fmt::group_create_failed_notice(&e.to_string());
            p2plog_error(notice.clone());
            state.popup = Some(notice);
        }
    }
}

/// Groups-tab keys: `g` opens the create/join prompt, `d` arms the leave
/// confirmation for the selected group (`y`/Enter confirms). Both are no-ops
/// while a text-input mode is active, which the caller guards.
pub(super) fn handle_groups_key(c: char, s: &mut AppState) {
    match c {
        'g' => {
            s.input_mode = InputMode::CreatingGroup;
            s.chat_input = super::TextArea::default();
            p2plog_debug("Started group create/join".to_string());
        }
        'd' => {
            if let Some(group) = s.group_summaries.get(s.group_selection) {
                let group_id = group.group.group_id.clone();
                let display_name = group.group.display_name.clone();
                s.begin_group_leave(group_id, display_name);
                p2plog_debug("Leave group confirmation armed".to_string());
            }
        }
        _ => {}
    }
}
