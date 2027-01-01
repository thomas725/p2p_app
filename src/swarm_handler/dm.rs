//! Direct-message lane: sealed bodies, control/ack handling, the outbox and
//! the dispatch-dedup marker, split out of [`super`].
//!
//! The DM lane is the one place where store-and-forward, end-to-end sealing and
//! replay dedup meet, so it lives apart from the broadcast/group handlers.
//! `crate::e2e` and `crate::dm_outbox` own the crypto and persistence policy;
//! this file only sequences them on the swarm loop.

use super::AppBehaviour;
use crate::file_transfer::maybe_start_fetch;
use crate::types::SwarmEvent;
use crate::{current_timestamp, p2plog_debug, p2plog_info};
use libp2p::swarm::Swarm;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::mpsc;

/// Open a sealed DM body (US-042) before any control check. Returns `true`
/// when the request carried a valid envelope whose plaintext fields were
/// restored into `request`; `false` means the request was never sealed.
///
/// Error means a malformed/foreign envelope: the caller acks and drops it so it
/// never reaches a frontend.
fn open_encrypted_request(request: &mut crate::DirectMessage) -> color_eyre::Result<bool> {
    let Some(envelope) = request.encrypted.take() else {
        return Ok(false);
    };
    let opened = crate::e2e::open_incoming(request.msg_id.as_deref(), &envelope)?;
    request.content = opened.content;
    request.nickname = opened.nickname;
    request.attachment = opened.attachment;
    request.reply_to = opened.reply_to;
    Ok(true)
}

/// Dispatch the empty-content control paths of an incoming DM: a delivery
/// receipt (`ack_for`), a nickname-only greeting, or an empty message with
/// neither (dropped). Called only when the body is empty and carries no
/// attachment, so an attachment-only DM never takes this path.
async fn handle_empty_dm_control(
    request: &crate::DirectMessage,
    peer_id_str: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
) {
    if let Some(ack_for) = &request.ack_for {
        let _ = event_tx
            .send(SwarmEvent::Receipt {
                peer_id: peer_id_str.to_string(),
                ack_for: ack_for.clone(),
                kind: crate::messages::RECEIPT_KIND_DELIVERY_DM,
                received_at: request.received_at,
            })
            .await;
    } else if let Some(seen_for) = &request.seen_for {
        // Read receipt (kind 2, opt-in): the peer viewed a message it received
        // from us. Surface it as a `Receipt` event the frontends persist and
        // render as "seen"; nothing is stored as a chat row here.
        let _ = event_tx
            .send(SwarmEvent::Receipt {
                peer_id: peer_id_str.to_string(),
                ack_for: seen_for.clone(),
                kind: crate::messages::RECEIPT_KIND_SEEN,
                received_at: request.received_at,
            })
            .await;
    } else if request.nickname.is_some() {
        // Nickname-only DM: the empty-content exchange we send on connect (and
        // that the peer echoes). Deliver it as an empty `DirectMessage` so the
        // receiving frontend records the announced nickname (and touches the
        // peer's last-seen) without persisting a chat message.
        let _ = event_tx
            .send(SwarmEvent::DirectMessage(crate::MessageEvent {
                content: String::new(),
                peer_id: peer_id_str.to_string(),
                latency: Some(crate::format_latency(request.sent_at, SystemTime::now())),
                nickname: request.nickname.clone(),
                msg_id: None,
                attachment: None,
                encrypted: false,
                reply_to: None,
            }))
            .await;
    } else {
        p2plog_debug("Dropped empty DM with no ack_for, seen_for or nickname".to_string());
    }
}

/// Ack a DM request so the sender can clear its outbox row, closing the
/// one-shot response channel. Every inbound DM path answers exactly once.
fn send_dm_ack(
    swarm: &mut Swarm<AppBehaviour>,
    channel: libp2p::request_response::ResponseChannel<crate::DirectMessage>,
    ack_for: Option<String>,
) {
    let response = make_ack_dm("ok".to_string(), ack_for);
    let _ = swarm
        .behaviour_mut()
        .request_response
        .send_response(channel, response);
}

/// Route one persisted-worthy DM to the frontends. Group traffic goes to the
/// group topic (or becomes an invite when we are not a member); everything
/// else is a direct-message event.
async fn dispatch_incoming_dm(
    request: crate::DirectMessage,
    peer_id_str: String,
    local_peer: String,
    encrypted: bool,
    event_tx: &mpsc::Sender<SwarmEvent>,
) {
    let msg_id = request.msg_id;
    let latency = Some(crate::format_latency(request.sent_at, SystemTime::now()));
    if let Some(group_id) = request.group_id {
        if crate::groups::is_group_member(&group_id, &local_peer).unwrap_or(false) {
            let _ = event_tx
                .send(SwarmEvent::GroupMessage(crate::GroupMessageEvent {
                    group_id,
                    content: request.content,
                    peer_id: peer_id_str,
                    nickname: request.nickname,
                    msg_id,
                    attachment: request.attachment,
                    reply_to: request.reply_to,
                }))
                .await;
        } else {
            let _ = event_tx
                .send(SwarmEvent::GroupInvite {
                    group_id,
                    inviter_peer: peer_id_str,
                })
                .await;
        }
    } else {
        let _ = event_tx
            .send(SwarmEvent::DirectMessage(crate::MessageEvent {
                content: request.content,
                peer_id: peer_id_str,
                latency,
                nickname: request.nickname,
                msg_id,
                attachment: request.attachment,
                encrypted,
                reply_to: request.reply_to,
            }))
            .await;
    }
}

/// (peer, `msg_id`) markers for DMs already dispatched to a frontend, with the
/// dispatch time. The `incoming_dm_exists` DB check happens before dispatch,
/// but the frontend persists asynchronously after receiving the event; a
/// store-and-forward replay arriving in that window passes the DB check again
/// and renders twice (the `messages` table has no unique `(peer, msg_id)` key).
/// Marking at dispatch time — inside the single-threaded swarm loop — makes the
/// check-and-mark atomic; the marker is only needed until the frontend has had
/// time to persist, after which the DB dedup takes over and the marker is pruned.
#[derive(Default)]
pub(super) struct DispatchedDms(HashMap<(String, String), Instant>);

impl DispatchedDms {
    /// Returns `true` if this `(peer, msg_id)` was already dispatched. Otherwise
    /// records it at `now` and returns `false`.
    pub(super) fn mark(&mut self, peer_id: &str, msg_id: &str, now: Instant) -> bool {
        self.0
            .insert((peer_id.to_string(), msg_id.to_string()), now)
            .is_some()
    }

    /// Drop markers older than `ttl` so the set stays bounded. A message whose
    /// marker is gone is either long persisted (DB dedup still catches a replay)
    /// or was never a real message; either way it needs no in-memory guard.
    pub(super) fn prune(&mut self, now: Instant, ttl: Duration) {
        self.0
            .retain(|_, dispatched| now.saturating_duration_since(*dispatched) <= ttl);
    }
}

static DISPATCHED_DMS: OnceLock<Mutex<DispatchedDms>> = OnceLock::new();

/// How long a dispatch marker is kept before the flush tick prunes it. Two
/// flush intervals comfortably exceed the time for a frontend to persist an
/// event while still bounding the set to recently seen messages.
const DM_DISPATCH_MARKER_TTL: Duration = Duration::from_secs(60);

fn dispatched_dms() -> &'static Mutex<DispatchedDms> {
    DISPATCHED_DMS.get_or_init(|| Mutex::new(DispatchedDms::default()))
}

/// Atomically check-and-mark an incoming DM as dispatched. Returns `true` when
/// it is a replay of one already dispatched (and must therefore be dropped).
fn dm_already_dispatched(peer_id: &str, msg_id: &str) -> bool {
    dispatched_dms()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .mark(peer_id, msg_id, Instant::now())
}

/// Handle one inbound DM request: open a sealed body, drop control/replay
/// traffic, dispatch real messages, start any attachment pull, and ack once.
async fn handle_dm_request(
    mut request: crate::DirectMessage,
    peer: &libp2p::PeerId,
    peer_id_str: String,
    channel: libp2p::request_response::ResponseChannel<crate::DirectMessage>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    // US-042: open a sealed body *before* any control check — the plaintext
    // fields of an envelope are deliberately empty. A malformed/foreign
    // envelope is acked (so it is not retransmitted) and never reaches a UI.
    let encrypted = match open_encrypted_request(&mut request) {
        Ok(encrypted) => encrypted,
        Err(e) => {
            p2plog_debug(format!("Dropped sealed DM we could not open: {e}"));
            send_dm_ack(swarm, channel, request.msg_id);
            return;
        }
    };
    // Attachment-only and reply-only DMs are real messages despite empty
    // content (files lane §12 / US-006): a reply's quote snapshot is user
    // content, so the nickname/greeting paths only apply when neither rides.
    if request.content.trim().is_empty()
        && request.attachment.is_none()
        && request.reply_to.is_none()
    {
        handle_empty_dm_control(&request, &peer_id_str, event_tx).await;
        send_dm_ack(swarm, channel, request.msg_id);
        return;
    }
    // Store-and-forward: a reconnect replay can deliver the same sealed
    // envelope twice. Drop a DM we already persisted but still ack it.
    // `dm_already_dispatched` also marks this id as in-flight, closing the
    // window between this check and the frontend's async persist: a replay in
    // that window is caught by the marker before the DB row exists. Short-circuit
    // means a DB-confirmed duplicate is never marked, and a fresh id is marked
    // exactly once before dispatch.
    if let Some(id) = request.msg_id.clone()
        && (crate::messages::incoming_dm_exists(&peer_id_str, &id)
            || dm_already_dispatched(&peer_id_str, &id))
    {
        p2plog_debug(format!("Dropped duplicate DM {id} from {peer_id_str}"));
        send_dm_ack(swarm, channel, Some(id));
        return;
    }
    let ack_for = request.msg_id.clone();
    let attachment = request.attachment.clone();
    let local_peer = swarm.local_peer_id().to_string();
    dispatch_incoming_dm(request, peer_id_str, local_peer, encrypted, event_tx).await;
    // Attachments (files lane §12) are pulled from the sender of the DM — the
    // peer that has the blob staged to serve it.
    if let Some(attachment) = attachment.as_ref() {
        maybe_start_fetch(peer, attachment, swarm);
    }
    send_dm_ack(swarm, channel, ack_for);
}

/// Send an opt-in read receipt ("seen") for `msg_id` to its original sender on
/// the DM lane. Fire-and-forget: control DMs never enter the outbox, so an
/// offline peer simply never learns (acceptable for read receipts). Like every
/// outbound lane, a blocked peer is skipped at the swarm boundary.
pub(super) fn send_seen_receipt(peer_id: &str, msg_id: &str, swarm: &mut Swarm<AppBehaviour>) {
    let Ok(peer) = peer_id.parse::<libp2p::PeerId>() else {
        p2plog_debug(format!("Seen receipt for unparseable peer {peer_id}"));
        return;
    };
    if crate::blocklist::is_blocked(peer_id) {
        p2plog_debug(format!(
            "Refusing to send seen receipt to blocked peer {peer_id}"
        ));
        return;
    }
    // No `msg_id`: the auto-ack for this control DM must not surface as a
    // phantom receipt on the reader's side (same rule as the greeting).
    let dm = crate::behavior::DirectMessage {
        content: String::new(),
        timestamp: chrono::Utc::now().timestamp(),
        seen_for: Some(msg_id.to_string()),
        ..crate::behavior::DirectMessage::default()
    };
    let _ = swarm
        .behaviour_mut()
        .request_response
        .send_request(&peer, dm);
}

/// Handle an ack from the recipient: clear the outbox row and notify the UI.
async fn handle_dm_response(
    response: crate::DirectMessage,
    peer_id_str: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
) {
    if let Some(ack_for) = response.ack_for {
        // Store-and-forward: the recipient confirmed receipt, so the sealed
        // envelope is no longer needed. Best-effort — a missing row (e.g. a
        // broadcast receipt) is a harmless no-op.
        if let Err(e) = crate::dm_outbox::remove(peer_id_str, &ack_for) {
            p2plog_debug(format!("Failed to clear outbox row for ack {ack_for}: {e}"));
        }
        let _ = event_tx
            .send(SwarmEvent::Receipt {
                peer_id: peer_id_str.to_string(),
                ack_for,
                kind: crate::messages::RECEIPT_KIND_DELIVERY_DM,
                received_at: response.received_at,
            })
            .await;
    }
}

pub(super) async fn handle_request_response(
    message: libp2p::request_response::Message<crate::DirectMessage, crate::DirectMessage>,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let peer_id_str = peer.to_string();
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            handle_dm_request(request, &peer, peer_id_str, channel, event_tx, swarm).await;
        }
        libp2p::request_response::Message::Response { response, .. } => {
            handle_dm_response(response, &peer_id_str, event_tx).await;
        }
    }
}

pub(super) fn make_ack_dm(content: String, ack_for: Option<String>) -> crate::DirectMessage {
    crate::DirectMessage {
        content,
        timestamp: chrono::Utc::now().timestamp(),
        sent_at: Some(current_timestamp()),
        nickname: None,
        msg_id: None,
        ack_for,
        seen_for: None,
        received_at: Some(current_timestamp()),
        group_id: None,
        attachment: None,
        reply_to: None,
        encrypted: None,
    }
}

static LAST_OUTBOX_RETRY: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
const OUTBOX_RETRY_BACKOFF: Duration = Duration::from_secs(3);

/// Retry pending outbox rows for a peer, rate-limited to avoid tight loops on
/// repeated outbound failures. Used by the `OutboundFailure` handler.
pub(super) fn retry_outbox_for_peer_backoff(peer_id: &str, swarm: &mut Swarm<AppBehaviour>) {
    let now = Instant::now();
    let mut map = LAST_OUTBOX_RETRY
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(last) = map.get(peer_id)
        && now.duration_since(*last) < OUTBOX_RETRY_BACKOFF
    {
        return;
    }
    map.insert(peer_id.to_owned(), now);
    drop(map);
    match crate::dm_outbox::pending_for(peer_id) {
        Ok(rows) if !rows.is_empty() => retry_outbox_rows(rows, swarm),
        Ok(_) => {}
        Err(e) => p2plog_debug(format!("Failed to load pending DMs for backoff retry: {e}")),
    }
}

/// Retry a batch of sealed envelopes from the store-and-forward outbox.
///
/// Best-effort: libp2p queues the request when the peer is connected (or has a
/// known address) and fails silently otherwise; the row stays until the ack
/// removes it. A malformed envelope is dropped; a blocked recipient is skipped
/// (its row eventually expires) so neither is retried forever.
pub(super) fn retry_outbox_rows(
    rows: Vec<crate::generated::models_queryable::DmOutboxRow>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    for row in rows {
        let Ok(peer) = row.recipient_peer_id.parse::<libp2p::PeerId>() else {
            continue;
        };
        if crate::blocklist::is_blocked(&peer.to_string()) {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<crate::DirectMessage>(&row.envelope_json) else {
            p2plog_debug(format!("Dropping malformed outbox envelope {}", row.msg_id));
            let _ = crate::dm_outbox::remove(&row.recipient_peer_id, &row.msg_id);
            continue;
        };
        swarm
            .behaviour_mut()
            .request_response
            .send_request(&peer, msg);
        if let Err(e) = crate::dm_outbox::record_attempt(row.id) {
            p2plog_debug(format!("Failed to record DM retry attempt: {e}"));
        }
    }
}

/// Retry every pending sealed DM and prune expired rows (periodic sweep).
pub(super) fn flush_pending_outbox(swarm: &mut Swarm<AppBehaviour>) {
    match crate::dm_outbox::prune_expired() {
        Ok(0) => {}
        Err(e) => p2plog_debug(format!("Failed to prune expired DMs from outbox: {e}")),
        // Info-level on purpose: an expired row is a message this device gave
        // up on (recipient offline past the 7-day window). The sender should
        // be able to see that in the Log tab, not only in debug output.
        Ok(n) => p2plog_info(format!(
            "Dropped {n} DM(s) that expired undelivered after 7 days in the outbox"
        )),
    }
    match crate::dm_outbox::pending() {
        Ok(rows) => retry_outbox_rows(rows, swarm),
        Err(e) => p2plog_debug(format!("Failed to load DM outbox for retry: {e}")),
    }
}

pub(super) fn send_dm(
    peer_id: &str,
    mut msg: crate::DirectMessage,
    swarm: &mut Swarm<AppBehaviour>,
) {
    // The command may come from FRB's generated decoder, which writes ReplyRef
    // fields directly and bypasses serde. Re-establish the canonical quote
    // before anything seals, caches or transmits the snapshot.
    msg.reply_to = crate::reply::canonicalized_option(msg.reply_to.take());
    if let Ok(peer) = peer_id.parse::<libp2p::PeerId>() {
        if crate::blocklist::is_blocked(&peer.to_string()) {
            p2plog_debug(format!("Refusing to send to blocked peer {peer_id}"));
            return;
        }
        // US-042: seal user traffic for the recipient device. The routing
        // fields and control traffic stay in the clear; a sealed message carries
        // no plaintext body/nickname/attachment/reply snapshot.
        crate::e2e::seal_dm_payload(&mut msg, &peer);
        // Store-and-forward: park the sealed envelope until an ack arrives.
        // Only sealed user DMs are queued — acks, nickname announcements and
        // DM-lane group control stay plaintext and are intentionally not cached.
        if msg.encrypted.is_some()
            && let (Ok(json), Some(id)) = (serde_json::to_string(&msg), msg.msg_id.as_ref())
        {
            match crate::dm_outbox::queue(peer_id, id, &json, crate::dm_outbox::DEFAULT_TTL_SECS) {
                Ok(true) => p2plog_debug(format!("Queued sealed DM {id} for {peer_id}")),
                Ok(false) => {}
                Err(e) => p2plog_debug(format!("Failed to queue sealed DM {id}: {e}")),
            }
        }
        swarm
            .behaviour_mut()
            .request_response
            .send_request(&peer, msg);
    }
}

/// Drop dispatch markers older than the async-persist window. Called from the
/// periodic flush tick; older messages are covered by the DB dedup check.
pub(super) fn prune_dm_dispatch_markers() {
    dispatched_dms()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .prune(Instant::now(), DM_DISPATCH_MARKER_TTL);
}
