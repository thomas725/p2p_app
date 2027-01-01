//! JSON envelopes for swarm events, split out of [`super`].
//!
//! The node's event bus is a display transport: Flutter/web receive
//! [`super::SwarmEventJson`] with Rust-rendered notices and typed DTOs. Every
//! builder here is pure, so the event contract is unit-testable without a
//! running swarm. `super::queue_share_command` and the typed
//! `SerializeShareOffer` bridge stay in the parent module.

use super::{SwarmEventJson, mobile_attachment};
use crate::SwarmEvent;

/// Build an event envelope with only `event_type` populated, so match arms
/// only need to set their event-specific fields via struct update syntax.
fn event_with_type(event_type: &str) -> SwarmEventJson {
    SwarmEventJson {
        event_type: event_type.into(),
        ..default_event()
    }
}

pub(super) fn event_to_json(ev: SwarmEvent) -> SwarmEventJson {
    match ev {
        SwarmEvent::GroupMessage(m) => group_message_event_json(m),
        SwarmEvent::GroupInvite {
            group_id,
            inviter_peer,
        } => group_invite_event_json(group_id, inviter_peer),
        SwarmEvent::BroadcastMessage(m) => message_event_json("broadcast", m),
        SwarmEvent::DirectMessage(m) => message_event_json("dm", m),
        SwarmEvent::Typing { peer_id, is_typing } => typing_event_json(peer_id, is_typing),
        SwarmEvent::Reaction { msg_id } => SwarmEventJson {
            msg_id: Some(msg_id),
            ..event_with_type("reaction")
        },
        SwarmEvent::PeerConnected(id) => SwarmEventJson {
            peer_id: Some(id),
            ..event_with_type("peer_connected")
        },
        SwarmEvent::PeerDisconnected { peer_id, at } => disconnected_event_json(peer_id, at),
        SwarmEvent::PeerLookupResult { .. } => peer_lookup_event_json(ev),
        SwarmEvent::FriendRequestIncoming { .. } | SwarmEvent::FriendRequestResolved { .. } => {
            friend_request_event_json(ev)
        }
        SwarmEvent::ListenAddrEstablished(addr) => SwarmEventJson {
            address: Some(addr),
            ..event_with_type("listen_addr")
        },
        SwarmEvent::ExternalAddressAdded(addr) => SwarmEventJson {
            address: Some(addr),
            ..event_with_type("external_address")
        },
        #[cfg(feature = "nat")]
        SwarmEvent::NatStatusChanged(status) => SwarmEventJson {
            content: Some(status),
            ..event_with_type("nat_status")
        },
        #[cfg(feature = "nat")]
        SwarmEvent::HolePunchResult { peer_id, success } => hole_punch_event_json(peer_id, success),
        SwarmEvent::Receipt {
            peer_id,
            ack_for,
            kind,
            ..
        } => SwarmEventJson {
            peer_id: Some(peer_id),
            msg_id: Some(ack_for),
            // Receipt kind rides in `content`: "0" broadcast ack, "1" DM ack,
            // "2" read receipt — frontends parse it to tick confirmed vs seen.
            content: Some(kind.to_string()),
            ..event_with_type("receipt")
        },
        SwarmEvent::PeerDiscovered { peer_id, addresses } => SwarmEventJson {
            peer_id: Some(peer_id),
            address: addresses.first().map(ToString::to_string),
            ..event_with_type("peer_discovered")
        },
        SwarmEvent::PeerExpired { peer_id } => SwarmEventJson {
            peer_id: Some(peer_id),
            ..event_with_type("peer_expired")
        },
        SwarmEvent::DeviceBindingIntro {
            peer_id,
            device_pubkey,
        } => SwarmEventJson {
            peer_id: Some(peer_id),
            device_pubkey: Some(device_pubkey),
            ..event_with_type("device_binding_intro")
        },
        SwarmEvent::DeviceBindingReceived { user_id } => SwarmEventJson {
            content: Some(crate::fmt::device_binding_received_notice(&user_id)),
            ..event_with_type("device_binding_received")
        },
        SwarmEvent::CallInvite { .. }
        | SwarmEvent::CallAccepted { .. }
        | SwarmEvent::CallRejected { .. }
        | SwarmEvent::CallEnded { .. }
        | SwarmEvent::CallMediaFrame { .. } => call_lane_event_json(ev),
        // An attachment finished downloading (files lane §12). `content` is the
        // content address and `nickname` the original filename.
        SwarmEvent::FileReceived {
            peer_id,
            file_id,
            name,
            path: _,
        } => SwarmEventJson {
            peer_id: Some(peer_id),
            content: Some(file_id),
            nickname: Some(name),
            ..event_with_type("file_received")
        },
        SwarmEvent::ShareOffered { .. }
        | SwarmEvent::ShareUpdated { .. }
        | SwarmEvent::ShareRejected { .. } => share_event_json(ev),
    }
}

/// Public-ID lookup results use the canonical Rust-built notice and expose the
/// first dial candidate as the event's `address`.
fn peer_lookup_event_json(ev: SwarmEvent) -> SwarmEventJson {
    match ev {
        SwarmEvent::PeerLookupResult {
            peer_id,
            addresses,
            error,
        } => SwarmEventJson {
            peer_id: Some(peer_id.clone()),
            address: addresses.first().cloned(),
            content: Some(crate::peer_lookup::result_notice(
                &peer_id,
                &addresses,
                error.as_deref(),
            )),
            ..event_with_type("peer_lookup_result")
        },
        other => event_with_type(&format!("unexpected lookup event: {other:?}")),
    }
}

/// Signed friend-request events. The account hint rides along for display while
/// Rust's notice carries the trust label, and the decision's `content` is the
/// canonical `accept` / `decline` token Flutter uses to refresh its roster.
fn friend_request_event_json(ev: SwarmEvent) -> SwarmEventJson {
    match ev {
        SwarmEvent::FriendRequestIncoming {
            request_id,
            peer_id,
            display_label,
            user_id,
            notice,
        } => SwarmEventJson {
            peer_id: Some(peer_id),
            request_id: Some(request_id),
            nickname: display_label,
            user_id,
            notice: Some(notice),
            ..event_with_type("friend_request_incoming")
        },
        SwarmEvent::FriendRequestResolved {
            request_id,
            peer_id,
            display_label,
            accepted,
            notice,
        } => SwarmEventJson {
            peer_id: Some(peer_id),
            request_id: Some(request_id),
            nickname: display_label,
            notice: Some(notice),
            content: Some(if accepted { "accept" } else { "decline" }.to_string()),
            ..event_with_type("friend_request_resolved")
        },
        other => event_with_type(&format!("unexpected friend event: {other:?}")),
    }
}

/// Share-lane events carry a Rust-rendered `notice`; `share_offered` also
/// carries its typed DTO. Both frontends reload from the DB on every other
/// kind, so no event needs a serialized payload in `content`. Kept separate so
/// the main dispatcher stays under the project's per-function lint budget.
fn share_event_json(ev: SwarmEvent) -> SwarmEventJson {
    let notice = crate::shares::event_notice(&ev);
    match ev {
        SwarmEvent::ShareOffered { peer_id, offer } => SwarmEventJson {
            peer_id: Some(peer_id),
            share_offer: Some(offer),
            notice: Some(notice),
            ..event_with_type("share_offered")
        },
        SwarmEvent::ShareUpdated { peer_id, .. } => SwarmEventJson {
            peer_id: Some(peer_id),
            notice: Some(notice),
            ..event_with_type("share_updated")
        },
        SwarmEvent::ShareRejected { peer_id, .. } => SwarmEventJson {
            peer_id: Some(peer_id),
            notice: Some(notice),
            ..event_with_type("share_rejected")
        },
        other => event_with_type(&format!("unexpected share event: {other:?}")),
    }
}

/// Call-signaling and media events. `content` carries the end-to-end `call_id`
/// (and `audio` the decoded PCM), which Dart keys its call screen on alongside
/// `event_type` and `peer_id`.
fn call_lane_event_json(ev: SwarmEvent) -> SwarmEventJson {
    match ev {
        SwarmEvent::CallInvite { call_id, peer_id } => {
            call_event_json("call_invite", call_id, peer_id)
        }
        SwarmEvent::CallAccepted { call_id, peer_id } => {
            call_event_json("call_accepted", call_id, peer_id)
        }
        SwarmEvent::CallRejected { call_id, peer_id } => {
            call_event_json("call_rejected", call_id, peer_id)
        }
        SwarmEvent::CallEnded { call_id, peer_id } => {
            call_event_json("call_ended", call_id, peer_id)
        }
        SwarmEvent::CallMediaFrame {
            call_id,
            peer_id,
            pcm,
        } => SwarmEventJson {
            peer_id: Some(peer_id),
            content: Some(call_id),
            audio: Some(pcm),
            ..event_with_type("call_media")
        },
        other => event_with_type(&format!("unexpected call event: {other:?}")),
    }
}

/// JSON envelope for a lost connection: Rust mints the canonical
/// [`crate::connected::LastConnection`] from the timestamp carried by the
/// swarm event, so both frontends render the same label and local clock even
/// when that peer has already left the roster.
fn disconnected_event_json(peer_id: String, at: f64) -> SwarmEventJson {
    let last_connection = crate::connected::LastConnection::from_epoch(&peer_id, at);
    SwarmEventJson {
        event_type: "peer_disconnected".into(),
        peer_id: Some(peer_id),
        last_connection: Some(last_connection),
        ..default_event()
    }
}

/// JSON envelope for a DM typing signal: `content` is `"start"`/`"stop"`.
fn typing_event_json(peer_id: String, is_typing: bool) -> SwarmEventJson {
    SwarmEventJson {
        event_type: "typing".into(),
        peer_id: Some(peer_id),
        content: Some(if is_typing { "start" } else { "stop" }.to_string()),
        ..default_event()
    }
}

/// JSON envelope for a `DCUtR` hole-punch result: `content` is `"ok"`/`"failed"`.
#[cfg(feature = "nat")]
fn hole_punch_event_json(peer_id: String, success: bool) -> SwarmEventJson {
    SwarmEventJson {
        event_type: "hole_punch".into(),
        peer_id: Some(peer_id),
        content: Some(if success { "ok" } else { "failed" }.to_string()),
        ..default_event()
    }
}

/// JSON envelope shared by all four call-signaling events: the `event_type`
/// distinguishes them, `content` carries the echoed `call_id`, and `peer_id`
/// names the other side.
fn call_event_json(event_type: &str, call_id: String, peer_id: String) -> SwarmEventJson {
    SwarmEventJson {
        event_type: event_type.to_string(),
        peer_id: Some(peer_id),
        content: Some(call_id),
        ..default_event()
    }
}

pub(super) const fn default_event() -> SwarmEventJson {
    SwarmEventJson {
        event_type: String::new(),
        peer_id: None,
        content: None,
        last_connection: None,
        latency: None,
        nickname: None,
        msg_id: None,
        request_id: None,
        user_id: None,
        reply_to: None,
        attachment: None,
        encrypted: false,
        address: None,
        group_id: None,
        device_pubkey: None,
        audio: None,
        notification: None,
        notice: None,
        share_offer: None,
    }
}

/// JSON envelope for broadcast/DM events (the two text-message kinds the Dart
/// chat surfaces persist); the `event_type` distinguishes them.
fn message_event_json(event_type: &str, m: crate::MessageEvent) -> SwarmEventJson {
    let notification = crate::notifications::for_message(
        event_type,
        &m.peer_id,
        m.nickname.as_deref(),
        &m.content,
        None,
    );
    SwarmEventJson {
        event_type: event_type.to_string(),
        peer_id: Some(m.peer_id),
        content: Some(m.content),
        last_connection: None,
        latency: m.latency,
        nickname: m.nickname,
        msg_id: m.msg_id,
        request_id: None,
        user_id: None,
        reply_to: m.reply_to,
        attachment: m.attachment.map(mobile_attachment),
        encrypted: m.encrypted,
        address: None,
        group_id: None,
        device_pubkey: None,
        audio: None,
        notification,
        notice: None,
        share_offer: None,
    }
}

/// JSON envelope for group chat events; `group_id` names the room.
fn group_message_event_json(m: crate::GroupMessageEvent) -> SwarmEventJson {
    let notification = crate::notifications::for_message(
        "group_message",
        &m.peer_id,
        m.nickname.as_deref(),
        &m.content,
        Some(&m.group_id),
    );
    SwarmEventJson {
        event_type: "group_message".into(),
        peer_id: Some(m.peer_id),
        content: Some(m.content),
        nickname: m.nickname,
        msg_id: m.msg_id,
        request_id: None,
        user_id: None,
        reply_to: m.reply_to,
        group_id: Some(m.group_id),
        notification,
        ..default_event()
    }
}

/// JSON envelope for group invite events.
fn group_invite_event_json(group_id: String, inviter_peer: String) -> SwarmEventJson {
    SwarmEventJson {
        event_type: "group_invite".into(),
        peer_id: Some(inviter_peer),
        group_id: Some(group_id),
        ..default_event()
    }
}
