//! Share-actions submodule: keys.

use p2p_app::SwarmCommand;
use tokio::sync::mpsc;

/// Route the Shares-tab shortcut helpers in precedence order.
///
/// Keeping this pre-dispatch in one helper leaves `handle_key_dispatch` focused
/// on tab-wide routing and preserves modal-editor ownership.
pub fn handle_shares_tab_keys(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    tab: &p2p_app::tui_tabs::TabContent,
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    if super::grants::handle_share_grant_prompt_key(key_event, is_ctrl, s) {
        return true;
    }
    if super::grants::handle_share_grant_selection_key(key_event, is_ctrl, tab, s) {
        return true;
    }
    if super::manifest::handle_share_manifest_cursor_key(key_event, is_ctrl, tab, s) {
        return true;
    }
    if super::manifest::handle_share_manifest_action_key(key_event, is_ctrl, tab, s, swarm_cmd_tx) {
        return true;
    }
    if super::discovery::handle_share_discovery_cursor_key(key_event, is_ctrl, tab, s) {
        return true;
    }
    if super::discovery::handle_share_discovery_action_key(key_event, is_ctrl, tab, s, swarm_cmd_tx)
    {
        return true;
    }
    super::peers::handle_share_device_selection_key(key_event, s, tab)
}

/// Plain (non-modified) shortcuts owned by the Shares tab. Splitting them out
/// keeps the tab dispatcher small without giving any handler a lint allowance.
pub fn handle_shares_tab_shortcut(
    code: crossterm::event::KeyCode,
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    match code {
        crossterm::event::KeyCode::Char('c') => {
            s.begin_create_share();
            true
        }
        crossterm::event::KeyCode::Char('b') => {
            super::creation::arm_bind_share(s);
            true
        }
        // Shift+A keeps the existing `a` add-grant binding distinct.
        crossterm::event::KeyCode::Char('A') => {
            super::creation::arm_add_share_files(s);
            true
        }
        crossterm::event::KeyCode::Char('R') => {
            super::manifest::arm_share_rename(s);
            true
        }
        crossterm::event::KeyCode::Char('s') => {
            super::manifest::snapshot_share_folder(s);
            true
        }
        crossterm::event::KeyCode::Char('u') => {
            super::manifest::publish_share_snapshot(s, swarm_cmd_tx);
            true
        }
        crossterm::event::KeyCode::Char('D') => {
            super::creation::arm_share_delete(s);
            true
        }
        crossterm::event::KeyCode::Char('a') => {
            super::grants::arm_add_share_grant(s);
            true
        }
        crossterm::event::KeyCode::Char('x') => {
            super::grants::arm_revoke_share_grant(s);
            true
        }
        crossterm::event::KeyCode::Char('p') => {
            super::grants::toggle_share_visibility(s);
            true
        }
        crossterm::event::KeyCode::Char('w') => {
            super::grants::toggle_share_public_write(s);
            true
        }
        crossterm::event::KeyCode::Char('m') => {
            super::peers::request_share_manifest(s, swarm_cmd_tx);
            true
        }
        crossterm::event::KeyCode::Char('o') => {
            super::peers::readvertise_share(s, swarm_cmd_tx);
            true
        }
        // Live share events also reload the store, but a manual refresh keeps
        // the view authoritative after an asynchronously delivered change.
        crossterm::event::KeyCode::Char('r') => {
            s.reload_shares();
            true
        }
        crossterm::event::KeyCode::Char('y') => {
            match s.shares.get(s.share_selection) {
                Some(share) => {
                    s.pending_clipboard.push(share.share_id.clone());
                    s.popup = Some("Share ID copied to clipboard.".to_string());
                }
                None => {
                    s.popup = Some("No share selected to copy.".to_string());
                }
            }
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::handle_shares_tab_shortcut;
    use crate::tui::state::AppState;
    use crossterm::event::KeyCode;
    use tokio::sync::mpsc;

    #[test]
    fn y_copies_selected_share_id() {
        let mut s = AppState::default();
        s.shares.push(p2p_app::shares::Share {
            share_id: "share-123".to_string(),
            owner_user_id: "owner".to_string(),
            name: "Docs".to_string(),
            kind: p2p_app::shares::ShareKind::Private,
            public_write: false,
            local_root: None,
            revision: 1,
            manifest: None,
        });
        s.share_selection = 0;
        let (swarm_cmd_tx, _rx) = mpsc::channel(1);

        let handled = handle_shares_tab_shortcut(KeyCode::Char('y'), &mut s, &swarm_cmd_tx);

        assert!(handled);
        assert_eq!(
            s.pending_clipboard.last().map(String::as_str),
            Some("share-123")
        );
        assert_eq!(s.popup.as_deref(), Some("Share ID copied to clipboard."));
    }

    #[test]
    fn y_without_selected_share_shows_notice() {
        let mut s = AppState::default();
        let (swarm_cmd_tx, _rx) = mpsc::channel(1);

        let handled = handle_shares_tab_shortcut(KeyCode::Char('y'), &mut s, &swarm_cmd_tx);

        assert!(handled);
        assert_eq!(s.pending_clipboard, Vec::<String>::new());
        assert_eq!(s.popup.as_deref(), Some("No share selected to copy."));
    }
}
