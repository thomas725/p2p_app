//! Interactive signaling lanes: call signaling + voice frames, typing and
//! reactions, split out of [`super`].
//!
//! These four `request_response` lanes share the same shape (inbound request →
//! `SwarmEvent` + ack, outbound command → send), so they live together apart
//! from the message/group/DM handlers. Policy stays in the canonical modules
//! (`crate::call_media`, `crate::reactions`); this file is wire glue.

use super::{AppBehaviour, MediaSession};
use crate::call_media::{AudioFrame, FrameAck};
use crate::types::{SwarmCommand, SwarmEvent};
use crate::{p2plog_debug, p2plog_error};
use libp2p::swarm::Swarm;
use tokio::sync::mpsc;

/// Whether an inbound call signal may tear down the live media session.
///
/// Only a `reject`/`end` from the session's own peer echoing its own
/// caller-minted `call_id` ends the media. Both frontends ignore signals with a
/// foreign/stale id, so clearing the session for those would silently kill a
/// healthy call's audio while the UI still shows "In call". Kept pure so the
/// gate is directly testable without a live `Swarm`.
#[must_use]
pub(super) fn media_ends_for_signal(
    media: Option<&MediaSession>,
    kind: crate::behavior::CallSignalKind,
    call_id: &str,
    peer_id: &str,
) -> bool {
    matches!(
        kind,
        crate::behavior::CallSignalKind::Reject | crate::behavior::CallSignalKind::End
    ) && media.is_some_and(|session| session.is_for(call_id, peer_id))
}

/// Map an inbound call-signal kind onto the frontend event it produces.
///
/// The four kinds map one-to-one onto a [`SwarmEvent`]. Kept pure so the
/// wire-to-event mapping is directly testable and the request handler does not
/// repeat the same struct literal four times.
#[must_use]
pub(super) fn call_event_for_signal(
    kind: crate::behavior::CallSignalKind,
    call_id: &str,
    peer_id: &str,
) -> SwarmEvent {
    let call_id = call_id.to_owned();
    let peer_id = peer_id.to_owned();
    match kind {
        crate::behavior::CallSignalKind::Invite => SwarmEvent::CallInvite { call_id, peer_id },
        crate::behavior::CallSignalKind::Accept => SwarmEvent::CallAccepted { call_id, peer_id },
        crate::behavior::CallSignalKind::Reject => SwarmEvent::CallRejected { call_id, peer_id },
        crate::behavior::CallSignalKind::End => SwarmEvent::CallEnded { call_id, peer_id },
    }
}

/// Handle a call-signaling exchange (calls lane).
///
/// Requests are surfaced as [`SwarmEvent`]s (invite → ringing prompt on the
/// callee; accept/reject/end → session transitions on the caller) and acked
/// with a [`CallSignalAck`]. Responses are the ack to one of our own signals —
/// the receiving UI already advanced its session from the matching event, so
/// the ack is informational (mostly the failure reason).
pub(super) async fn handle_call_signal(
    message: libp2p::request_response::Message<
        crate::behavior::CallSignal,
        crate::behavior::CallSignalAck,
    >,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    media: &mut Option<MediaSession>,
) {
    let peer_id_str = peer.to_string();
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            // Decide before the match consumes `peer_id_str` into the event.
            let ends_media =
                media_ends_for_signal(media.as_ref(), request.kind, &request.call_id, &peer_id_str);
            let event = call_event_for_signal(request.kind, &request.call_id, &peer_id_str);
            let _ = event_tx.send(event).await;
            // A rejected or ended call has no audio left to carry. Drop the
            // session only when the signal belongs to it; a foreign/stale
            // reject or end must not silently kill a healthy call's audio.
            if ends_media {
                *media = None;
            }
            let _ = swarm.behaviour_mut().call_signaling.send_response(
                channel,
                crate::behavior::CallSignalAck {
                    ok: true,
                    reason: None,
                },
            );
        }
        libp2p::request_response::Message::Response { response, .. } => {
            if let Some(reason) = response.reason {
                let verdict = if response.ok { "accepted" } else { "rejected" };
                p2plog_debug(format!("call signal {verdict} by {peer_id_str}: {reason}"));
            }
        }
    }
}

/// Receive one voice frame (calls lane, US-044).
///
/// A frame is only accepted while a media session is open, from the exact peer
/// and call that session was opened for. Every frame gets an ack so the sender
/// can distinguish a live receiver from a dead one; decoded PCM is forwarded to
/// the frontend once the jitter buffer has a complete, in-order block. Nothing
/// here is logged per frame — at 50 Hz that would drown the log tab.
pub(super) async fn handle_call_media(
    message: libp2p::request_response::Message<AudioFrame, FrameAck>,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    media: &mut Option<MediaSession>,
) {
    let libp2p::request_response::Message::Request {
        request, channel, ..
    } = message
    else {
        // The ack to one of our own frames carries no application data.
        return;
    };
    let call_id = request.call_id.clone();
    let peer_id_str = peer.to_string();
    let (accepted, pcm) = match media.as_mut() {
        Some(session) if session.is_for(&call_id, &peer_id_str) => {
            let accepted = session.accept(request);
            (accepted, session.take_pcm())
        }
        _ => (false, None),
    };
    if let Some(pcm) = pcm {
        let _ = event_tx
            .send(SwarmEvent::CallMediaFrame {
                call_id,
                peer_id: peer_id_str,
                pcm,
            })
            .await;
    }
    let ack = FrameAck {
        ok: accepted,
        reason: (!accepted).then(|| "no active media session for this frame".into()),
    };
    let _ = swarm.behaviour_mut().call_media.send_response(channel, ack);
}

/// Receive a transient typing signal and surface it to both frontends.
///
/// The response only closes the request stream; typing state is never persisted
/// and has no delivery semantics beyond the frontend's short TTL.
pub(super) async fn handle_typing_signal(
    message: libp2p::request_response::Message<
        crate::behavior::TypingSignal,
        crate::behavior::TypingAck,
    >,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            let _ = event_tx
                .send(SwarmEvent::Typing {
                    peer_id: peer.to_string(),
                    is_typing: request.is_typing,
                })
                .await;
            let _ = swarm
                .behaviour_mut()
                .typing
                .send_response(channel, crate::behavior::TypingAck { ok: true });
        }
        libp2p::request_response::Message::Response { .. } => {}
    }
}

/// Apply one inbound reaction change, returning whether it was accepted.
///
/// Kept separate from the transport handler so the ack can be driven by the
/// real persistence result: a rejected signal (bad emoji, failed write) must
/// not be acked as `ok: true`, which would leave the sender believing a chip
/// was stored when it was not.
pub(super) fn apply_inbound_reaction(msg_id: &str, actor: &str, emoji: &str, remove: bool) -> bool {
    match crate::reactions::apply(msg_id, actor, emoji, remove) {
        Ok(_) => true,
        Err(err) => {
            p2plog_debug(format!("Rejected reaction from {actor}: {err}"));
            false
        }
    }
}

/// Apply an inbound reaction (US-008) and surface the updated summary to both
/// frontends. The reactor is taken from the connection's peer id, never the
/// signal's `actor` field, so a peer cannot post a reaction on another's behalf.
pub(super) async fn handle_reaction_signal(
    message: libp2p::request_response::Message<
        crate::behavior::ReactionSignal,
        crate::behavior::ReactionAck,
    >,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            let actor = peer.to_string();
            let accepted =
                apply_inbound_reaction(&request.msg_id, &actor, &request.emoji, request.remove);
            if accepted {
                let _ = event_tx
                    .send(SwarmEvent::Reaction {
                        msg_id: request.msg_id,
                    })
                    .await;
            }
            let _ = swarm
                .behaviour_mut()
                .reactions
                .send_response(channel, crate::behavior::ReactionAck { ok: accepted });
        }
        libp2p::request_response::Message::Response { .. } => {}
    }
}

/// Dispatch the call-media subset of [`SwarmCommand`]. Split out of the main
/// command handler so both stay inside the project's per-function lint budget.
pub(super) fn handle_call_media_command(
    cmd: SwarmCommand,
    media: &mut Option<MediaSession>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    match cmd {
        SwarmCommand::StartCallMedia { call_id, peer_id } => {
            if peer_id.parse::<libp2p::PeerId>().is_err() {
                p2plog_error(format!("Invalid peer id for call media session: {peer_id}"));
                return;
            }
            p2plog_debug(format!(
                "Started call media session {call_id} with {peer_id}"
            ));
            *media = Some(MediaSession::new(call_id, peer_id));
        }
        SwarmCommand::StopCallMedia => {
            p2plog_debug("Stopped call media session");
            *media = None;
        }
        SwarmCommand::SendCallMedia { call_id, pcm } => {
            send_call_media(&call_id, &pcm, swarm, media);
        }
        SwarmCommand::SetCallMediaMute { muted } => {
            if let Some(session) = media.as_mut() {
                session.set_muted(muted);
            }
        }
        other => p2plog_error(format!("unexpected non-media command: {other:?}")),
    }
}

/// Encode and send one PCM block on the active media session (calls lane).
///
/// A stale call id (a UI that queued frames just before a hang-up) is ignored
/// rather than leaking audio into the next call. Likewise a muted session or an
/// empty block produces no frame, so silence costs no bandwidth.
fn send_call_media(
    call_id: &str,
    pcm: &[i16],
    swarm: &mut Swarm<AppBehaviour>,
    media: &mut Option<MediaSession>,
) {
    let Some(session) = media.as_mut() else {
        return;
    };
    if session.call_id != call_id {
        return;
    }
    let Ok(peer) = session.device_id.parse::<libp2p::PeerId>() else {
        return;
    };
    let Some(frame) = session.next_frame(pcm) else {
        return;
    };
    let _ = swarm.behaviour_mut().call_media.send_request(&peer, frame);
}

pub(super) fn send_call_signal(
    peer_id: &str,
    signal: crate::behavior::CallSignal,
    swarm: &mut Swarm<AppBehaviour>,
) {
    if let Ok(peer) = peer_id.parse::<libp2p::PeerId>() {
        if crate::blocklist::is_blocked(&peer.to_string()) {
            p2plog_debug(format!("Refusing to send to blocked peer {peer_id}"));
            return;
        }
        // See `send_device_binding`: dispatch is fire-and-forget from here;
        // protocol failures surface as `OutboundFailure` behaviour events.
        let _ = swarm
            .behaviour_mut()
            .call_signaling
            .send_request(&peer, signal);
    }
}

/// Send a transient typing state on the dedicated lane. Blocked peers are
/// skipped at the swarm boundary like every other outbound lane.
pub(super) fn send_typing(peer_id: &str, is_typing: bool, swarm: &mut Swarm<AppBehaviour>) {
    if let Ok(peer) = peer_id.parse::<libp2p::PeerId>() {
        if crate::blocklist::is_blocked(&peer.to_string()) {
            p2plog_debug(format!(
                "Refusing to send typing signal to blocked peer {peer_id}"
            ));
            return;
        }
        let _ = swarm
            .behaviour_mut()
            .typing
            .send_request(&peer, crate::behavior::TypingSignal::new(is_typing));
    }
}

/// Fan a reaction change out to every peer that may hold the message (US-008).
/// Blocked peers are skipped at the swarm boundary like every other lane.
pub(super) fn send_reaction(
    peer_ids: &[String],
    signal: &crate::behavior::ReactionSignal,
    swarm: &mut Swarm<AppBehaviour>,
) {
    for peer_id in peer_ids {
        let Ok(peer) = peer_id.parse::<libp2p::PeerId>() else {
            continue;
        };
        if crate::blocklist::is_blocked(&peer.to_string()) {
            p2plog_debug(format!(
                "Refusing to send reaction to blocked peer {peer_id}"
            ));
            continue;
        }
        let _ = swarm
            .behaviour_mut()
            .reactions
            .send_request(&peer, signal.clone());
    }
}
