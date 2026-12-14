//! Single-slot prompt arbitration split out of `input_processor`: the
//! precedence table that decides which armed prompt owns the current key and
//! the handlers that resolve it.
//!
//! Every prompt consumes its own keys (including Esc) so nothing downstream
//! ever sees a stray confirm/cancel. Effects stay in the canonical `p2p_app`
//! modules; this file only carries the prompt across the async state lock.

use super::main_loop::RenderEvent;
use super::message_actions::confirm_delete_message;
use super::peer_trust_actions::{
    accept_device_binding_prompt, decline_device_binding_prompt, respond_friend_request_prompt,
};
use super::share_actions::confirm_share_delete;
use super::state::{AppState, SharedState};
use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// Which single-slot prompt (if any) owns the current key.
#[derive(Clone, Copy)]
enum PromptAction {
    AcceptDeviceBinding,
    DeclineDeviceBinding,
    AcceptFriendRequest,
    DeclineFriendRequest,
    ConfirmGroupLeave,
    CancelGroupLeave,
    ConfirmDelete,
    CancelDelete,
    ConfirmShareDelete,
    CancelShareDelete,
    ConfirmShareSymlinkOverride,
    CancelShareSymlinkOverride,
    NoPrompt,
}

/// Resolve prompt precedence once: device binding > friend request > group
/// leave > message deletion > share deletion.
/// Every prompt owns its keys (including Esc), so nothing below sees them.
const fn prompt_key_action(
    state: &AppState,
    key_event: &crossterm::event::KeyEvent,
) -> PromptAction {
    use crossterm::event::KeyCode;

    let is_confirm = matches!(key_event.code, KeyCode::Char('y' | 'Y') | KeyCode::Enter);
    if state.device_binding_prompt.is_some() {
        return if matches!(key_event.code, KeyCode::Char('a' | 'A')) {
            PromptAction::AcceptDeviceBinding
        } else {
            PromptAction::DeclineDeviceBinding
        };
    }
    if state.friend_request_prompt.is_some() {
        return if matches!(key_event.code, KeyCode::Char('a' | 'A')) {
            PromptAction::AcceptFriendRequest
        } else {
            PromptAction::DeclineFriendRequest
        };
    }
    if state.group_leave_prompt.is_some() {
        return if is_confirm {
            PromptAction::ConfirmGroupLeave
        } else {
            PromptAction::CancelGroupLeave
        };
    }
    if state.delete_message_prompt.is_some() {
        return if is_confirm {
            PromptAction::ConfirmDelete
        } else {
            PromptAction::CancelDelete
        };
    }
    if state.share_delete_prompt.is_some() {
        return if is_confirm {
            PromptAction::ConfirmShareDelete
        } else {
            PromptAction::CancelShareDelete
        };
    }
    if state.share_symlink_override_prompt.is_some() {
        return if is_confirm {
            PromptAction::ConfirmShareSymlinkOverride
        } else {
            PromptAction::CancelShareSymlinkOverride
        };
    }
    PromptAction::NoPrompt
}

/// Give an armed single-slot prompt the current key, returning whether it was
/// consumed.
pub(super) async fn handle_current_prompt(
    state: &SharedState,
    key_event: &crossterm::event::KeyEvent,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    render_tx: &mpsc::Sender<RenderEvent>,
) -> bool {
    let action = {
        let s = state.lock().await;
        prompt_key_action(&s, key_event)
    };
    handle_prompt_action(action, state, swarm_cmd_tx, render_tx).await
}

/// Dispatch a resolved prompt action. `NoPrompt` returns `false` so the caller
/// continues normal key routing; anything else consumes the key and schedules
/// a repaint.
async fn handle_prompt_action(
    action: PromptAction,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    render_tx: &mpsc::Sender<RenderEvent>,
) -> bool {
    match action {
        PromptAction::AcceptDeviceBinding => {
            accept_device_binding_prompt(state, swarm_cmd_tx).await;
        }
        PromptAction::DeclineDeviceBinding => {
            let mut s = state.lock().await;
            decline_device_binding_prompt(&mut s);
        }
        PromptAction::AcceptFriendRequest => {
            respond_friend_request_prompt(state, swarm_cmd_tx, true).await;
        }
        PromptAction::DeclineFriendRequest => {
            respond_friend_request_prompt(state, swarm_cmd_tx, false).await;
        }
        PromptAction::ConfirmGroupLeave => {
            confirm_group_leave(state, swarm_cmd_tx).await;
        }
        PromptAction::CancelGroupLeave => {
            let mut s = state.lock().await;
            if s.cancel_group_leave() {
                p2plog_debug("Cancelled group leave".to_string());
            }
        }
        PromptAction::ConfirmDelete => {
            confirm_delete_message(state).await;
        }
        PromptAction::CancelDelete => {
            let mut s = state.lock().await;
            if s.cancel_delete_message() {
                p2plog_debug("Cancelled message deletion".to_string());
            }
        }
        PromptAction::ConfirmShareDelete => {
            confirm_share_delete(state).await;
        }
        PromptAction::CancelShareDelete => {
            let mut s = state.lock().await;
            if s.cancel_share_delete() {
                p2plog_debug("Cancelled share deletion".to_string());
            }
        }
        PromptAction::ConfirmShareSymlinkOverride => {
            let mut s = state.lock().await;
            if let Some(prompt) = s.share_symlink_override_prompt.take() {
                super::share_actions::confirm_add_share_files_with_override(
                    &mut s,
                    &prompt.share_id,
                    &prompt.source,
                );
            }
        }
        PromptAction::CancelShareSymlinkOverride => {
            let mut s = state.lock().await;
            if s.cancel_share_symlink_override() {
                p2plog_debug("Cancelled share symlink override".to_string());
            }
        }
        PromptAction::NoPrompt => return false,
    }
    let _ = render_tx.send(RenderEvent).await;
    true
}

/// Leaves a group after the user confirms: delete the local rows (messages +
/// membership + the group itself) and unsubscribe from its gossipsub topic,
/// close the group's chat tab, and refresh the list. Local-only by design —
/// public groups have no server-side membership to notify, so other members
/// keep their copy of the history (mirrors Flutter's "Leave group").
async fn confirm_group_leave(state: &SharedState, swarm_cmd_tx: &mpsc::Sender<SwarmCommand>) {
    let prompt = {
        let s = state.lock().await;
        s.group_leave_prompt.clone()
    };
    let Some(prompt) = prompt else {
        return;
    };
    match p2p_app::groups::delete_group(&prompt.group_id) {
        Ok(()) => {
            let _ = swarm_cmd_tx
                .send(SwarmCommand::UnsubscribeGroup {
                    group_id: prompt.group_id.clone(),
                })
                .await;
            let mut s = state.lock().await;
            if s.group_leave_prompt
                .as_ref()
                .is_some_and(|active| active.group_id == prompt.group_id)
            {
                s.group_leave_prompt = None;
            }
            s.apply_group_leave(&prompt.group_id);
            s.popup = Some(p2p_app::fmt::group_left_notice(&prompt.display_name));
            drop(s);
            p2plog_debug(format!(
                "Left group: {} ({})",
                prompt.display_name, prompt.group_id
            ));
        }
        Err(e) => {
            let message = p2p_app::fmt::group_leave_failed_notice(&e.to_string());
            state.lock().await.popup = Some(message.clone());
            p2plog_debug(message);
        }
    }
}
