//! Message actions split out of `input_processor`: the local-only delete and
//! edit prompts, attachment/location opening and the reaction commit path.
//!
//! Persistence stays in the canonical `p2p_app` modules; these helpers only
//! translate a key press into a prompt, then apply the confirmed action to the
//! store and the in-memory transcript queues.

use super::state::SharedState;
use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// `Delete` arms the local-only deletion prompt for the targeted sent message
/// in the active chat. With an explicit cursor only that row qualifies; with
/// none we keep the historical newest-sent fallback. Incoming rows and live
/// events have no DB id, so they are skipped with an explanatory popup.
pub(super) fn arm_delete_prompt(
    s: &mut super::state::AppState,
    tab: &p2p_app::tui_tabs::TabContent,
) {
    use p2p_app::tui_tabs::TabContent;

    let Some((id, preview)) = s.target_sent_message(tab) else {
        s.popup = Some("No sent message to delete in this conversation".to_string());
        return;
    };
    let is_group = matches!(tab, TabContent::GroupChat(_));
    s.begin_delete_message(id, is_group, preview, tab.clone());
    p2plog_debug(format!("Delete confirmation armed for message {id}"));
}

/// Apply a confirmed local deletion: tombstone the DB row via the shared API,
/// then drop the matching line from the conversation's aligned queues. Nothing
/// is sent over the swarm — other peers keep their copy (US-005).
pub(super) async fn confirm_delete_message(state: &SharedState) {
    let prompt = {
        let s = state.lock().await;
        s.delete_message_prompt.clone()
    };
    let Some(prompt) = prompt else {
        return;
    };
    match p2p_app::api::delete_message(prompt.message_id, prompt.is_group) {
        Ok(()) => {
            let mut s = state.lock().await;
            if s.delete_message_prompt
                .as_ref()
                .is_some_and(|active| active.message_id == prompt.message_id)
            {
                s.delete_message_prompt = None;
            }
            if s.remove_deleted_message(&prompt) {
                p2plog_debug(format!("Deleted message {} locally", prompt.message_id));
            } else {
                // The row vanished from the in-memory queues (e.g. a reload
                // happened while the popup was open); the DB tombstone still
                // applies, so tell the user why nothing was removed on screen.
                s.popup = Some("Message deleted, but its line is no longer loaded".to_string());
            }
        }
        Err(e) => {
            p2plog_debug(format!(
                "Failed to delete message {}: {e}",
                prompt.message_id
            ));
            let mut s = state.lock().await;
            s.popup = Some(format!("Could not delete message: {e}"));
        }
    }
}

/// `Ctrl+E` opens the local-edit editor on the targeted sent message in the
/// active chat. With an explicit cursor only that row qualifies; with none we
/// keep the historical newest-sent fallback. Incoming rows and live events
/// have no DB id, so they are skipped with an explanatory popup. The pre-fill
/// is the persisted body, never the rendered transcript line, so file chips,
/// quote headers and the edit marker cannot leak into the stored text.
pub(super) fn arm_edit_prompt(s: &mut super::state::AppState, tab: &p2p_app::tui_tabs::TabContent) {
    use p2p_app::tui_tabs::TabContent;

    let Some((id, fallback)) = s.target_sent_message_raw(tab) else {
        s.popup = Some("No sent message to edit in this conversation".to_string());
        return;
    };
    let is_group = matches!(tab, TabContent::GroupChat(_));
    let original = if is_group {
        p2p_app::groups::group_message_body(id)
    } else {
        p2p_app::messages::message_body(id)
    }
    .ok()
    .flatten()
    .unwrap_or(fallback);
    s.begin_edit_message(id, is_group, original, tab.clone());
    p2plog_debug(format!("Local edit opened for message {id}"));
}

/// Open a local path or a validated URL with the platform's default handler.
///
/// The target is passed as a single argument — never through a shell — and the
/// opener is spawned detached: the input task must not block until the user
/// closes their viewer or browser. Linux uses `xdg-open`, macOS `open`, and
/// Windows the `start` builtin via `cmd`. Both `Ctrl+O` (attachments) and
/// `Ctrl+G` (canonical map URLs from location messages) share this seam.
fn open_external_target(target: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("cmd")
        .args(["/C", "start", "", target])
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let spawned = std::process::Command::new("xdg-open").arg(target).spawn();
    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("open").arg(target).spawn();
    spawned
        .map(|_| ())
        .map_err(|e| format!("Could not open '{target}': {e}"))
}

/// Resolve and launch the targeted downloaded attachment in `tab`, surfacing a
/// popup when there is nothing to open or the platform opener cannot start.
pub(super) fn open_target_attachment(
    s: &mut super::state::AppState,
    tab: &p2p_app::tui_tabs::TabContent,
) {
    let Some(path) = s.target_attachment_path(tab) else {
        s.popup = Some("No downloaded attachment in this conversation".to_string());
        return;
    };
    if let Err(err) = open_external_target(&path) {
        s.popup = Some(err);
    }
}

/// Open the canonical OSM map URL of a location message, matching Flutter's
/// tappable "Open map" link. Rust builds the URL from the validated body, so
/// no URL from chat text is ever handed to the platform opener.
pub(super) fn open_target_location(
    s: &mut super::state::AppState,
    tab: &p2p_app::tui_tabs::TabContent,
) {
    let Some(url) = s.target_location_url(tab) else {
        s.popup = Some("No location message to open in this conversation".to_string());
        return;
    };
    if let Err(err) = open_external_target(&url) {
        s.popup = Some(err);
    }
}

/// Apply a confirmed local edit: replace the DB body through the shared API,
/// then refresh the matching in-memory line with the canonical edit marker.
/// Nothing is sent over the swarm — peers keep the original body (US-005).
pub(super) fn confirm_edit_message(s: &mut super::state::AppState) {
    let Some(prompt) = s.editing_message.clone() else {
        return;
    };
    let content = s
        .chat_input
        .lines()
        .first()
        .map_or_else(String::new, std::string::ToString::to_string)
        .trim()
        .to_string();
    if content.is_empty() {
        s.popup = Some(p2p_app::fmt::message_body_empty_notice().to_string());
        return;
    }
    match p2p_app::api::edit_message(prompt.message_id, prompt.is_group, &content) {
        Ok(()) => {
            let applied = s.replace_edited_message(&prompt, &content);
            s.editing_message = None;
            s.input_mode = p2p_app::InputMode::Chat;
            s.chat_input = super::TextArea::default();
            s.popup = None;
            if !applied {
                s.popup = Some("Message edited, but its line is no longer loaded".to_string());
            }
            p2plog_debug(format!("Edited message {} locally", prompt.message_id));
        }
        Err(e) => {
            s.popup = Some(p2p_app::fmt::message_edit_failed_notice(&e.to_string()));
        }
    }
}

/// Apply one reaction token to the prompt's message. Both the typed custom
/// token and the quick palette go through this single commit path, so
/// validation, persistence, fan-out and chip refresh cannot drift. The local
/// change is applied before the signal is queued, so chips refresh even when
/// the node is offline; a failed queue only delays peer sync.
async fn commit_reaction(
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    raw: &str,
) {
    let Some(prompt) = s.adding_reaction.clone() else {
        return;
    };
    let emoji = match p2p_app::reactions::validate_emoji(raw) {
        Ok(emoji) => emoji,
        Err(e) => {
            s.popup = Some(format!("Invalid reaction: {e}"));
            return;
        }
    };
    let Some(actor) = p2p_app::peers::local_peer_id_string() else {
        s.popup = Some("Local peer id is not available".to_string());
        return;
    };
    // Recipients come from the message's scope, never from the emoji itself.
    let recipients = p2p_app::reactions::recipients_for_message(&prompt.msg_id);
    let remove = match p2p_app::reactions::has_reaction(&prompt.msg_id, &actor, &emoji) {
        Ok(remove) => remove,
        Err(e) => {
            s.popup = Some(format!("Could not read reactions: {e}"));
            return;
        }
    };
    if let Err(e) = p2p_app::reactions::apply(&prompt.msg_id, &actor, &emoji, remove) {
        s.popup = Some(format!("Could not save reaction: {e}"));
        return;
    }
    let action = if remove { "Removed" } else { "Added" };
    s.popup = None;
    if !recipients.is_empty() {
        let _ = swarm_cmd_tx
            .send(SwarmCommand::SendReaction {
                peer_ids: recipients,
                signal: Box::new(p2p_app::behavior::ReactionSignal::new(
                    prompt.msg_id.clone(),
                    emoji.clone(),
                    actor,
                    remove,
                )),
            })
            .await;
    }
    match p2p_app::reactions::summaries_for(&prompt.msg_id) {
        Ok(summaries) => {
            s.reactions.insert(prompt.msg_id.clone(), summaries);
        }
        Err(e) => {
            s.popup = Some(format!("Reaction saved, but chips could not refresh: {e}"));
        }
    }
    s.adding_reaction = None;
    s.input_mode = p2p_app::InputMode::Chat;
    s.chat_input = super::TextArea::default();
    p2plog_debug(format!("{action} reaction {emoji} on {}", prompt.msg_id));
}

/// Apply the emoji typed in the shared editor as a reaction on the targeted
/// message (newest if none selected) of the active chat (US-008).
pub(super) async fn confirm_reaction(
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let raw = s.chat_input.lines().join("\n");
    commit_reaction(s, swarm_cmd_tx, &raw).await;
}

/// Apply one of the canonical quick-reaction tokens while the reaction editor
/// owns input. Returns `true` only when a plain `1`–`6` key was consumed, so
/// ordinary chat characters and every modifier chord keep their normal paths.
pub(super) async fn handle_quick_reaction_key(
    key_event: &crossterm::event::KeyEvent,
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    if !s.is_adding_reaction() || !key_event.modifiers.is_empty() {
        return false;
    }
    let index = match key_event.code {
        crossterm::event::KeyCode::Char('1') => 0,
        crossterm::event::KeyCode::Char('2') => 1,
        crossterm::event::KeyCode::Char('3') => 2,
        crossterm::event::KeyCode::Char('4') => 3,
        crossterm::event::KeyCode::Char('5') => 4,
        crossterm::event::KeyCode::Char('6') => 5,
        _ => return false,
    };
    let Some(token) = p2p_app::reactions::quick_reaction(index) else {
        return false;
    };
    commit_reaction(s, swarm_cmd_tx, token).await;
    true
}
