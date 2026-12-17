//! Peer inspection and discovery actions split out of `input_processor`: the
//! Peer Info chord, the Contacts sort keys and the dial / public-ID lookup /
//! direct-invite prompt submissions.
//!
//! The prompts only carry text across the async lock; verification, queueing
//! and persistence stay in the canonical `p2p_app` modules.

use super::state::AppState;
use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// Opens the Peer Info tab for the current tab's target peer (see
/// [`AppState::peer_info_target`]). Returns `false` when the active tab has no
/// peer to inspect, so callers can avoid a misleading log.
pub(super) fn open_peer_info_for_active_tab(state: &mut AppState) -> bool {
    let tab_content = state.dynamic_tabs.tab_index_to_content(state.active_tab);
    let Some(peer_id) = state.peer_info_target(&tab_content) else {
        return false;
    };
    let tab_idx = state.dynamic_tabs.add_peer_info_tab(peer_id);
    state.switch_to_tab(tab_idx);
    true
}

/// Sets the peers-table sort column, toggling direction if the same column is
/// chosen again (mirroring Flutter's `_PeerList` header tap behavior), and
/// re-sorts the peer list while preserving the selected peer.
fn apply_peer_sort(state: &mut AppState, column: usize) {
    if state.peer_sort_column == column {
        state.peer_sort_ascending = !state.peer_sort_ascending;
    } else {
        state.peer_sort_column = column;
        state.peer_sort_ascending = false;
    }
    state.resort_peers();
}

/// Dispatches a peer-list sort key (`1`-`5`, `n`/`m`/`b`/`l`/`f` for columns,
/// `o` to toggle direction) when the Contacts tab is active.
pub(super) fn handle_peer_sort_key(state: &mut AppState, c: char) {
    match c {
        '1' | 'n' | 'N' => apply_peer_sort(state, 0),
        '2' | 'm' | 'M' => apply_peer_sort(state, 1),
        '3' | 'b' | 'B' => apply_peer_sort(state, 2),
        '4' | 'l' | 'L' => apply_peer_sort(state, 3),
        '5' | 'f' | 'F' => apply_peer_sort(state, 4),
        'o' | 'O' => {
            state.peer_sort_ascending = !state.peer_sort_ascending;
            state.resort_peers();
        }
        _ => {}
    }
}

/// Open the active tab's Peer Info target for a `Ctrl+I` / `Ctrl+P` chord.
///
/// `Ctrl+P` is the cross-terminal, tab-agnostic binding: `p` is 0x70, so
/// Ctrl+P sends 0x10 (`DLE`), a distinct control byte crossterm uniformly
/// reports as `Char('p')`+CONTROL (the `b'\x01'..=b'\x1A'` arm) whether or not
/// the kitty protocol is active. `Ctrl+I` works only on kitty terminals
/// (`WezTerm`) and only on a Direct tab; on non-kitty terminals Ctrl+I
/// collapses to the bare Tab byte, which always cycles tabs.
pub(super) fn handle_peer_info_control_chord(
    key_event: &crossterm::event::KeyEvent,
    s: &mut AppState,
) {
    let chord = if key_event.code == crossterm::event::KeyCode::Char('p') {
        "Ctrl+P"
    } else {
        "Ctrl+I"
    };
    if open_peer_info_for_active_tab(s) {
        p2plog_debug(format!("Opened Peer Info tab ({chord})"));
    } else {
        p2plog_debug(format!("Peer Info {chord} ignored (no peer on this tab)"));
    }
}

/// Submit a peer multiaddr entered in the dial prompt (Settings tab).
pub(super) async fn handle_dial_peer_submission(
    state: &mut AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let address = state.chat_input.lines().join("\n").trim().to_string();
    state.cancel_dial_peer();
    if address.is_empty() {
        return;
    }
    let _ = swarm_cmd_tx
        .send(SwarmCommand::Dial {
            address: address.clone(),
        })
        .await;
    p2plog_debug(format!("Dialing peer: {address}"));
}

/// Submit a public `PeerId` entered in the Info-tab lookup prompt. The editor
/// closes while the query runs; a failed result reopens it with the same text.
pub(super) async fn handle_peer_lookup_submission(
    state: &mut AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    if state.pending_peer_lookup.is_some() {
        return;
    }
    let peer_id = state.chat_input.lines().join("\n").trim().to_string();
    if peer_id.is_empty() {
        state.cancel_peer_lookup();
        return;
    }
    state.arm_peer_lookup(peer_id.clone());
    let _ = swarm_cmd_tx
        .send(SwarmCommand::LookupPeer { peer_id })
        .await;
}

/// Verify a pasted direct-address invite and queue its dials.
///
/// This never persists a contact and never sends a friend request. A rejected
/// invite keeps the prompt text so the user can correct it.
pub(super) fn handle_accept_direct_invite_submission(state: &mut AppState) {
    let invite = state.chat_input.lines().join("\n").trim().to_string();
    if invite.is_empty() {
        state.cancel_accept_direct_invite();
        return;
    }
    match p2p_app::direct_invite::accept(&invite) {
        Ok(result) => {
            state.cancel_accept_direct_invite();
            state.popup = Some(result.notice);
        }
        Err(err) => {
            state.popup = Some(p2p_app::fmt::direct_invite_not_accepted_notice(
                &err.to_string(),
            ));
        }
    }
}
