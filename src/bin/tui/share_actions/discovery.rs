//! Share-actions submodule: discovery.

use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// `j`/`k` move the discovered-offer cursor. They are the only unclaimed
/// navigation keys on the Shares tab: bare arrows already own the share list
/// and the peer target, while the Ctrl variants own grants and manifest files.
pub fn handle_share_discovery_cursor_key(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    tab: &p2p_app::tui_tabs::TabContent,
    s: &mut super::super::state::AppState,
) -> bool {
    use crossterm::event::KeyCode;
    use p2p_app::tui_tabs::TabContent;

    if is_ctrl || s.is_modal_editor() || !matches!(tab, TabContent::Shares) {
        return false;
    }
    let delta = match key_event.code {
        KeyCode::Char('k') => -1,
        KeyCode::Char('j') => 1,
        _ => return false,
    };
    s.move_share_discovery_selection(delta);
    true
}

/// `f` asks the selected peer to list shares it is willing to serve. `Enter`
/// accepts the highlighted offer through the canonical Rust store, creating a
/// local stub; the advertised owner stays unverified until a manifest arrives.
pub fn handle_share_discovery_action_key(
    key_event: &crossterm::event::KeyEvent,
    is_ctrl: bool,
    tab: &p2p_app::tui_tabs::TabContent,
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    use crossterm::event::{KeyCode, KeyModifiers};
    use p2p_app::tui_tabs::TabContent;

    if is_ctrl || s.is_modal_editor() || !matches!(tab, TabContent::Shares) {
        return false;
    }
    match key_event.code {
        KeyCode::Char('f') => {
            discover_peer_shares(s, swarm_cmd_tx);
            true
        }
        KeyCode::Enter if !key_event.modifiers.contains(KeyModifiers::SHIFT) => {
            accept_discovered_share(s);
            true
        }
        _ => false,
    }
}

/// Queue `ListShares` for the canonical connected-peer target.
pub fn discover_peer_shares(
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let Some(peer_id) = s.selected_share_device_id() else {
        s.popup = Some(p2p_app::fmt::share_discovery_no_peer_notice().to_string());
        return;
    };
    match swarm_cmd_tx.try_send(SwarmCommand::ListShares {
        peer_id: peer_id.clone(),
    }) {
        Ok(()) => {
            s.share_event_notice = Some(p2p_app::fmt::share_discovery_requested_notice(&peer_id));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_discovery_request_failed_notice(
                &error.to_string(),
            ));
        }
    }
}

/// Materialise the highlighted remote offer. Rust validates the name and id and
/// refuses to let an untrusted owner claim rewrite a share we already own or
/// have bound to a folder.
pub fn accept_discovered_share(s: &mut super::super::state::AppState) {
    let Some(discovered) = s.selected_discovered_share().cloned() else {
        s.popup = Some(p2p_app::fmt::no_discovered_share_selected_notice().to_string());
        return;
    };
    match p2p_app::shares::accept_offer(&discovered.offer, None) {
        Ok(share) => {
            s.remove_discovered_share(&discovered.peer_id, &discovered.offer.share_id);
            s.reload_shares();
            let position = s
                .shares
                .iter()
                .position(|row| row.share_id == share.share_id)
                .unwrap_or(s.share_selection);
            s.select_share(position);
            s.share_event_notice = Some(p2p_app::fmt::share_discovered_added_notice(
                &share.name,
                &discovered.peer_id,
            ));
            p2plog_debug(format!("Accepted share offer: {}", share.share_id));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_discovered_add_failed_notice(
                &error.to_string(),
            ));
        }
    }
}
