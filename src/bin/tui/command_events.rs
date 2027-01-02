//! Inbound swarm-event routing, split out of `command_processor`.
//!
//! [`process_swarm_event`] fans a single event out to one focused async
//! handler. Handlers own the `SharedState` locking and any `SwarmCommand`
//! sends; the pure mutations they apply live in [`super::event_appliers`].
//! Keeping the dispatcher separate from the event loop lets each stay small.

use super::event_appliers::{
    add_peer_to_state_list, apply_group_message_to_state, apply_peer_connected_count,
    apply_peer_disconnected_count, apply_receipt_to_state, handle_incoming_message,
    note_received_nickname, queue_notification, upsert_peer_last_seen,
};
use super::state::{CallMediaStatus, SharedState};
use p2p_app::{CallSignalKind, SwarmCommand, SwarmEvent, p2plog_debug, p2plog_error};
use tokio::sync::mpsc;

/// Processes network (swarm) events and updates application state
pub(super) async fn process_swarm_event(
    swarm_event: SwarmEvent,
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
) {
    match swarm_event {
        SwarmEvent::BroadcastMessage(msg) => {
            let mut s = state.lock().await;
            handle_incoming_message(&mut s, msg, false);
            drop(s);
        }
        SwarmEvent::DirectMessage(msg) => {
            handle_incoming_dm(state, swarm_cmd_tx, msg).await;
        }
        SwarmEvent::GroupMessage(msg) => handle_group_message(state, msg).await,
        SwarmEvent::GroupInvite {
            group_id,
            inviter_peer,
        } => handle_group_invite(state, swarm_cmd_tx, group_id, inviter_peer).await,
        SwarmEvent::Receipt { .. } => handle_receipt_event(swarm_event, state).await,
        SwarmEvent::Typing { peer_id, is_typing } => {
            let mut s = state.lock().await;
            s.receive_typing(&peer_id, is_typing);
            drop(s);
        }
        SwarmEvent::Reaction { msg_id } => handle_reaction_event(state, msg_id).await,
        SwarmEvent::PeerConnected(peer_id) => {
            handle_peer_connected(state, peer_id).await;
        }
        SwarmEvent::PeerDisconnected { peer_id, at } => {
            handle_peer_disconnected(state, peer_id, at).await;
        }
        SwarmEvent::ListenAddrEstablished(_) | SwarmEvent::ExternalAddressAdded(_) => {
            handle_log_only_event(swarm_event);
        }
        #[cfg(feature = "nat")]
        SwarmEvent::NatStatusChanged(_) | SwarmEvent::HolePunchResult { .. } => {
            handle_log_only_event(swarm_event);
        }
        SwarmEvent::PeerDiscovered { peer_id, .. } => {
            let mut s = state.lock().await;
            super::event_appliers::apply_peer_discovered_state(&mut s, &peer_id);
            drop(s);
        }
        SwarmEvent::PeerExpired { .. } => handle_log_only_event(swarm_event),
        SwarmEvent::DeviceBindingIntro {
            peer_id,
            device_pubkey,
        } => handle_device_binding_intro(state, peer_id, device_pubkey).await,
        SwarmEvent::DeviceBindingReceived { user_id } => {
            handle_device_binding_received(state, user_id).await;
        }
        SwarmEvent::CallInvite { .. }
        | SwarmEvent::CallAccepted { .. }
        | SwarmEvent::CallRejected { .. }
        | SwarmEvent::CallEnded { .. } => {
            handle_call_signal_event(state, swarm_cmd_tx, swarm_event).await;
        }
        SwarmEvent::CallMediaFrame { call_id, pcm, .. } => {
            // The frame counter is the transport-level signal in every build;
            // with `tui-audio` the same PCM also feeds the speaker adapter.
            let mut s = state.lock().await;
            if s.call_session
                .as_ref()
                .is_some_and(|session| session.is_active() && session.call_id == call_id)
                && pcm.len() == p2p_app::call_media::SAMPLES_PER_FRAME
            {
                s.call_media.frames_received = s.call_media.frames_received.saturating_add(1);
                s.call_audio.play(&pcm);
            }
        }
        SwarmEvent::PeerLookupResult {
            peer_id,
            addresses,
            error,
        } => handle_peer_lookup_result(state, &peer_id, &addresses, error.as_deref()).await,
        SwarmEvent::FriendRequestIncoming {
            request_id,
            peer_id,
            display_label,
            user_id: _,
            notice,
        } => {
            handle_friend_request_incoming(state, request_id, peer_id, display_label, notice).await;
        }
        SwarmEvent::FriendRequestResolved {
            request_id,
            peer_id,
            display_label: _,
            accepted,
            notice,
        } => {
            handle_friend_request_resolved(state, &request_id, &peer_id, accepted, notice).await;
        }
        SwarmEvent::FileReceived { .. } => handle_log_only_event(swarm_event),
        SwarmEvent::ShareOffered { .. }
        | SwarmEvent::ShareUpdated { .. }
        | SwarmEvent::ShareRejected { .. } => handle_share_event(state, swarm_event).await,
    }
}

/// Route the four call-signaling events through one session handler. Split out
/// of the main dispatcher so both stay inside the project's line budget.
async fn handle_call_signal_event(
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    ev: SwarmEvent,
) {
    let (kind, call_id, peer_id) = match ev {
        SwarmEvent::CallInvite { call_id, peer_id } => (CallSignalKind::Invite, call_id, peer_id),
        SwarmEvent::CallAccepted { call_id, peer_id } => (CallSignalKind::Accept, call_id, peer_id),
        SwarmEvent::CallRejected { call_id, peer_id } => (CallSignalKind::Reject, call_id, peer_id),
        SwarmEvent::CallEnded { call_id, peer_id } => (CallSignalKind::End, call_id, peer_id),
        other => {
            p2plog_error(format!("unexpected call event: {other:?}"));
            return;
        }
    };
    handle_call_event(state, swarm_cmd_tx, kind, &call_id, &peer_id).await;
}

/// Events that only write a log line (no state mutation, no command). Keeping
/// them together shrinks the main dispatcher without changing what the Log tab
/// shows; the file-received wording stays owned by `log_file_received_event`.
fn handle_log_only_event(ev: SwarmEvent) {
    match ev {
        SwarmEvent::ListenAddrEstablished(addr) => {
            p2plog_debug(format!("Listening on: {addr}"));
        }
        SwarmEvent::ExternalAddressAdded(addr) => {
            p2plog_debug(format!("External address: {addr}"));
        }
        #[cfg(feature = "nat")]
        SwarmEvent::NatStatusChanged(status) => {
            p2plog_debug(format!("NAT status: {status}"));
        }
        #[cfg(feature = "nat")]
        SwarmEvent::HolePunchResult { peer_id, success } => {
            p2plog_debug(format!(
                "Hole punch with {peer_id}: {}",
                if success { "established" } else { "failed" }
            ));
        }
        SwarmEvent::PeerExpired { peer_id } => {
            p2plog_debug(format!("Peer expired: {peer_id}"));
        }
        SwarmEvent::FileReceived { .. } => log_file_received_event(ev),
        other => p2plog_error(format!("unexpected log-only event: {other:?}")),
    }
}

/// Close a completed lookup. A failed query reopens the prompt with the exact
/// submitted ID so the user can correct it; the popup carries Rust's canonical
/// result line in both cases.
pub(super) async fn handle_peer_lookup_result(
    state: &SharedState,
    peer_id: &str,
    addresses: &[String],
    error: Option<&str>,
) {
    let mut s = state.lock().await;
    // A result belongs to exactly one armed query. A cancelled or late result
    // must not reopen an unrelated prompt or overwrite the active popup.
    let Some(query) = s.pending_peer_lookup.clone() else {
        return;
    };
    if !p2p_app::peer_lookup::result_matches_query(&query, peer_id) {
        return;
    }
    s.pending_peer_lookup = None;
    if error.is_some() {
        s.begin_peer_lookup(&query);
    } else if !addresses.is_empty() {
        s.set_last_peer_lookup(peer_id.to_string());
    }
    s.popup = Some(p2p_app::peer_lookup::result_notice(
        peer_id, addresses, error,
    ));
}

/// Surface a verified invite as an explicit single-slot prompt. The swarm
/// handler already checked the signature and stored the invite; no contact row
/// exists until the user answers.
async fn handle_friend_request_incoming(
    state: &SharedState,
    request_id: String,
    peer_id: String,
    display_label: Option<String>,
    notice: String,
) {
    let mut s = state.lock().await;
    s.enqueue_friend_request(request_id, peer_id, display_label, notice);
    drop(s);
}

/// Show the Rust-built decision notice; an accept already persisted the contact
/// in the swarm handler, so the roster can be rebuilt from the canonical store.
async fn handle_friend_request_resolved(
    state: &SharedState,
    request_id: &str,
    peer_id: &str,
    accepted: bool,
    notice: String,
) {
    let mut s = state.lock().await;
    s.clear_friend_request_prompt(request_id);
    s.popup = Some(notice);
    if accepted {
        s.refresh_my_user();
        if !s.peers.iter().any(|p| p.peer_id == peer_id) {
            let now = p2p_app::now_timestamp();
            add_peer_to_state_list(&mut s, peer_id, &now, &now);
        }
        s.resort_peers();
    }
}

fn log_file_received_event(ev: SwarmEvent) {
    let SwarmEvent::FileReceived {
        peer_id,
        file_id,
        name,
        path,
    } = ev
    else {
        return;
    };
    p2plog_debug(format!(
        "Received file {name} ({file_id}) from {peer_id} at {path}"
    ));
}

/// Share events refresh the read-only Shares tab and leave a visible notice.
/// The core already applied any downloaded manifest before the event was
/// emitted, so this is a notification plus a re-read of the canonical store —
/// never a second apply. The wording comes from the canonical Rust formatter
/// shared with Flutter and the web event envelope.
async fn handle_share_event(state: &SharedState, ev: SwarmEvent) {
    let notice = p2p_app::shares::event_notice(&ev);
    let mut s = state.lock().await;
    // An offer is untrusted metadata and is not persisted until the user
    // accepts it. Keep it keyed by announcing peer so one peer cannot replace
    // another peer's row with the same share id.
    if let SwarmEvent::ShareOffered { peer_id, offer } = &ev {
        s.record_discovered_share(peer_id.clone(), offer.clone());
    }
    s.share_event_notice = Some(notice.clone());
    s.reload_shares();
    drop(s);
    p2plog_debug(notice);
}

/// Refresh the aggregated reactions for a message after a live event. Fetching
/// through the canonical store keeps this identical to a history load and needs
/// no summary shape duplicated in the event envelope.
async fn handle_reaction_event(state: &SharedState, msg_id: String) {
    let Ok(summaries) = p2p_app::reactions::summaries_for(&msg_id) else {
        return;
    };
    let mut s = state.lock().await;
    s.reactions.insert(msg_id, summaries);
}

/// Route a remote call-signaling event into the single `call_session` slot.
/// An `invite` is adopted only while idle — a settled (ended) session never
/// blocks a fresh ring. A live one actively declines any *other* call (one
/// call at a time) by sending `reject` so the other caller stops ringing,
/// matching Flutter's `_handleCallInvite`. A retransmit of the active call's
/// own id is a no-op: rejecting it would abandon our own live call and desync
/// both sides. `accept`/`reject`/`end` transition the matching session, and
/// the slot is dropped once it settles so the caller can ring again.
async fn handle_call_event(
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    kind: CallSignalKind,
    call_id: &str,
    peer_id: &str,
) {
    // Decide under the lock, send after dropping it — never await with the
    // state guard held (significant-drop-tightening + no lock across a send).
    let mut decline_foreign = false;
    let mut accepted_now = false;
    let mut s = state.lock().await;
    let mut settled = false;
    match kind {
        CallSignalKind::Invite => {
            let active = s
                .call_session
                .as_ref()
                .filter(|session| session.is_active())
                .map(|session| session.call_id.clone());
            if let Some(active_id) = active {
                decline_foreign = active_id != call_id;
            } else {
                s.call_session = Some(p2p_app::CallSession::incoming(call_id, peer_id));
                s.call_media = CallMediaStatus::default();
            }
        }
        _ => {
            if let Some(session) = s.call_session.as_mut() {
                let was_in_call = session.state == p2p_app::CallState::InCall;
                let matched =
                    session.on_signal(&p2p_app::CallSignal::new(kind, call_id.to_string()));
                accepted_now = matched
                    && kind == CallSignalKind::Accept
                    && !was_in_call
                    && session.state == p2p_app::CallState::InCall;
                settled = !session.is_active();
            }
        }
    }
    if settled {
        s.call_session = None;
        s.call_media = CallMediaStatus::default();
        s.call_audio.stop();
    }
    drop(s);

    // The callee only opens its media session after accepting locally; the
    // caller opens it here on the peer's `accept`, mirroring the Flutter path.
    if accepted_now {
        let _ = swarm_cmd_tx
            .send(SwarmCommand::StartCallMedia {
                call_id: call_id.to_owned(),
                peer_id: peer_id.to_owned(),
            })
            .await;
        let s = state.lock().await;
        s.call_audio.start(call_id, peer_id, swarm_cmd_tx);
        drop(s);
    }

    if decline_foreign {
        let _ = swarm_cmd_tx
            .send(SwarmCommand::SendCallSignal {
                peer_id: peer_id.to_string(),
                signal: Box::new(p2p_app::CallSignal::new(
                    CallSignalKind::Reject,
                    call_id.to_string(),
                )),
            })
            .await;
    }

    p2plog_debug(match kind {
        CallSignalKind::Invite => format!("Incoming call {call_id} from {peer_id}"),
        CallSignalKind::Accept => format!("Call {call_id} accepted by {peer_id}"),
        CallSignalKind::Reject => format!("Call {call_id} declined by {peer_id}"),
        CallSignalKind::End => format!("Call {call_id} ended with {peer_id}"),
    });
}

/// Incoming group message: display-name cache + per-group chat state render.
pub(super) async fn handle_group_message(state: &SharedState, msg: p2p_app::GroupMessageEvent) {
    let mut s = state.lock().await;
    if let Some(n) = msg.nickname.as_deref() {
        note_received_nickname(&mut s, &msg.peer_id, n);
    }
    if msg.is_nickname_only() {
        upsert_peer_last_seen(&mut s, &msg.peer_id, chrono::Utc::now().naive_utc());
        s.resort_peers();
        return;
    }
    let sender_display =
        p2p_app::peer_display_name(&msg.peer_id, &s.local_nicknames, &s.received_nicknames);
    let body = p2p_app::files::render_message_body(&msg.content, msg.attachment.as_ref());
    apply_group_message_to_state(
        &mut s,
        &msg.group_id,
        &body,
        &msg.peer_id,
        msg.msg_id,
        msg.reply_to.as_ref(),
    );
    queue_notification(
        &mut s,
        "group_message",
        &msg.peer_id,
        msg.nickname.as_deref(),
        &msg.content,
        Some(&msg.group_id),
    );
    s.reload_group_summaries();
    drop(s);
    p2plog_debug(format!(
        "Group message from {sender_display}: {}",
        msg.content
    ));
}

async fn set_popup(state: &SharedState, message: String) {
    let mut s = state.lock().await;
    s.popup = Some(message);
}

/// A group invite materializes our local membership, then subscribes the swarm
/// to the group so its traffic arrives (mirrors mobile's `accept_group_invite`;
/// without the subscribe, incoming group messages never arrive).
pub(super) async fn handle_group_invite(
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    group_id: String,
    inviter_peer: String,
) {
    let (sender_display, local_peer_id) = {
        let s = state.lock().await;
        (
            p2p_app::peer_display_name(&inviter_peer, &s.local_nicknames, &s.received_nicknames),
            s.local_peer_id.clone(),
        )
    };

    // An invite only carries a `group_id`, so materialize the group row first
    // (display_name = group_id when the canonical name isn't known;
    // idempotent for a group we already joined by name) — `group_members`
    // references `groups`, and the group must show up in the Groups tab.
    if let Err(err) = p2p_app::groups::ensure_group_for_invite(&group_id) {
        p2plog_error(format!("Failed to accept group invite {group_id}: {err}"));
        set_popup(
            state,
            p2p_app::fmt::group_invite_failed_notice(&err.to_string()),
        )
        .await;
        return;
    }
    if let Err(err) = p2p_app::groups::record_group_member(&group_id, &local_peer_id) {
        p2plog_error(format!(
            "Failed to record group membership {group_id}: {err}"
        ));
        set_popup(
            state,
            p2p_app::fmt::group_invite_failed_notice(&err.to_string()),
        )
        .await;
        return;
    }
    let display_name = p2p_app::groups::find_group(&group_id)
        .ok()
        .flatten()
        .map_or_else(|| group_id.clone(), |g| g.display_name);

    // The Groups tab renders from this cached list, not a database query per
    // frame. Reload it now so the invited group is visible immediately
    // (Flutter refreshes its group list in the same accept path).
    {
        let mut s = state.lock().await;
        s.reload_group_summaries();
    }

    if swarm_cmd_tx
        .send(SwarmCommand::SubscribeGroup {
            group_id: group_id.clone(),
        })
        .await
        .is_err()
    {
        let err = "failed to subscribe group (node not running)";
        p2plog_error(format!("Failed to subscribe to invited group {group_id}"));
        set_popup(state, p2p_app::fmt::group_invite_failed_notice(err)).await;
        return;
    }

    p2plog_debug(format!(
        "Accepted join {group_id} invited by {sender_display}",
    ));
    set_popup(state, p2p_app::fmt::group_joined_notice(&display_name)).await;
}

/// Apply one inbound DM. Read receipts (opt-in, kind 2): when the message
/// lands while its conversation tab is open, the newest row has been seen and
/// the receipt command is queued (the privacy toggle gates the actual send).
async fn handle_incoming_dm(
    state: &SharedState,
    swarm_cmd_tx: &mpsc::Sender<SwarmCommand>,
    msg: p2p_app::MessageEvent,
) {
    let seen_candidate = (msg.peer_id.clone(), msg.msg_id.clone());
    let mut s = state.lock().await;
    let tab_is_this_dm = matches!(
        s.dynamic_tabs.tab_index_to_content(s.active_tab),
        p2p_app::tui_tabs::TabContent::Direct(ref peer) if *peer == seen_candidate.0
    );
    handle_incoming_message(&mut s, msg, true);
    drop(s);
    if tab_is_this_dm
        && let Some(msg_id) = seen_candidate.1
        && p2p_app::settings::read_receipts_enabled()
    {
        let _ = swarm_cmd_tx
            .send(SwarmCommand::SendSeenReceipt {
                peer_id: seen_candidate.0,
                msg_id,
            })
            .await;
    }
}

/// Receipt ack or read receipt: destructure and delegate. The event's kind
/// is authoritative (0 broadcast ack, 1 DM ack, 2 read receipt).
async fn handle_receipt_event(swarm_event: SwarmEvent, state: &SharedState) {
    if let SwarmEvent::Receipt {
        peer_id,
        ack_for,
        kind,
        ..
    } = swarm_event
    {
        handle_receipt(state, peer_id, ack_for, kind).await;
    }
}

/// Receipt ack or read receipt: update the in-memory reply state, then persist
/// it to the DB. The event's `kind` is authoritative (0 broadcast ack, 1 DM
/// ack, 2 DM read receipt, 3 group delivery ack, 4 group read receipt); a
/// read implies delivery, so reads tick the confirmed marker too, and DM
/// reads land in the `dm_seen` set that drives the "(seen)" suffix.
pub(super) async fn handle_receipt(
    state: &SharedState,
    peer_id: String,
    ack_for: String,
    kind: i32,
) {
    let mut s = state.lock().await;
    let at = p2p_app::current_timestamp();

    match kind {
        p2p_app::messages::RECEIPT_KIND_DELIVERY_DM | p2p_app::messages::RECEIPT_KIND_SEEN => {
            apply_receipt_to_state(&mut s, &ack_for, &peer_id, at, true);
            if kind == p2p_app::messages::RECEIPT_KIND_SEEN {
                s.dm_seen.insert(ack_for.clone());
            }
        }
        p2p_app::messages::RECEIPT_KIND_DELIVERY_GROUP
        | p2p_app::messages::RECEIPT_KIND_SEEN_GROUP => {
            super::event_appliers::apply_group_receipt_to_state(&mut s, &ack_for);
        }
        _ => {
            apply_receipt_to_state(&mut s, &ack_for, &peer_id, at, false);
        }
    }
    drop(s);
    let _ = p2p_app::save_receipt(&ack_for, &peer_id, kind, at);
}

/// Freshly-connected peer: update connection bookkeeping and feed the
/// peer-session history used for `get_network_size()`.
///
/// Confirmed `p2p_app` peers are saved/greeted by the swarm identify handler;
/// raw `PeerConnected` also fires for random public-DHT nodes.
async fn handle_peer_connected(state: &SharedState, peer_id: String) {
    let count = {
        let mut s = state.lock().await;
        let count = apply_peer_connected_count(&mut s);
        p2plog_debug(format!("Peer connected: {peer_id} (total: {count})"));
        let preferred = s.selected_share_device_id();
        s.connected.on_peer_connected(peer_id);
        s.clamp_share_device_selection(preferred.as_deref());
        drop(s);
        count
    };

    // Feed the peer-session history used for `get_network_size()`.
    let _ = p2p_app::peers::record_peer_session(i32::try_from(count).unwrap_or(i32::MAX));
}

/// Peer disconnect: count-down + connected-overlay bookkeeping, and feed the
/// peer-session history used for `get_network_size()`. The timestamp is minted
/// once by the swarm handler and carried on the event, so both frontends agree.
async fn handle_peer_disconnected(state: &SharedState, peer_id: String, at: f64) {
    let count = {
        let mut s = state.lock().await;
        let count = apply_peer_disconnected_count(&mut s);
        let preferred = s.selected_share_device_id();
        s.connected.on_peer_disconnected(&peer_id, at);
        s.clear_typing(&peer_id);
        s.clamp_share_device_selection(preferred.as_deref());
        count
    };
    p2plog_debug(format!("Peer disconnected: {peer_id} (total: {count})"));

    // Feed the peer-session history used for `get_network_size()`.
    let _ = p2p_app::peers::record_peer_session(i32::try_from(count).unwrap_or(i32::MAX));
}

/// Device-binding intro: surface it as an explicit prompt for the account
/// holder (never auto-mint) — accepting mints a signed claim via the 'a' key
/// path in the input processor; a single-slot prompt drops a second one.
async fn handle_device_binding_intro(state: &SharedState, peer_id: String, device_pubkey: Vec<u8>) {
    let mut s = state.lock().await;
    if s.device_binding_prompt.is_none() {
        s.device_binding_prompt = Some(super::state::DeviceBindingPrompt {
            device_id: peer_id,
            device_pubkey,
        });
    } else {
        p2plog_debug("Device-binding intro dropped: a prompt is already active".to_string());
    }
    drop(s);
}

/// Our install was bound into a foreign user: confirm via popup and re-resolve
/// the identity and roster shown by the UI.
async fn handle_device_binding_received(state: &SharedState, user_id: String) {
    p2plog_debug(format!("This device was bound into user {user_id}"));
    let mut s = state.lock().await;
    s.popup = Some(p2p_app::fmt::device_binding_received_notice(&user_id));
    s.refresh_my_user();
    s.resort_peers();
}
