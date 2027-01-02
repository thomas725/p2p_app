//! Peer trust prompts split out of `input_processor`: the single-slot
//! device-binding and friend-request decisions plus the outgoing signed friend
//! request to the last successful DHT lookup.
//!
//! All queueing, signing and persistence goes through the canonical
//! `p2p_app` modules; these helpers only carry the prompt across the async
//! state lock.

use super::state::SharedState;
use p2p_app::{SwarmCommand, p2plog_debug};
use tokio::sync::mpsc;

/// Decline the active device-binding prompt (leaves the peer unbound). Also
/// used by the generic popup dismiss and Esc paths so the prompt can never
/// linger after the popup is gone.
pub fn decline_device_binding_prompt(state: &mut super::state::AppState) {
    if state.device_binding_prompt.take().is_some() {
        p2plog_debug("Declined device-binding intro".to_string());
        state.promote_friend_request_prompt();
    }
}

/// Answer the active friend-request prompt through Rust's canonical queueing
/// path. A decline writes no contact; an accept persists the peer only after the
/// user pressed `a`. The incoming invite stays stored until the swarm handler
/// takes it, so a queue failure leaves the prompt open for a retry.
pub(super) async fn respond_friend_request_prompt(
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    accepted: bool,
) {
    let prompt = {
        let s = state.lock().await;
        let prompt = s.friend_request_prompt.clone();
        drop(s);
        prompt
    };
    let Some(prompt) = prompt else {
        return;
    };
    // Read the proof while the invite is still pending: the swarm handler takes
    // it after the queued decision, so waiting until then would race.
    let account_proof =
        p2p_app::friend_request::pending_incoming_proof(&prompt.request_id, &prompt.device_id);
    // `responder` is the inviter whose signed invite this decision answers:
    // Rust matches it against the stored invite's sender before it signs.
    let responder = prompt.device_id.clone();
    if let Err(e) = p2p_app::friend_request::queue_decision_async(
        &prompt.request_id,
        &responder,
        accepted,
        swarm_cmd_tx,
    )
    .await
    {
        let mut s = state.lock().await;
        s.popup = Some(format!("Could not queue friend response: {e}"));
        return;
    }
    let mut s = state.lock().await;
    let active_matches = s
        .friend_request_prompt
        .as_ref()
        .is_some_and(|active| active.request_id == prompt.request_id);
    if !active_matches {
        // A resolved/cleared event won the race; the decision is already queued
        // for this request id, so avoid mutating whichever prompt is now active.
        drop(s);
        return;
    }
    s.clear_friend_request_prompt(&prompt.request_id);
    if accepted {
        // The responder half is persisted here for immediate roster feedback;
        // the swarm handler applies the same idempotent operation before it
        // sends the signed decision, so a dropped ack cannot desync the two.
        if let Err(e) = p2p_app::friend_request::accept_contact(
            &prompt.device_id,
            prompt.display_label.as_deref(),
            account_proof.as_ref(),
        ) {
            s.popup = Some(format!("Could not save accepted friend: {e}"));
        } else if !s.peers.iter().any(|p| p.peer_id == prompt.device_id) {
            let now = p2p_app::now_timestamp();
            super::event_appliers::add_peer_to_state_list(&mut s, &prompt.device_id, &now, &now);
            s.resort_peers();
        }
    }
    drop(s);
    p2plog_debug(format!(
        "{} friend request from {}",
        if accepted { "Accepted" } else { "Declined" },
        p2p_app::fmt::peer_id_suffix(&prompt.device_id)
    ));
}

/// Accept the active device-binding prompt: mint a signed claim binding the
/// intro's device into this install's user, persist it locally, and send the
/// claim back over the swarm. On mint failure (e.g. the install has no
/// account) the prompt is cleared and the error is surfaced in a popup.
pub async fn accept_device_binding_prompt(
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let prompt = {
        let mut s = state.lock().await;
        s.device_binding_prompt.take()
    };
    let Some(prompt) = prompt else {
        return;
    };
    match p2p_app::identity::mint_device_binding(&prompt.device_id, &prompt.device_pubkey) {
        Ok(request) => {
            let _ = swarm_cmd_tx
                .send(SwarmCommand::SendDeviceBinding {
                    peer_id: prompt.device_id.clone(),
                    request: Box::new(request),
                })
                .await;
            p2plog_debug(format!(
                "Accepted device-binding intro from {}",
                p2p_app::fmt::peer_id_suffix(&prompt.device_id)
            ));
            // Accepting bound the intro's device into our user: refresh the
            // identity/settings display (device-set grew).
            let mut s = state.lock().await;
            s.refresh_my_user();
            s.promote_friend_request_prompt();
        }
        Err(e) => {
            p2plog_debug(format!("Failed to accept device binding: {e}"));
            let mut s = state.lock().await;
            s.popup = Some(format!(
                "Could not accept device binding from {}: {e}",
                p2p_app::fmt::peer_id_suffix(&prompt.device_id)
            ));
            s.promote_friend_request_prompt();
        }
    }
}

/// Send an invite to the last peer whose DHT lookup produced a dial candidate.
/// The request is signed and tracked in Rust before it reaches the swarm, and
/// no contact is written until the remote explicitly accepts.
pub(super) async fn friend_request_last_lookup(
    s: &mut super::state::AppState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    let Some(peer_id) = s.last_peer_lookup.clone() else {
        s.popup = Some("Look up a peer ID with Ctrl+D before sending a friend request".to_string());
        return;
    };
    let request = match p2p_app::friend_request::invite(&peer_id) {
        Ok(request) => request,
        Err(e) => {
            s.popup = Some(format!("Could not build friend request: {e}"));
            return;
        }
    };
    if let Err(e) = p2p_app::friend_request::track_outgoing(&request) {
        s.popup = Some(format!("Could not track friend request: {e}"));
        return;
    }
    let _ = swarm_cmd_tx
        .send(SwarmCommand::SendFriendRequest {
            peer_id: peer_id.clone(),
            request: Box::new(request),
        })
        .await;
    s.popup = Some(format!(
        "Sent friend request to {} — waiting for their answer",
        p2p_app::fmt::peer_id_suffix(&peer_id)
    ));
}
