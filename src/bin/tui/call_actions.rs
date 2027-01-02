//! Call-lane actions for the TUI (start, keyboard overlay, hang up).
//!
//! Split out of [`super::input_processor`] the same way
//! [`super::share_actions`] is: this file owns the call overlay's keyboard
//! semantics and the signal sends, while [`p2p_app::calls`] owns the canonical
//! session model and [`crate::tui::command_processor`] the inbound events.
//! Policy stays in Rust; this is a file boundary only.

use super::main_loop::RenderEvent;
use super::state::{CallMediaStatus, SharedState};
use p2p_app::{CallSignalKind, SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// Queue a call signal to `peer_id` on the calls lane (invite/accept/reject/
/// end; the session id is echoed by every kind).
async fn send_call_signal(
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    peer_id: &str,
    call_id: &str,
    kind: CallSignalKind,
) -> Result<(), String> {
    swarm_cmd_tx
        .send(SwarmCommand::SendCallSignal {
            peer_id: peer_id.to_string(),
            signal: Box::new(p2p_app::CallSignal::new(kind, call_id.to_string())),
        })
        .await
        .map_err(|_| "node is not running".to_string())?;
    Ok(())
}

/// Place an outgoing call to `peer_id`: mint a fresh session and send its
/// invite. A no-op while a call is already active (one session at a time).
async fn start_call_to_peer(
    state: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    peer_id: &str,
) {
    if state
        .call_session
        .as_ref()
        .is_some_and(p2p_app::CallSession::is_active)
    {
        p2plog_debug("Call already active; ignoring new ring".to_string());
        return;
    }
    let session = p2p_app::CallSession::outgoing(peer_id);
    let call_id = session.call_id.clone();
    if let Err(error) =
        send_call_signal(swarm_cmd_tx, peer_id, &call_id, CallSignalKind::Invite).await
    {
        state.popup = Some(p2p_app::fmt::call_start_failed_notice(&error));
        p2plog_debug(format!("Failed to start call to {peer_id}: {error}"));
        return;
    }
    state.call_session = Some(session);
    state.call_media = CallMediaStatus::default();
    p2plog_debug(format!("Placing call to {peer_id} ({call_id})"));
}

/// `c` starts a call to the peer targeted by `tab`: the selected
/// contact/device on the Contacts tab, or the Peer Info owner.
pub(super) async fn start_call_for_tab(
    tab: &p2p_app::tui_tabs::TabContent,
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    if let Some(peer_id) = match tab {
        p2p_app::tui_tabs::TabContent::Contacts => s.selected_contact_device_id(),
        p2p_app::tui_tabs::TabContent::PeerInfo(pid) => Some(pid.clone()),
        _ => None,
    } {
        start_call_to_peer(s, swarm_cmd_tx, &peer_id).await;
    }
}

async fn handle_ringing_call_key(
    key_event: &crossterm::event::KeyEvent,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    peer_id: &str,
    call_id: &str,
) {
    let accept = matches!(key_event.code, crossterm::event::KeyCode::Char('a' | 'A'));
    let kind = if accept {
        CallSignalKind::Accept
    } else {
        CallSignalKind::Reject
    };
    let mut s = state.lock().await;
    if accept {
        if let Some(session) = s.call_session.as_mut() {
            session.on_signal(&p2p_app::CallSignal::new(kind, call_id.to_string()));
        }
    } else {
        s.call_session = None;
    }
    drop(s);
    let _ = send_call_signal(swarm_cmd_tx, peer_id, call_id, kind).await;
    if accept {
        // Opening the media session on accept (rather than on invite)
        // pins sender/receiver call ids before any frame can arrive.
        let _ = swarm_cmd_tx
            .send(SwarmCommand::StartCallMedia {
                call_id: call_id.to_string(),
                peer_id: peer_id.to_string(),
            })
            .await;
        // Start the device adapter only after the session command is
        // queued, so an early capture frame cannot be dropped.
        let s = state.lock().await;
        s.call_audio.start(call_id, peer_id, swarm_cmd_tx);
        drop(s);
    }
    p2plog_debug(if accept {
        format!("Accepted call {call_id}")
    } else {
        format!("Declined call {call_id} (ringing)")
    });
}

async fn handle_calling_call_key(
    key_event: &crossterm::event::KeyEvent,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    peer_id: &str,
    call_id: &str,
) {
    let is_esc = key_event.code == crossterm::event::KeyCode::Esc;
    let cancel = is_esc || matches!(key_event.code, crossterm::event::KeyCode::Char('c' | 'C'));
    if !cancel {
        return;
    }
    let mut s = state.lock().await;
    s.call_session = None;
    s.call_audio.stop();
    drop(s);
    if let Err(e) = send_call_signal(swarm_cmd_tx, peer_id, call_id, CallSignalKind::End).await {
        p2plog_debug(format!("Failed to send call cancel: {e}"));
    }
    if swarm_cmd_tx
        .send(SwarmCommand::StopCallMedia)
        .await
        .is_err()
    {
        p2plog_debug("Failed to queue StopCallMedia (node not running)".to_string());
    }
    p2plog_debug(format!("Cancelled outgoing call {call_id}"));
}

async fn handle_in_call_key(
    key_event: &crossterm::event::KeyEvent,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    peer_id: &str,
    call_id: &str,
) {
    if matches!(key_event.code, crossterm::event::KeyCode::Char('m' | 'M')) {
        let mut s = state.lock().await;
        let muted = !s.call_media.muted;
        s.call_media.muted = muted;
        drop(s);
        if swarm_cmd_tx
            .send(SwarmCommand::SetCallMediaMute { muted })
            .await
            .is_err()
        {
            state.lock().await.popup =
                Some("Failed to queue mute toggle (node not running)".to_string());
        }
        p2plog_debug(format!(
            "Call {call_id} mic {}",
            if muted { "muted" } else { "unmuted" }
        ));
    } else if key_event.code == crossterm::event::KeyCode::Esc {
        let mut s = state.lock().await;
        s.call_session = None;
        s.call_media = CallMediaStatus::default();
        s.call_audio.stop();
        drop(s);
        if let Err(e) = send_call_signal(swarm_cmd_tx, peer_id, call_id, CallSignalKind::End).await
        {
            p2plog_debug(format!("Failed to send call hangup: {e}"));
        }
        if swarm_cmd_tx
            .send(SwarmCommand::StopCallMedia)
            .await
            .is_err()
        {
            p2plog_debug("Failed to queue StopCallMedia (node not running)".to_string());
        }
        p2plog_debug(format!("Hanging up call {call_id}"));
    }
}

/// Route a key to the active call overlay. A live session swallows all input
/// until it resolves (mirrors the device-binding prompt):
///   * `Ringing` — `a`/`A` accepts; any other key (Esc included) declines.
///   * `Calling` — `c`/`C`/Esc cancels the outgoing ring; other keys ignored.
///   * `InCall`  — `m`/`M` toggles the mic mute, Esc hangs up; other keys ignored.
///
/// Always consumes the key (the caller short-circuits before generic dispatch).
pub(super) async fn handle_call_overlay_key(
    key_event: &crossterm::event::KeyEvent,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    render_tx: &mpsc::Sender<RenderEvent>,
) {
    let s = state.lock().await;
    let Some(session) = s.call_session.as_ref() else {
        return;
    };
    let (call_id, peer_id, call_state) = (
        session.call_id.clone(),
        session.device_id.clone(),
        session.state,
    );
    drop(s);

    match call_state {
        p2p_app::CallState::Ringing => {
            handle_ringing_call_key(key_event, state, swarm_cmd_tx, &peer_id, &call_id).await;
        }
        p2p_app::CallState::Calling => {
            handle_calling_call_key(key_event, state, swarm_cmd_tx, &peer_id, &call_id).await;
        }
        p2p_app::CallState::InCall => {
            handle_in_call_key(key_event, state, swarm_cmd_tx, &peer_id, &call_id).await;
        }
        p2p_app::CallState::Ended => {}
    }
    let _ = render_tx.send(RenderEvent).await;
}
