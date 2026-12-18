//! Queueing and event helpers for friend requests.

use super::{
    FriendRequest, SwarmCommand, SwarmEvent, VerifiedFriendRequest, has_incoming, incoming_notice,
    result_notice,
};
use libp2p::PeerId;
use tokio::sync::mpsc;

fn decision_command(
    request_id: &str,
    responder: &str,
    accepted: bool,
) -> Result<SwarmCommand, String> {
    responder
        .parse::<PeerId>()
        .map_err(|e| format!("invalid responder peer id: {e}"))?;
    if !has_incoming(request_id, responder) {
        return Err("unknown friend request".to_string());
    }
    Ok(SwarmCommand::RespondFriendRequest {
        request_id: request_id.to_string(),
        responder: responder.to_string(),
        accepted,
    })
}

/// Queue a signed accept/decline for a stored incoming invite from a sync
/// (FRB/web) caller. Async callers must use [`queue_decision_async`]: Tokio
/// panics if `blocking_send` runs on a task driving the runtime.
///
/// # Errors
/// Returns an error if the request is unknown or the command cannot be queued.
pub fn queue_decision(
    request_id: &str,
    responder: &str,
    accepted: bool,
    cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> Result<(), String> {
    cmd_tx
        .blocking_send(decision_command(request_id, responder, accepted)?)
        .map_err(|_| "Failed to queue friend response: node not running".to_string())
}

/// Async counterpart of [`queue_decision`] for the TUI input loop.
///
/// # Errors
/// Returns an error if the request is unknown or the command cannot be queued.
pub async fn queue_decision_async(
    request_id: &str,
    responder: &str,
    accepted: bool,
    cmd_tx: &mpsc::Sender<SwarmCommand>,
) -> Result<(), String> {
    cmd_tx
        .send(decision_command(request_id, responder, accepted)?)
        .await
        .map_err(|_| "Failed to queue friend response: node not running".to_string())
}

/// The frontend event emitted when a signed invite arrives.
#[must_use]
pub fn incoming_event(verified: &VerifiedFriendRequest<'_>) -> SwarmEvent {
    let request = verified.request();
    SwarmEvent::FriendRequestIncoming {
        request_id: request.request_id.clone(),
        peer_id: request.sender_peer_id.clone(),
        display_label: request.display_label.clone(),
        user_id: request.user_id.clone(),
        notice: incoming_notice(verified),
    }
}

/// The frontend event emitted when the remote accepts or declines our invite.
#[must_use]
pub fn result_event(request: &FriendRequest, accepted: bool) -> SwarmEvent {
    SwarmEvent::FriendRequestResolved {
        request_id: request.request_id.clone(),
        peer_id: request.sender_peer_id.clone(),
        display_label: request.display_label.clone(),
        accepted,
        notice: result_notice(&request.sender_peer_id, accepted),
    }
}
