//! Interactive lanes (device binding, friend requests, calls, typing,
//! reactions), split out of [`super`].
//!
//! Queueing stays behind the parent's command helpers so node lifecycle
//! remains in one place; this file owns only the request/response actions.

use super::{blocking_send_cmd, command_sender, try_send_cmd};
use crate::types::SwarmCommand;

// --- Device-binding exchange (identity lane §11) ---

/// Introduce this device (and its account if provisioned) to a peer by
/// sending a device-binding `intro` request over the swarm.
///
/// # Errors
/// Returns an error if the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn send_device_binding_intro(peer_id: String) -> Result<(), String> {
    let request = crate::identity::intro_device_binding_request().map_err(|e| e.to_string())?;
    if !blocking_send_cmd(SwarmCommand::SendDeviceBinding {
        peer_id,
        request: Box::new(request),
    }) {
        return Err("Failed to queue device-binding intro: node not running".into());
    }
    Ok(())
}

/// Accept a device's intro by minting a signed claim that binds that device
/// into **our** account's device-set, persisting the local binding and sending
/// the claim to the device over the swarm.
///
/// # Errors
/// Returns an error if the install has not been provisioned, the claim cannot
/// be minted, or the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn accept_device_binding(peer_id: String, device_pubkey: Vec<u8>) -> Result<(), String> {
    let request =
        crate::identity::mint_device_binding(&peer_id, device_pubkey).map_err(|e| e.to_string())?;
    if !blocking_send_cmd(SwarmCommand::SendDeviceBinding {
        peer_id,
        request: Box::new(request),
    }) {
        return Err("Failed to queue device-binding claim: node not running".into());
    }
    Ok(())
}

/// Send a signed friend request to a discovered peer (public-DHT phase 3).
///
/// The invite is signed and tracked in Rust; it never writes a contact row on
/// this device until the remote sends back a matching signed accept.
///
/// # Errors
/// Returns an error if the invite cannot be built or queued.
#[flutter_rust_bridge::frb(ignore)]
pub fn send_friend_request(peer_id: String) -> Result<(), String> {
    let tx = command_sender()?;
    crate::friend_request::queue_invite(&peer_id, &tx)
}

/// Answer a signed incoming friend request. `responder` must be the inviter's
/// peer id, as supplied by the event: Rust matches it against the stored invite
/// sender before signing, so a stale/foreign id cannot decide another invite.
///
/// # Errors
/// Returns an error if the request is unknown or the decision cannot be queued.
#[flutter_rust_bridge::frb(ignore)]
pub fn respond_friend_request(
    request_id: String,
    responder: String,
    accepted: bool,
) -> Result<(), String> {
    let tx = command_sender()?;
    crate::friend_request::queue_decision(&request_id, &responder, accepted, &tx)
}

/// Place an outgoing call to `peer_id`: mint a fresh session id and queue its
/// `invite` over the calls lane. Returns the new `call_id` so the caller can
/// track the session end-to-end (a session ends via `send_call_signal` with
/// kind `end`).
///
/// # Errors
/// Returns an error if the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn start_call(peer_id: String) -> Result<String, String> {
    let call_id = crate::gen_msg_id();
    send_call_signal(
        peer_id,
        call_id.clone(),
        crate::behavior::CallSignalKind::Invite.to_string(),
    )?;
    Ok(call_id)
}

/// Queue a call signal (`accept`/`reject`/`end`) over the calls lane; `call_id`
/// is echoed by every kind and pins the session (mint a fresh one with
/// [`Self::start_call`]).
///
/// `kind` is text from the Dart/web caller, parsed here so an unknown token is
/// rejected before it reaches the wire.
///
/// # Errors
/// Returns an error if the kind is unknown or the request is refused by the
/// running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn send_call_signal(peer_id: String, call_id: String, kind: String) -> Result<(), String> {
    let kind: crate::behavior::CallSignalKind = kind.parse()?;
    if !blocking_send_cmd(SwarmCommand::SendCallSignal {
        peer_id,
        signal: Box::new(crate::behavior::CallSignal::new(kind, call_id)),
    }) {
        return Err("Failed to queue call signal: node not running".into());
    }
    Ok(())
}

/// Open the Rust-owned media session for an accepted call (calls lane, US-044).
/// Decoded peer audio then arrives as `call_media` swarm events.
///
/// # Errors
/// Returns an error if the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn start_call_media(call_id: String, peer_id: String) -> Result<(), String> {
    if !blocking_send_cmd(SwarmCommand::StartCallMedia { call_id, peer_id }) {
        return Err("Failed to queue call media start: node not running".into());
    }
    Ok(())
}

/// Close the active media session (hang-up, reject, or leaving the call screen).
///
/// # Errors
/// Returns an error if the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn stop_call_media() -> Result<(), String> {
    if !blocking_send_cmd(SwarmCommand::StopCallMedia) {
        return Err("Failed to queue call media stop: node not running".into());
    }
    Ok(())
}

/// Encode and send one 16 kHz mono PCM block on the active session.
///
/// # Errors
/// Returns an error if the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn send_call_media(call_id: String, pcm: Vec<i16>) -> Result<(), String> {
    if !blocking_send_cmd(SwarmCommand::SendCallMedia { call_id, pcm }) {
        return Err("Failed to queue call media frame: node not running".into());
    }
    Ok(())
}

/// Mute or unmute outgoing audio; inbound audio keeps playing.
///
/// # Errors
/// Returns an error if the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn set_call_media_mute(muted: bool) -> Result<(), String> {
    if !try_send_cmd(SwarmCommand::SetCallMediaMute { muted }) {
        return Err("Failed to queue call media mute: node not running".into());
    }
    Ok(())
}

/// Queue a transient typing state (`true` on first keystroke, `false` on send,
/// empty input, or leaving the DM) over the dedicated typing lane.
///
/// # Errors
/// Returns an error if the request is refused by the running node.
#[flutter_rust_bridge::frb(ignore)]
pub fn send_typing(peer_id: String, is_typing: bool) -> Result<(), String> {
    // Fire-and-forget: never block the UI if the command lane is busy.
    if !try_send_cmd(SwarmCommand::SendTyping { peer_id, is_typing }) {
        return Err("Failed to queue typing signal: node not running".into());
    }
    Ok(())
}

/// Queue an opt-in read receipt ("seen") for one message. The privacy toggle
/// is enforced here (Rust owns the policy, not the caller): when read
/// receipts are disabled nothing is queued and `false` is returned.
/// Queue an opt-in group read receipt ("seen") for one group message. The
/// privacy toggle is enforced here, exactly like the DM path.
#[flutter_rust_bridge::frb(ignore)]
pub fn send_group_seen_receipt(group_id: String, msg_id: String) -> Result<bool, String> {
    if !crate::settings::read_receipts_enabled() {
        return Ok(false);
    }
    if !try_send_cmd(SwarmCommand::SendGroupSeenReceipt { group_id, msg_id }) {
        return Err("Failed to queue group seen receipt: node not running".into());
    }
    Ok(true)
}

#[flutter_rust_bridge::frb(ignore)]
pub fn send_seen_receipt(peer_id: String, msg_id: String) -> Result<bool, String> {
    if !crate::settings::read_receipts_enabled() {
        return Ok(false);
    }
    if !try_send_cmd(SwarmCommand::SendSeenReceipt { peer_id, msg_id }) {
        return Err("Failed to queue seen receipt: node not running".into());
    }
    Ok(true)
}

/// Toggle this install's reaction on a message and sync the change to the peers
/// that hold it (US-008). The local change is applied before queueing, so the UI
/// can refresh from the returned summaries even if the node is offline; a failed
/// queue only means peers will hear about it on a later action.
///
/// # Errors
/// Returns an error if the emoji is invalid, the DB write fails, or the local
/// identity is not yet available.
#[flutter_rust_bridge::frb(ignore)]
pub fn toggle_reaction(
    msg_id: String,
    emoji: String,
) -> Result<Vec<crate::reactions::ReactionSummary>, String> {
    let emoji = crate::reactions::validate_emoji(&emoji)?;
    let actor = crate::peers::local_peer_id_string()
        .ok_or_else(|| "local peer id is not available".to_string())?;
    // Compute recipients from the *current* row before applying the change:
    // the message lookup is independent of reactions, but doing it first keeps
    // the intent obvious and the send consistent with the message's scope.
    let recipients = crate::reactions::recipients_for_message(&msg_id);
    let remove = crate::reactions::has_reaction(&msg_id, &actor, &emoji)?;
    crate::reactions::apply(&msg_id, &actor, &emoji, remove)?;

    let _ = try_send_cmd(SwarmCommand::SendReaction {
        peer_ids: recipients,
        signal: Box::new(crate::behavior::ReactionSignal::new(
            msg_id.clone(),
            emoji,
            actor,
            remove,
        )),
    });
    crate::reactions::summaries_for(&msg_id)
}

/// Load the aggregated reactions for one message (US-008).
///
/// FRB-exposed through `api::get_reactions`, the facade the frontends use.
#[must_use]
#[flutter_rust_bridge::frb(ignore)]
pub fn get_reactions(msg_id: &str) -> Vec<crate::reactions::ReactionSummary> {
    crate::reactions::summaries_for(msg_id).unwrap_or_default()
}
