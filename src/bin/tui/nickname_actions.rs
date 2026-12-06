//! Nickname editing actions split out of `input_processor`: the shared
//! nickname editor (own, per-peer and owner-side contact overrides) and the
//! DM transcript relabelling that follows a successful rename.
//!
//! Validation and persistence stay in the canonical `p2p_app` writers; these
//! helpers only read the composer and keep the view state in sync.

use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

pub(super) fn update_dm_transcript_labels(
    state: &mut super::state::AppState,
    peer_id: &str,
    old_nick: &str,
    new_nick: &str,
) {
    let from = format!("[{old_nick}] ");
    let changed = state.dm_messages.get_mut(peer_id).is_some_and(|dm_msgs| {
        let changed = dm_msgs.iter().any(|line| line.contains(&from));
        if changed {
            p2p_app::tui_helpers::relabel_dm_transcript(dm_msgs, old_nick, new_nick);
        }
        changed
    });
    if changed {
        state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Direct(
            peer_id.to_string(),
        ));
    }
}

/// Pure: extract nickname update data from state. Returns None if the new nickname is empty.
pub(super) fn prepare_nickname_update(
    state: &super::state::AppState,
) -> Option<(String, String, Option<String>)> {
    let new_nickname = state.chat_input.lines().join("\n");
    if new_nickname.trim().is_empty() {
        return None;
    }
    let (old_nickname, peer_id) = state.editing_nickname_peer.as_ref().map_or_else(
        || (state.own_nickname.clone(), None),
        |pid| {
            let old = state
                .self_nicknames_for_peers
                .get(pid)
                .cloned()
                .unwrap_or_else(|| state.own_nickname.clone());
            (old, Some(pid.clone()))
        },
    );
    Some((new_nickname, old_nickname, peer_id))
}

/// `n` opens the shared nickname editor: this install's own nickname on the
/// Settings tab, or the local display name of the Peer Info tab's peer (the
/// name only this install shows). A no-op on every other tab.
pub(super) fn handle_nickname_key(
    s: &mut super::state::AppState,
    tab: &p2p_app::tui_tabs::TabContent,
) {
    match tab {
        p2p_app::tui_tabs::TabContent::Settings => {
            s.begin_self_nickname_edit();
            p2plog_debug("Started nickname edit from Settings tab".to_string());
        }
        p2p_app::tui_tabs::TabContent::PeerInfo(peer_id) => {
            s.begin_local_nickname_edit(peer_id.clone());
            p2plog_debug("Started local nickname edit".to_string());
        }
        _ => {}
    }
}

/// Open the owner-side nickname editor for the selected user contact. Unbound
/// devices keep their device-level nickname editor on Peer Info, so a missing
/// user-contact target produces an explanatory popup instead of an unusable
/// prompt.
pub(super) fn arm_contact_nickname_edit(s: &mut super::state::AppState) {
    let Some(target) = s.selected_contact_nickname_target() else {
        s.popup = Some("Nickname: select a user contact first".to_string());
        return;
    };
    let label = target.display_name.clone();
    s.begin_contact_nickname_edit(target);
    p2plog_debug(format!("Started contact nickname edit for {label}"));
}

/// Commit an owner-side contact nickname through the canonical Rust writer.
/// Empty input clears the override; invalid input keeps the prompt open with
/// the writer's error so the user can correct it. The roster is rebuilt from
/// the DB after a successful write, never patched in Dart/TUI-local state.
pub(super) fn confirm_contact_nickname_edit(s: &mut super::state::AppState) {
    let Some(prompt) = s.contact_nickname_prompt.clone() else {
        s.cancel_contact_nickname_edit();
        return;
    };
    let entered = s.chat_input.lines().join("\n");
    let trimmed = entered.trim();
    let nickname = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };
    match p2p_app::identity::set_contact_nickname(prompt.contact_user_id, nickname) {
        Ok(()) => {
            s.popup = None;
            s.resort_peers();
            p2plog_debug(format!(
                "Updated owner-side nickname for {}",
                prompt.display_name
            ));
        }
        Err(e) => {
            s.popup = Some(format!("Contact nickname: {e}"));
            return;
        }
    }
    s.cancel_contact_nickname_edit();
}

/// Applies a per-peer *local* nickname edit (the name only this install shows
/// for the peer). Invalid input and persistence failures keep the editor open
/// with a popup, mirroring Flutter's retryable dialog; a successful edit
/// updates the in-memory display maps and re-sorts the Contacts tab so the new
/// name is reflected immediately.
fn handle_local_nickname_submission(state: &mut super::state::AppState, peer_id: &str) {
    let new_nickname = state.chat_input.lines().join("\n");
    let trimmed = new_nickname.trim();
    if trimmed.is_empty() {
        state.cancel_nickname_edit();
        return;
    }
    // The editor is prefilled from this map, so an unchanged submit must not
    // write the same alias again (Flutter's peer dialog pops on `name == initial`).
    if state
        .local_nicknames
        .get(peer_id)
        .is_some_and(|current| current.as_str() == trimmed)
    {
        state.cancel_nickname_edit();
        return;
    }
    if !p2p_app::nickname::validate_nickname(trimmed) {
        state.popup =
            Some("Local nickname: letters, numbers or dashes (max 20 characters)".to_string());
        return;
    }
    match p2p_app::set_peer_local_nickname(peer_id, trimmed) {
        Ok(()) => {
            state
                .local_nicknames
                .insert(peer_id.to_string(), trimmed.to_string());
            state.resort_peers();
            state.popup = None;
            p2plog_debug(format!("Set local nickname for {peer_id}: {trimmed}"));
        }
        Err(e) => {
            state.popup = Some(format!("Failed to set local nickname: {e}"));
            p2plog_debug(format!("Failed to set local nickname: {e}"));
            return;
        }
    }
    state.cancel_nickname_edit();
}

pub(super) async fn handle_nickname_submission(
    state: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    if state.is_editing_local_nickname() {
        if let Some(peer_id) = state.editing_nickname_peer.clone() {
            handle_local_nickname_submission(state, &peer_id);
        } else {
            state.cancel_nickname_edit();
        }
        return;
    }
    let Some((new_nickname, old_nickname, peer_id)) = prepare_nickname_update(state) else {
        state.cancel_nickname_edit();
        return;
    };
    // Validate with the canonical Rust rule every other frontend uses, so the
    // TUI cannot persist a nickname a web/mobile client would reject. Keep the
    // editor open with a hint on bad input (same UX as the local-nickname path).
    let new_nickname = new_nickname.trim().to_string();
    if !p2p_app::nickname::validate_nickname(&new_nickname) {
        state.popup = Some("Nickname: letters, numbers or dashes (max 20 characters)".to_string());
        return;
    }

    if let Some(peer_id) = peer_id {
        state
            .self_nicknames_for_peers
            .insert(peer_id.clone(), new_nickname.clone());
        let _ = p2p_app::set_peer_self_nickname_for_peer(&peer_id, &new_nickname);
        let _ = swarm_cmd_tx
            .send(SwarmCommand::SendDm {
                peer_id: peer_id.clone(),
                content: String::new(),
                nickname: Some(new_nickname.clone()),
                msg_id: None,
                ack_for: None,
                attachment: None,
                reply_to: None,
            })
            .await;
        update_dm_transcript_labels(state, &peer_id, &old_nickname, &new_nickname);
        p2plog_debug(format!("Updated per-peer nickname to: {new_nickname}"));
    } else {
        state.own_nickname.clone_from(&new_nickname);
        let _ = p2p_app::set_self_nickname(&new_nickname);
        for p in &state.peers {
            let peer_id = &p.peer_id;
            if state.self_nicknames_for_peers.contains_key(peer_id) {
                continue;
            }
            let _ = swarm_cmd_tx
                .send(SwarmCommand::SendDm {
                    peer_id: peer_id.clone(),
                    content: String::new(),
                    nickname: Some(new_nickname.clone()),
                    msg_id: None,
                    ack_for: None,
                    attachment: None,
                    reply_to: None,
                })
                .await;
        }
        let peer_ids: Vec<String> = state.dm_messages.keys().cloned().collect();
        for peer_id in peer_ids {
            if state.self_nicknames_for_peers.contains_key(&peer_id) {
                continue;
            }
            update_dm_transcript_labels(state, &peer_id, &old_nickname, &new_nickname);
        }
        p2plog_debug(format!("Updated broadcast nickname to: {new_nickname}"));
    }
    state.popup = None;
    state.cancel_nickname_edit();
}
