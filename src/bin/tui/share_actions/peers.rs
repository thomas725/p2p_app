//! Share-actions submodule: peers.

use p2p_app::SwarmCommand;
use tokio::sync::mpsc;

/// Left/Right move the Shares network-peer cursor. Modal editors own every key,
/// so grant/nickname prompts never move the target underneath the user.
pub fn handle_share_device_selection_key(
    key_event: &crossterm::event::KeyEvent,
    s: &mut super::super::state::AppState,
    tab: &p2p_app::tui_tabs::TabContent,
) -> bool {
    use crossterm::event::KeyCode;
    use p2p_app::tui_tabs::TabContent;

    if s.is_modal_editor() || !matches!(tab, TabContent::Shares) {
        return false;
    }
    if !matches!(key_event.code, KeyCode::Left | KeyCode::Right) {
        return false;
    }
    s.move_share_device_selection(key_event.code);
    true
}

/// Share id plus canonical connected peer selected for a Shares network action.
pub fn share_action_target(s: &super::super::state::AppState) -> Option<(String, String)> {
    let share_id = s
        .shares
        .get(s.share_selection)
        .map(|share| share.share_id.clone())?;
    let peer_id = s.selected_share_device_id()?;
    Some((share_id, peer_id))
}

/// Ask the selected peer for the highlighted share's current manifest.
pub fn request_share_manifest(
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let Some((share_id, peer_id)) = share_action_target(s) else {
        s.popup = Some(p2p_app::fmt::share_and_peer_required_notice().to_string());
        return;
    };
    match swarm_cmd_tx.try_send(SwarmCommand::RequestShareManifest {
        peer_id: peer_id.clone(),
        share_id,
    }) {
        Ok(()) => {
            s.share_event_notice = Some(p2p_app::fmt::share_manifest_requested_notice(&peer_id));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_manifest_request_failed_notice(
                &error.to_string(),
            ));
        }
    }
}

/// Re-advertise the highlighted share to the selected peer. The offer is built
/// in Rust so no frontend can hand-build or spoof an ownership claim.
pub fn readvertise_share(
    s: &mut super::super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let Some((share_id, peer_id)) = share_action_target(s) else {
        s.popup = Some(p2p_app::fmt::share_and_peer_required_notice().to_string());
        return;
    };
    match p2p_app::shares::offer_for_share(&share_id) {
        Ok(Some(offer)) => {
            match swarm_cmd_tx.try_send(SwarmCommand::SendShareOffer {
                peer_ids: vec![peer_id.clone()],
                offer: Box::new(offer),
            }) {
                Ok(()) => {
                    s.share_event_notice = Some(p2p_app::fmt::share_readvertised_notice(&peer_id));
                }
                Err(error) => {
                    s.popup = Some(p2p_app::fmt::share_readvertise_failed_notice(
                        &error.to_string(),
                    ));
                }
            }
        }
        Ok(None) => {
            s.popup = Some(p2p_app::fmt::share_no_longer_exists_notice().to_string());
            s.reload_shares();
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::share_offer_build_failed_notice(
                &error.to_string(),
            ));
        }
    }
}
