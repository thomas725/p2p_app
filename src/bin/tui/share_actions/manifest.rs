//! Share-actions submodule: manifest.

use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// `Ctrl+Left`/`Ctrl+Right` moves the manifest-file cursor. Bare Left/Right keep
/// owning the network-peer cursor, matching the share/grant cursor split.
pub fn handle_share_manifest_cursor_key(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    tab: &p2p_app::tui_tabs::TabContent,
    s: &mut super::super::state::AppState,
) -> bool {
    use crossterm::event::KeyCode;
    use p2p_app::tui_tabs::TabContent;

    if !is_ctrl || s.is_modal_editor() || !matches!(tab, TabContent::Shares) {
        return false;
    }
    let delta = match key_event.code {
        KeyCode::Left => -1,
        KeyCode::Right => 1,
        _ => return false,
    };
    s.move_share_manifest_selection(delta);
    true
}

/// `d` marks the highlighted manifest file for deletion; `Ctrl+D` publishes the
/// marked set as a Rust-built revision. Both are inert while a modal editor owns
/// the keyboard.
pub fn handle_share_manifest_action_key(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    tab: &p2p_app::tui_tabs::TabContent,
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    use crossterm::event::KeyCode;
    use p2p_app::tui_tabs::TabContent;

    if s.is_modal_editor() || !matches!(tab, TabContent::Shares) {
        return false;
    }
    match (key_event.code, is_ctrl) {
        (KeyCode::Char('d'), false) => {
            s.toggle_share_manifest_deletion();
            true
        }
        (KeyCode::Char('d'), true) => {
            publish_share_deletions(s, swarm_cmd_tx);
            true
        }
        _ => false,
    }
}

/// `R` opens the rename editor for the highlighted manifest entry. The share
/// id and old path are frozen in the prompt target; Enter rebuilds the revision
/// in Rust and publishes it to the selected peer.
pub fn arm_share_rename(s: &mut super::super::state::AppState) {
    let Some(share_id) = s
        .shares
        .get(s.share_selection)
        .map(|share| share.share_id.clone())
    else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    let Some(path) = s
        .selected_share_manifest()
        .and_then(|manifest| manifest.entries.get(s.share_manifest_selection))
        .map(|entry| entry.path.clone())
    else {
        s.popup = Some(p2p_app::fmt::share_manifest_file_required_notice().to_string());
        return;
    };
    s.begin_share_rename(share_id, path);
}

/// Commit the rename prompt: Rust rebuilds the next revision from the stored
/// snapshot, then the canonical publish command sends it to the selected peer.
pub fn confirm_share_rename(
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let Some(prompt) = s.share_prompt_target.clone() else {
        return;
    };
    let Some(old_path) = prompt.entry_path.clone() else {
        return;
    };
    let new_path = s.chat_input.lines().join("\n").trim().to_string();
    if new_path.is_empty() {
        s.popup = Some(p2p_app::fmt::share_manifest_new_path_required_notice().to_string());
        return;
    }
    let Some(peer_id) = s.selected_share_device_id() else {
        s.popup = Some(p2p_app::fmt::share_rename_peer_required_notice().to_string());
        return;
    };
    let Some(base_revision) = s
        .shares
        .iter()
        .find(|share| share.share_id == prompt.share_id)
        .map(|share| share.revision)
    else {
        s.popup = Some(p2p_app::fmt::share_no_longer_exists_notice().to_string());
        return;
    };
    let manifest = match p2p_app::shares::manifest_with_renamed_entry(
        &prompt.share_id,
        &old_path,
        &new_path,
    ) {
        Ok(manifest) => manifest,
        Err(error) => {
            s.popup = Some(format!("Could not rename share file: {error}"));
            return;
        }
    };
    match swarm_cmd_tx.try_send(SwarmCommand::PublishShareSnapshot {
        peer_id: peer_id.clone(),
        base_revision,
        manifest: Box::new(manifest),
    }) {
        Ok(()) => {
            s.cancel_share_rename();
            s.share_event_notice = Some(p2p_app::fmt::share_rename_submitted_notice(
                &old_path, &new_path, &peer_id,
            ));
            s.reload_shares();
            select_share_by_id(s, &prompt.share_id);
            s.sync_share_manifest_draft();
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_publish_failed_notice(
                &error.to_string(),
            ));
        }
    }
}

/// Publish the marked manifest deletions as the next revision. The new snapshot
/// is built from the canonical store, while the base revision comes from the
/// cached manifest validated by [`super::super::state::AppState::sync_share_manifest_draft`].
pub fn publish_share_deletions(
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    s.sync_share_manifest_draft();
    if s.share_deleted_paths.is_empty() {
        s.popup = Some(p2p_app::fmt::share_manifest_no_deletions_notice().to_string());
        return;
    }
    let Some(base_revision) = s
        .selected_share_manifest()
        .map(|manifest| manifest.revision)
    else {
        s.popup = Some(p2p_app::fmt::share_manifest_stale_notice().to_string());
        return;
    };
    let Some((share_id, peer_id)) = super::peers::share_action_target(s) else {
        s.popup = Some(p2p_app::fmt::share_and_peer_required_notice().to_string());
        return;
    };
    let paths: Vec<String> = s.share_deleted_paths.iter().cloned().collect();
    let manifest = match p2p_app::shares::manifest_with_deletions(&share_id, &paths) {
        Ok(manifest) => manifest,
        Err(error) => {
            s.popup = Some(format!("Could not build deletion revision: {error}"));
            return;
        }
    };
    // The candidate is rebuilt from the canonical store. If the store moved
    // after this view was loaded, its next revision cannot follow the base we
    // would send: drop the command instead of guaranteeing a rejection.
    if base_revision.checked_add(1) != Some(manifest.revision) {
        s.popup = Some(p2p_app::fmt::share_manifest_changed_notice().to_string());
        return;
    }
    match swarm_cmd_tx.try_send(SwarmCommand::PublishShareSnapshot {
        peer_id: peer_id.clone(),
        base_revision,
        manifest: Box::new(manifest),
    }) {
        Ok(()) => {
            let count = paths.len();
            s.reset_share_manifest_draft();
            s.sync_share_manifest_draft();
            s.share_event_notice = Some(p2p_app::fmt::share_deletion_submitted_notice(
                count, &peer_id,
            ));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_publish_failed_notice(
                &error.to_string(),
            ));
        }
    }
}

/// Snapshot the highlighted share's bound folder into the next canonical
/// manifest revision. A missing binding stays a UI hint instead of guessing a
/// path; all folder walking and blob storage live in Rust.
pub fn snapshot_share_folder(s: &mut super::super::state::AppState) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    let Some(root) = share.local_root.clone() else {
        s.popup = Some(p2p_app::fmt::share_bind_folder_required_notice().to_string());
        return;
    };
    match p2p_app::shares::snapshot_share(&share.share_id, std::path::Path::new(&root)) {
        Ok(manifest) => {
            s.share_event_notice = Some(p2p_app::fmt::share_snapshot_saved_notice(
                &share.name,
                manifest.revision,
            ));
            s.reload_shares();
            select_share_by_id(s, &share.share_id);
            p2plog_debug(format!("Snapshotted share: {}", share.share_id));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_snapshot_failed_notice(
                &error.to_string(),
            ));
        }
    }
}

/// Publish the cached snapshot of the highlighted share to the selected peer.
/// The local revision is accepted by a peer whose copy is one behind, so the
/// base sent on the wire is exactly `manifest.revision - 1`; ACLs and the stale
/// check remain in the receiving Rust peer.
pub fn publish_share_snapshot(
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    let Some(manifest) = share.manifest.clone() else {
        s.popup = Some(p2p_app::fmt::share_snapshot_required_notice().to_string());
        return;
    };
    if !p2p_app::shares::manifest_matches_share(&share) || manifest.revision != share.revision {
        s.popup = Some(p2p_app::fmt::share_snapshot_stale_notice().to_string());
        return;
    }
    let Some(base_revision) = manifest.revision.checked_sub(1) else {
        s.popup = Some(p2p_app::fmt::share_initial_revision_no_previous_notice().to_string());
        return;
    };
    let Some(peer_id) = s.selected_share_device_id() else {
        s.popup = Some(p2p_app::fmt::share_connected_peer_required_notice().to_string());
        return;
    };
    let revision = manifest.revision;
    match swarm_cmd_tx.try_send(SwarmCommand::PublishShareSnapshot {
        peer_id: peer_id.clone(),
        base_revision,
        manifest: Box::new(manifest),
    }) {
        Ok(()) => {
            s.share_event_notice = Some(p2p_app::fmt::share_snapshot_submitted_notice(
                revision, &peer_id,
            ));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_publish_failed_notice(
                &error.to_string(),
            ));
        }
    }
}

/// Re-highlight `share_id` after an action reloads the store. The fallback keeps
/// the previous cursor when the share vanished (for example, a peer removed it).
pub fn select_share_by_id(s: &mut super::super::state::AppState, share_id: &str) {
    let fallback = s.share_selection;
    let position = s
        .shares
        .iter()
        .position(|row| row.share_id == share_id)
        .unwrap_or(fallback);
    s.select_share(position);
}
