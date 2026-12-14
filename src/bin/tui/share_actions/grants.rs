//! Share-actions submodule: grants.

use super::super::state::ShareGrantAction;
use p2p_app::p2plog_debug;

/// `Tab` toggles the canonical mode while the add-grant prompt is open.
///
/// This runs before global navigation: a modal editor normally makes Tab a
/// no-op so a prompt cannot be stranded on another tab, but here Tab is the
/// prompt's own mode selector. Revoke prompts have no mode and keep the
/// standard modal Tab behavior.
pub fn handle_share_grant_prompt_key(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    s: &mut super::super::state::AppState,
) -> bool {
    use crossterm::event::KeyCode;

    let is_add = s
        .share_grant_prompt
        .as_ref()
        .is_some_and(|prompt| matches!(&prompt.action, ShareGrantAction::Add { .. }));
    if is_ctrl || !s.is_editing_share_grant() || !is_add {
        return false;
    }
    if !matches!(key_event.code, KeyCode::Tab | KeyCode::BackTab) {
        return false;
    }
    s.toggle_share_grant_mode();
    true
}

/// `Ctrl+Up`/`Ctrl+Down` moves the grant cursor on the Shares tab. Bare arrows
/// keep owning the share list, matching the message-cursor pattern on chat tabs.
pub fn handle_share_grant_selection_key(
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
        KeyCode::Up => -1,
        KeyCode::Down => 1,
        _ => return false,
    };
    s.move_share_grant_selection(delta);
    true
}

/// Arm the add-grant editor for the highlighted private share.
pub fn arm_add_share_grant(s: &mut super::super::state::AppState) {
    let Some((share_id, kind)) = s
        .shares
        .get(s.share_selection)
        .map(|share| (share.share_id.clone(), share.kind))
    else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    if kind != p2p_app::shares::ShareKind::Private {
        s.popup = Some(p2p_app::fmt::share_grants_private_only_notice().to_string());
        return;
    }
    s.begin_add_share_grant(share_id);
}

/// Arm the revoke-grant editor for the highlighted grant on a private share.
pub fn arm_revoke_share_grant(s: &mut super::super::state::AppState) {
    let Some((share_id, kind)) = s
        .shares
        .get(s.share_selection)
        .map(|share| (share.share_id.clone(), share.kind))
    else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    if kind != p2p_app::shares::ShareKind::Private {
        s.popup = Some(p2p_app::fmt::share_grants_private_only_notice().to_string());
        return;
    }
    let Some(user_id) = s
        .selected_share_grants()
        .get(s.share_grant_selection)
        .map(|grant| grant.user_id.clone())
    else {
        s.popup = Some(p2p_app::fmt::no_share_grant_selected_notice().to_string());
        return;
    };
    s.begin_revoke_share_grant(share_id, user_id);
}

/// Apply a visibility change to the highlighted locally owned share.
///
/// Ownership is checked in Rust before the canonical store write, so the UI
/// cannot reclassify an accepted peer share. The store repeats the check.
pub fn apply_share_visibility(
    s: &mut super::super::state::AppState,
    kind: p2p_app::shares::ShareKind,
    public_write: bool,
) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    let Some(owner) = s.own_user_id.clone() else {
        s.popup = Some(p2p_app::fmt::local_user_not_provisioned_notice().to_string());
        return;
    };
    if share.owner_user_id != owner {
        s.popup = Some(p2p_app::fmt::share_owner_visibility_only_notice().to_string());
        return;
    }
    match p2p_app::shares::set_visibility(&share.share_id, &owner, kind, public_write) {
        Ok(updated) => {
            let notice = format!(
                "Share is {} (writes: {})",
                p2p_app::shares::kind_label(updated.kind),
                if updated.public_write {
                    "allowed"
                } else {
                    "no"
                }
            );
            s.share_event_notice = Some(notice.clone());
            s.reload_shares();
            p2plog_debug(format!("Share visibility: {notice}"));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_visibility_change_failed_notice(
                &error.to_string(),
            ));
        }
    }
}

/// `p` flips private/public; `w` toggles anonymous writes only on public shares.
pub fn toggle_share_visibility(s: &mut super::super::state::AppState) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    let next = if share.kind == p2p_app::shares::ShareKind::Private {
        p2p_app::shares::ShareKind::Public
    } else {
        p2p_app::shares::ShareKind::Private
    };
    let public_write = next == p2p_app::shares::ShareKind::Public && share.public_write;
    apply_share_visibility(s, next, public_write);
}

pub fn toggle_share_public_write(s: &mut super::super::state::AppState) {
    let Some(share) = s.shares.get(s.share_selection).cloned() else {
        s.popup = Some(p2p_app::fmt::no_share_selected_notice().to_string());
        return;
    };
    if share.kind != p2p_app::shares::ShareKind::Public {
        s.popup = Some(p2p_app::fmt::share_public_write_public_only_notice().to_string());
        return;
    }
    apply_share_visibility(s, p2p_app::shares::ShareKind::Public, !share.public_write);
}

/// Commit the active grant editor through the canonical store, then re-read the
/// Shares pane. Any validation or DB failure keeps the editor open with a hint.
pub fn confirm_share_grant(s: &mut super::super::state::AppState) {
    let Some(prompt) = s.share_grant_prompt.clone() else {
        return;
    };
    let (outcome, notice) = match prompt.action {
        ShareGrantAction::Add { mode } => {
            let user_id = s.chat_input.lines().join("\n").trim().to_string();
            if user_id.is_empty() {
                s.popup = Some(p2p_app::fmt::share_grant_user_id_required_notice().to_string());
                return;
            }
            (
                p2p_app::shares::set_grant(&prompt.share_id, &user_id, mode),
                format!("Grant set for {user_id}"),
            )
        }
        // The highlighted grant is the authority for a revoke; the prefilled
        // text is only a confirmation and cannot retarget the write.
        ShareGrantAction::Revoke { user_id } => (
            p2p_app::shares::remove_grant(&prompt.share_id, &user_id),
            format!("Grant revoked for {user_id}"),
        ),
    };
    match outcome {
        Ok(()) => {
            s.cancel_share_grant();
            s.share_event_notice = Some(notice.clone());
            s.reload_shares();
            p2plog_debug(format!("Share grant editor: {notice}"));
        }
        Err(error) => {
            s.popup = Some(format!("Could not update share grant: {error}"));
        }
    }
}
