//! Share-actions submodule: creation.

use super::super::state::SharedState;
use p2p_app::p2plog_debug;

/// Create a private, read-only share from the shared name prompt.
///
/// Name validation and the DB write live in the canonical store, so a rejection
/// keeps the editor open with its text for the next correction key.
pub fn confirm_create_share(s: &mut super::super::state::AppState) {
    let name = s.chat_input.lines().join("\n");
    let Some(owner) = s.own_user_id.clone() else {
        s.popup = Some(p2p_app::fmt::local_user_not_provisioned_notice().to_string());
        return;
    };
    match p2p_app::shares::create_share(
        &name,
        &owner,
        p2p_app::shares::ShareKind::Private,
        false,
        None,
    ) {
        Ok(share) => {
            s.cancel_create_share();
            s.reload_shares();
            let fallback = s.share_selection;
            let position = s
                .shares
                .iter()
                .position(|row| row.share_id == share.share_id)
                .unwrap_or(fallback);
            s.select_share(position);
            s.share_event_notice = Some(p2p_app::fmt::share_created_notice(&share.name));
            p2plog_debug(format!("Created share: {}", share.share_id));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_create_failed_notice(&error.to_string()));
        }
    }
}

/// `D` arms the local-delete confirmation for the highlighted share. Deleting
/// an accepted peer share locally is valid — it removes this device's copy — so
/// ownership is deliberately not checked here. The id and name are captured
/// now; while the prompt is open no key can move the share selection.
pub fn arm_share_delete(s: &mut super::super::state::AppState) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    s.begin_share_delete(share.share_id.clone(), share.name);
    p2plog_debug(format!("Share deletion armed for {}", share.share_id));
}

/// Apply a confirmed local share deletion through the canonical facade. Rust
/// removes the share row, entries and grants in one transaction and leaves the
/// bound folder plus content-addressed blobs untouched; no swarm command is
/// queued, so peers that already accepted the share keep their copy.
pub async fn confirm_share_delete(state: &SharedState) {
    let prompt = {
        let s = state.lock().await;
        s.share_delete_prompt.clone()
    };
    let Some(prompt) = prompt else {
        return;
    };
    match p2p_app::api::delete_share(&prompt.share_id) {
        Ok(()) => {
            let mut s = state.lock().await;
            if s.share_delete_prompt
                .as_ref()
                .is_some_and(|active| active.share_id == prompt.share_id)
            {
                s.share_delete_prompt = None;
            }
            s.reload_shares();
            s.share_event_notice = Some(p2p_app::fmt::share_deleted_notice(&prompt.name));
            drop(s);
            p2plog_debug(format!(
                "Deleted share locally: {} ({})",
                prompt.name, prompt.share_id
            ));
        }
        Err(error) => {
            let mut s = state.lock().await;
            s.popup = Some(p2p_app::fmt::share_delete_failed_notice(&error));
            drop(s);
            p2plog_debug(format!(
                "Failed to delete share {}: {error}",
                prompt.share_id
            ));
        }
    }
}

/// Arm the folder editor for the highlighted share. Binding a peer-owned share
/// as a local mirror is valid, so ownership is deliberately not checked here;
/// Rust validates and canonicalises the folder when the prompt is committed.
pub fn arm_bind_share(s: &mut super::super::state::AppState) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    s.begin_bind_share(share.share_id, share.local_root.as_deref());
}

/// Arm the explicit-file editor for the highlighted share. Adding a file to a
/// peer-owned local mirror is valid, so ownership is deliberately not checked
/// here; Rust validates the source and stores the blob when the prompt commits.
pub fn arm_add_share_files(s: &mut super::super::state::AppState) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    s.begin_add_share_files(share.share_id);
}

/// Commit the active file editor to the share captured when it opened. Rust
/// owns source validation, blob storage, de-duplication and the revision bump;
/// a rejected path keeps the editor open with its text so the operator can
/// correct it without retargeting another share.
pub fn confirm_add_share_files(s: &mut super::super::state::AppState) {
    let Some(prompt) = s.share_prompt_target.clone() else {
        return;
    };
    let source = s.chat_input.lines().join("\n").trim().to_string();
    if source.is_empty() {
        s.popup = Some(p2p_app::fmt::share_add_file_path_required_notice().to_string());
        return;
    }
    confirm_add_share_files_source(s, &prompt.share_id, source, false);
}

pub fn confirm_add_share_files_with_override(
    s: &mut super::super::state::AppState,
    share_id: &str,
    source: &str,
) {
    confirm_add_share_files_source(s, share_id, source.to_string(), true);
}

pub fn confirm_add_share_files_source(
    s: &mut super::super::state::AppState,
    share_id: &str,
    source: String,
    allow_symlinks: bool,
) {
    match p2p_app::shares::add_files_to_share(
        share_id,
        std::slice::from_ref(&source),
        allow_symlinks,
    ) {
        Ok(manifest) => {
            let label = s
                .shares
                .iter()
                .find(|share| share.share_id == share_id)
                .map_or(share_id, |share| share.name.as_str());
            let notice = p2p_app::fmt::share_files_added_notice(
                manifest.entries.len(),
                label,
                manifest.revision,
            );
            s.cancel_add_share_files();
            s.share_event_notice = Some(notice.clone());
            s.reload_shares();
            super::manifest::select_share_by_id(s, share_id);
            p2plog_debug(format!("Share file added: {notice}"));
        }
        Err(error) => {
            let text = error.to_string();
            if !allow_symlinks && p2p_app::shares::is_symlink_rejection(&text) {
                s.begin_share_symlink_override(share_id.to_string(), source);
            } else {
                s.popup = Some(p2p_app::fmt::share_add_files_failed_notice(&text));
            }
        }
    }
}

/// Commit the active folder editor to the share captured when it opened. An
/// empty line clears the binding; a rejected path keeps the editor open with its
/// text so the operator can correct it without retargeting another share.
pub fn confirm_share_binding(s: &mut super::super::state::AppState) {
    let Some(prompt) = s.share_prompt_target.clone() else {
        return;
    };
    let root = s.chat_input.lines().join("\n").trim().to_string();
    let binding = (!root.is_empty()).then_some(root.as_str());
    let notice = if binding.is_some() {
        p2p_app::fmt::share_folder_bound_notice(&prompt.share_id)
    } else {
        p2p_app::fmt::share_folder_cleared_notice(&prompt.share_id)
    };
    match p2p_app::shares::set_local_root(&prompt.share_id, binding) {
        Ok(()) => {
            s.cancel_share_binding();
            s.share_event_notice = Some(notice.clone());
            s.reload_shares();
            super::manifest::select_share_by_id(s, &prompt.share_id);
            p2plog_debug(format!("Share binding: {notice}"));
        }
        Err(error) => {
            let err = error.to_string();
            let popup = if binding.is_some() {
                p2p_app::fmt::share_bind_folder_failed_notice(&err)
            } else {
                p2p_app::fmt::share_clear_folder_failed_notice(&err)
            };
            s.popup = Some(popup);
        }
    }
}
