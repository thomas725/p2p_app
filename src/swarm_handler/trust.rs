//! Identity/trust request-response lanes, split out of [`super`].
//!
//! Device-binding claims and signed friend requests: verification stays in
//! [`crate::identity`]/[`crate::friend_request`]; this file owns only the
//! swarm-side answering and sending glue.

use crate::behavior::AppBehaviour;
use crate::p2plog_debug;
use crate::types::SwarmEvent;
use libp2p::swarm::Swarm;
use tokio::sync::mpsc;

/// Verify an incoming claim about **our** device and, only on success, bind it.
///
/// The full enforcement order (about-us check, root materialization without
/// display data, signature verification, binding, then display seams) lives in
/// [`crate::identity::receive_device_binding_claim`] so it can be tested with a
/// plain DB instead of a live swarm. This wrapper only supplies the local
/// identity material the claim must match.
fn verify_and_bind_claim(
    request: &crate::behavior::DeviceBindingRequest,
    sender: &libp2p::PeerId,
    swarm: &Swarm<AppBehaviour>,
) -> color_eyre::Result<String> {
    let local_peer_id = swarm.local_peer_id().to_string();
    let local_pubkey = crate::get_libp2p_identity()?.public().encode_protobuf();
    crate::identity::receive_device_binding_claim(
        request,
        &sender.to_string(),
        &local_peer_id,
        &local_pubkey,
    )
}

/// Answer one device-binding request.
///
/// Extracted from [`handle_device_binding`] so the nested request/verify/send
/// chain is one level deep and the response arm of the caller can keep its own
/// peer id for logging (events derive their own copy instead of moving it).
/// Synchronous on purpose: the swarm borrow ends before the caller's `.await`,
/// which keeps the spawned event loop `Send`.
fn answer_device_binding_request(
    request: crate::behavior::DeviceBindingRequest,
    peer: &libp2p::PeerId,
    swarm: &Swarm<AppBehaviour>,
) -> (Option<SwarmEvent>, crate::behavior::DeviceBindingAck) {
    match request.kind.as_str() {
        // Advertising device, optionally carrying its account. We never
        // auto-mint a claim here: binding a stranger's device into our user
        // would route DMs addressed to us to them. Surfacing the intro lets
        // the operator decide explicitly.
        "intro" => (
            Some(SwarmEvent::DeviceBindingIntro {
                peer_id: peer.to_string(),
                device_pubkey: request.device_pubkey,
            }),
            crate::behavior::DeviceBindingAck {
                ok: true,
                reason: None,
            },
        ),
        "claim" => match verify_and_bind_claim(&request, peer, swarm) {
            Ok(user_id) => (
                Some(SwarmEvent::DeviceBindingReceived { user_id }),
                crate::behavior::DeviceBindingAck {
                    ok: true,
                    reason: None,
                },
            ),
            Err(e) => (
                None,
                crate::behavior::DeviceBindingAck {
                    ok: false,
                    reason: Some(format!("{e}")),
                },
            ),
        },
        other => (
            None,
            crate::behavior::DeviceBindingAck {
                ok: false,
                reason: Some(format!("unknown device-binding kind: {other}")),
            },
        ),
    }
}

pub(super) async fn handle_device_binding(
    message: libp2p::request_response::Message<
        crate::behavior::DeviceBindingRequest,
        crate::behavior::DeviceBindingAck,
    >,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let peer_id_str = peer.to_string();
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            let (event, response) = answer_device_binding_request(request, &peer, swarm);
            if let Some(ev) = event {
                let _ = event_tx.send(ev).await;
            }
            let _ = swarm
                .behaviour_mut()
                .device_binding
                .send_response(channel, response);
        }
        libp2p::request_response::Message::Response { response, .. } => {
            if let Some(reason) = response.reason {
                let verdict = if response.ok { "accepted" } else { "rejected" };
                p2plog_debug(format!(
                    "device-binding request {verdict} by {peer_id_str}: {reason}"
                ));
            }
        }
    }
}

/// Verify one friend-request message and decide which frontend event it emits.
///
/// Synchronous on purpose (like [`answer_device_binding_request`]): the swarm
/// borrow ends before the caller's `.await`. No contact is written for an
/// incoming invite; only a matching signed decision can reach
/// [`crate::friend_request::accept_contact`].
fn answer_friend_request_message(
    request: &crate::behavior::FriendRequest,
    peer: &libp2p::PeerId,
    swarm: &Swarm<AppBehaviour>,
) -> (Option<SwarmEvent>, crate::behavior::FriendRequestAck) {
    let reject = |reason: String| {
        (
            None,
            crate::behavior::FriendRequestAck {
                ok: false,
                reason: Some(reason),
            },
        )
    };
    let verified = match crate::friend_request::verify(request, peer) {
        Ok(verified) => verified,
        Err(e) => return reject(format!("invalid friend request: {e}")),
    };
    if request.target_peer_id != swarm.local_peer_id().to_string() {
        return reject("friend request is addressed to another peer".to_string());
    }

    let ack = crate::behavior::FriendRequestAck {
        ok: true,
        reason: None,
    };
    match request.kind.as_str() {
        "invite" => {
            let event = crate::friend_request::store_incoming(verified.request())
                .then(|| crate::friend_request::incoming_event(&verified));
            (event, ack)
        }
        "decision" => {
            let peer_id = peer.to_string();
            if crate::friend_request::take_outgoing(&request.request_id, &peer_id).is_none() {
                return reject("no matching outgoing friend request".to_string());
            }
            let accepted = request.decision.as_deref() == Some("accept");
            if accepted
                && let Err(e) = crate::friend_request::accept_contact(
                    &peer_id,
                    request.display_label.as_deref(),
                    request.account_proof.as_ref(),
                )
            {
                return reject(format!("could not accept friend request: {e}"));
            }
            (
                Some(crate::friend_request::result_event(request, accepted)),
                ack,
            )
        }
        other => reject(format!("unknown friend-request kind: {other}")),
    }
}

pub(super) async fn handle_friend_request(
    message: libp2p::request_response::Message<
        crate::behavior::FriendRequest,
        crate::behavior::FriendRequestAck,
    >,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let peer_id_str = peer.to_string();
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            let (event, response) = answer_friend_request_message(&request, &peer, swarm);
            if let Some(ev) = event {
                let _ = event_tx.send(ev).await;
            }
            let _ = swarm
                .behaviour_mut()
                .friend_request
                .send_response(channel, response);
        }
        libp2p::request_response::Message::Response { response, .. } => {
            if let Some(reason) = response.reason {
                let verdict = if response.ok { "accepted" } else { "rejected" };
                p2plog_debug(format!(
                    "friend request {verdict} by {peer_id_str}: {reason}"
                ));
            }
        }
    }
}

pub(super) fn send_device_binding(
    peer_id: &str,
    request: Box<crate::behavior::DeviceBindingRequest>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    if let Ok(peer) = peer_id.parse::<libp2p::PeerId>() {
        if crate::blocklist::is_blocked(&peer.to_string()) {
            p2plog_debug(format!("Refusing to send to blocked peer {peer_id}"));
            return;
        }
        // `send_request` returns the outbound request ID; failures surface as
        // `OutboundFailure` events on the behaviour, so a successful dispatch
        // is all we can assert here.
        let _ = swarm
            .behaviour_mut()
            .device_binding
            .send_request(&peer, *request);
    }
}

/// Send a signed friend invite, skipping blocked peers like every other lane.
pub(super) fn send_friend_request(
    peer_id: &str,
    request: Box<crate::behavior::FriendRequest>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Ok(peer) = peer_id.parse::<libp2p::PeerId>() else {
        return;
    };
    if crate::blocklist::is_blocked(&peer.to_string()) {
        p2plog_debug(format!(
            "Refusing to send friend request to blocked peer {peer_id}"
        ));
        return;
    }
    if let Err(e) = crate::friend_request::track_outgoing(&request) {
        p2plog_debug(format!("Refusing invalid friend request: {e}"));
        return;
    }
    let _ = swarm
        .behaviour_mut()
        .friend_request
        .send_request(&peer, *request);
}

/// Sign and send the local accept/decline for a stored friend invite.
///
/// Acceptance is persisted here (responder side) before the decision leaves the
/// node, so a dropped ack can never leave the two frontends disagreeing about
/// whether the peer is a contact.
pub(super) fn send_friend_decision(
    request_id: &str,
    responder: &str,
    accepted: bool,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Ok(peer) = responder.parse::<libp2p::PeerId>() else {
        return;
    };
    if crate::blocklist::is_blocked(&peer.to_string()) {
        p2plog_debug(format!(
            "Refusing friend response to blocked peer {responder}"
        ));
        return;
    }
    let Some(invite) = crate::friend_request::take_incoming(request_id, responder) else {
        p2plog_debug(" Ignoring stale friend response".to_string());
        return;
    };
    let decision = match crate::friend_request::decision(&invite, &peer, accepted) {
        Ok(decision) => decision,
        Err(e) => {
            p2plog_debug(format!("Could not sign friend response: {e}"));
            return;
        }
    };
    if accepted
        && let Err(e) = crate::friend_request::accept_contact(
            &decision.target_peer_id,
            invite.display_label.as_deref(),
            invite.account_proof.as_ref(),
        )
    {
        p2plog_debug(format!("Could not persist accepted friend: {e}"));
        return;
    }
    let Ok(target) = decision.target_peer_id.parse::<libp2p::PeerId>() else {
        return;
    };
    if crate::blocklist::is_blocked(&target.to_string()) {
        p2plog_debug(format!("Refusing friend response to blocked peer {target}"));
        return;
    }
    let _ = swarm
        .behaviour_mut()
        .friend_request
        .send_request(&target, decision);
}
