//! Contacts and Peer Info action keys split out of `input_processor`: the
//! roster search box, the column sorts, the inspect/call/expand/link keys and
//! the Peer Info block toggle.
//!
//! Every effect delegates to a canonical `p2p_app` module or a sibling action
//! module; this file only maps keys on the Contacts/Peer Info tabs.

use super::call_actions::start_call_for_tab;
use super::peer_lookup_actions::{handle_peer_sort_key, open_peer_info_for_active_tab};
use super::state::AppState;
use p2p_app::tui_tabs::TabContent;
use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// Contacts-tab key handling: opening the search box and the column sorts.
///
/// The search box itself is fed by the dispatch's dedicated arms (it owns every
/// printable key while open), so this only has to distinguish "is the search
/// box opening?" from "is this a sort shortcut?".
pub(super) fn handle_contacts_tab_key(
    key_event: crossterm::event::KeyEvent,
    is_ctrl: bool,
    s: &mut AppState,
) {
    if is_ctrl || s.is_modal_editor() {
        return;
    }
    match key_event.code {
        crossterm::event::KeyCode::Char('/') if !s.is_searching_contacts() => {
            s.begin_contact_search();
            p2plog_debug("Searching contacts".to_string());
        }
        crossterm::event::KeyCode::Char(c) if !s.is_searching_contacts() => {
            handle_peer_sort_key(s, c);
        }
        _ => {}
    }
}

/// Feed a key to the Contacts search box while it is open.
///
/// Returns `true` when the key belonged to the box (so the caller's arm can
/// swallow it instead of letting the tab actions or the sort keys see it).
pub(super) fn handle_contacts_search_edit(
    key_event: crossterm::event::KeyEvent,
    s: &mut AppState,
) -> bool {
    if !s.is_searching_contacts() {
        return false;
    }
    match key_event.code {
        crossterm::event::KeyCode::Char(c) => {
            s.chat_input.insert_char(c);
        }
        crossterm::event::KeyCode::Backspace => {
            s.chat_input.delete_char();
        }
        _ => return false,
    }
    sync_contact_search(s);
    true
}

/// Re-derive the Contacts filter from the shared search box.
///
/// The box is the single source of the query: every keystroke of the
/// [`p2p_app::InputMode::SearchingContacts`] mode lands here.
fn sync_contact_search(s: &mut AppState) {
    let query = s.chat_input.lines().join("\n");
    s.set_contact_search(&query);
}

/// The Contacts / Peer Info action keys, all of which must be checked before
/// the search box and the generic sort-key arm.
///
/// Returns `true` when the key was one of them.
pub(super) async fn handle_contacts_action_key(
    key_event: crossterm::event::KeyEvent,
    is_ctrl: bool,
    on_contacts: bool,
    tab: &TabContent,
    s: &mut AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> bool {
    if is_ctrl || s.is_modal_editor() {
        return false;
    }
    match key_event.code {
        crossterm::event::KeyCode::Char('i') if on_contacts => {
            if open_peer_info_for_active_tab(s) {
                p2plog_debug("Opened Peer Info tab".to_string());
            }
            true
        }
        // `e` expands/collapses the selected contact's device rows (no-op on
        // single-device contacts and device rows).
        crossterm::event::KeyCode::Char('e') if on_contacts => {
            s.toggle_expand_selected_contact();
            p2plog_debug("Toggled contact expansion".to_string());
            true
        }
        // `b` mutes/unmutes the peer shown on the Peer Info tab (US-054). The
        // swarm boundary enforces it; this only edits the persisted list.
        crossterm::event::KeyCode::Char('b') if matches!(tab, TabContent::PeerInfo(_)) => {
            toggle_peer_block(tab, s, swarm_cmd_tx);
            true
        }
        // `c` places a call to the selected contact/device or the Peer Info
        // owner.
        crossterm::event::KeyCode::Char('c')
            if on_contacts || matches!(tab, TabContent::PeerInfo(_)) =>
        {
            start_call_for_tab(tab, s, swarm_cmd_tx).await;
            true
        }
        // `d` sends this install's device-binding intro to the selected peer so
        // their account holder can bind us as one of their devices (the "add my
        // second device" direction, mirroring Flutter/web).
        crossterm::event::KeyCode::Char('d')
            if on_contacts || matches!(tab, TabContent::PeerInfo(_)) =>
        {
            send_device_intro_for_tab(tab, s, swarm_cmd_tx);
            true
        }
        _ => false,
    }
}

/// `d` sends our device-binding intro to the peer targeted by `tab`: the
/// selected contact/device on Contacts, or the Peer Info owner. The intro is
/// built from the local identity (no provisioning required) and queued on the
/// device-binding swarm lane. Errors surface in a popup so a failed send is
/// never mistaken for success.
fn send_device_intro_for_tab(
    tab: &TabContent,
    s: &mut AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let Some(peer_id) = (match tab {
        TabContent::Contacts => s.selected_contact_device_id(),
        TabContent::PeerInfo(pid) => Some(pid.clone()),
        _ => None,
    }) else {
        return;
    };
    match p2p_app::identity::intro_device_binding_request() {
        Ok(request) => {
            match swarm_cmd_tx.try_send(SwarmCommand::SendDeviceBinding {
                peer_id: peer_id.clone(),
                request: Box::new(request),
            }) {
                Ok(()) => {
                    let label = p2p_app::fmt::peer_id_suffix(&peer_id);
                    s.popup = Some(p2p_app::fmt::device_intro_sent_notice(&label));
                    p2plog_debug(format!("Sent device-binding intro to {peer_id}"));
                }
                Err(e) => {
                    s.popup = Some(p2p_app::fmt::device_intro_send_failed_notice(
                        &e.to_string(),
                    ));
                    p2plog_debug(format!("Failed to queue device-binding intro: {e}"));
                }
            }
        }
        Err(e) => {
            s.popup = Some(p2p_app::fmt::device_intro_send_failed_notice(
                &e.to_string(),
            ));
            p2plog_debug(format!("Failed to build device-binding intro: {e}"));
        }
    }
}

/// Toggle the persisted blocklist entry for the Peer Info tab's peer (US-054).
///
/// The reason is surfaced in a popup; enforcement itself lives in
/// `swarm_handler`, so blocking takes effect on the very next event.
pub(super) fn toggle_peer_block(
    tab: &TabContent,
    s: &mut AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let TabContent::PeerInfo(peer_id) = tab else {
        return;
    };
    let was_blocked = s.blocked_peers.contains(peer_id);
    let result = if was_blocked {
        p2p_app::blocklist::unblock_peer(peer_id).map(|changed| (false, changed))
    } else {
        p2p_app::blocklist::block_peer(peer_id).map(|changed| (true, changed))
    };
    match result {
        Ok((now_blocked, _changed)) => {
            s.reload_blocked_peers();
            if now_blocked {
                // Close the live connection too: the boundary refuses new
                // ones, but the existing one predates the block.
                if swarm_cmd_tx
                    .try_send(SwarmCommand::DisconnectPeer {
                        peer_id: peer_id.clone(),
                    })
                    .is_err()
                {
                    s.popup = Some(
                        "Peer blocked, but disconnect could not be queued (node not running)"
                            .to_string(),
                    );
                    p2plog_debug(format!(
                        "Blocked peer {peer_id} but failed to queue disconnect"
                    ));
                    return;
                }
            }
            let message = if now_blocked {
                "Peer blocked: its traffic is now dropped.".to_string()
            } else {
                "Peer unblocked.".to_string()
            };
            s.popup = Some(message);
            p2plog_debug(format!(
                "{} peer {peer_id}",
                if now_blocked { "Blocked" } else { "Unblocked" }
            ));
        }
        Err(e) => {
            s.popup = Some(format!("Blocklist error: {e}"));
            p2plog_debug(format!("Blocklist error for {peer_id}: {e}"));
        }
    }
}
