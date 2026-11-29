//! Signed friend requests (public-DHT discovery, phase 3).
//!
//! Discovery and a successful DHT lookup are deliberately ephemeral: they only
//! yield a dial candidate. Turning that connection into a contact needs an
//! explicit, signed, app-level exchange with a remote accept/decline decision.
//! This module owns that policy so no frontend can manufacture or accept a
//! contact without going through Rust.
//!
//! The wire payload is signed by the sender's **install** keypair (the same
//! Noise identity that produced its `PeerId`). An optional self-contained
//! `account_proof` carries the same signed device→account claim shape used by
//! the device-binding lane, so acceptance can verify a claimed `user_id`
//! without a pre-existing local binding. A bare `user_id` stays display-only:
//! only a verified proof (or an already-known local mapping) can authorize an
//! owner-level contact row.

use crate::behavior::{FriendRequest, FriendRequestAccountProof};
use crate::types::{SwarmCommand, SwarmEvent};
use color_eyre::eyre::{WrapErr, ensure};
use libp2p::PeerId;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Pending friend requests are intentionally live-only. A restart drops an
/// unanswered prompt; retransmits within this window are idempotent.
const PENDING_TTL: Duration = Duration::from_hours(1);

#[derive(Default)]
struct PendingRequests {
    /// `request_id -> (responder peer, stored when received)` for invites we
    /// answered locally and are waiting to see accepted/declined.
    outgoing: HashMap<String, (String, Instant)>,
    /// `request_id -> (full signed invite, stored when received)` for invites
    /// awaiting a local accept/decline decision.
    incoming: HashMap<String, (FriendRequest, Instant)>,
    /// Invites we already answered. Keeping the id after `take_incoming` makes a
    /// retransmitted invite idempotent: it cannot open a second prompt or ask
    /// the user to decide the same request twice.
    answered_incoming: HashMap<String, Instant>,
}

impl PendingRequests {
    fn prune(&mut self, now: Instant) {
        self.outgoing
            .retain(|_, (_, at)| now.saturating_duration_since(*at) <= PENDING_TTL);
        self.incoming
            .retain(|_, (_, at)| now.saturating_duration_since(*at) <= PENDING_TTL);
        self.answered_incoming
            .retain(|_, at| now.saturating_duration_since(*at) <= PENDING_TTL);
    }
}

static PENDING: OnceLock<Mutex<PendingRequests>> = OnceLock::new();

fn pending() -> &'static Mutex<PendingRequests> {
    PENDING.get_or_init(|| Mutex::new(PendingRequests::default()))
}

fn lock_pending() -> std::sync::MutexGuard<'static, PendingRequests> {
    pending().lock().unwrap_or_else(PoisonError::into_inner)
}

fn push_field(bytes: &mut String, field: &str) {
    bytes.push_str(&field.len().to_string());
    bytes.push(':');
    bytes.push_str(field);
    bytes.push('\n');
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Length-prefixed canonical bytes signed over every trust-relevant field.
///
/// The label and account hint are validated before signing/verification, but
/// length framing keeps the encoding unambiguous even if a future field allows
/// separators of its own. The account proof's account key, device key, claim id
/// and signature are included so an install signature cannot be replayed with a
/// substituted proof.
#[must_use]
pub fn signing_bytes(request: &FriendRequest) -> Vec<u8> {
    let mut bytes = String::from("p2p-chat-friend-request-v1\n");
    for field in [
        request.kind.as_str(),
        request.request_id.as_str(),
        request.sender_peer_id.as_str(),
        request.target_peer_id.as_str(),
        request.display_label.as_deref().unwrap_or(""),
        request.user_id.as_deref().unwrap_or(""),
        request.decision.as_deref().unwrap_or(""),
    ] {
        push_field(&mut bytes, field);
    }
    if let Some(proof) = &request.account_proof {
        let account_pubkey = hex(&proof.account_pubkey);
        let device_pubkey = hex(&proof.device_pubkey);
        let signature = hex(&proof.signature);
        push_field(&mut bytes, "account-proof-v1");
        push_field(&mut bytes, &proof.user_id);
        push_field(&mut bytes, &account_pubkey);
        push_field(&mut bytes, &device_pubkey);
        push_field(&mut bytes, &proof.claim_id);
        push_field(&mut bytes, &signature);
    }
    bytes.into_bytes()
}

fn validate_request(request: &FriendRequest) -> color_eyre::Result<()> {
    ensure!(
        matches!(request.kind.as_str(), "invite" | "decision"),
        "unknown friend-request kind"
    );
    ensure!(
        (request.kind == "invite" && request.decision.is_none())
            || (request.kind == "decision"
                && matches!(request.decision.as_deref(), Some("accept" | "decline"))),
        "friend-request decision does not match its kind"
    );
    ensure!(
        !request.request_id.is_empty() && request.request_id.len() <= 128,
        "invalid friend-request id"
    );
    ensure!(
        request.sender_peer_id.parse::<PeerId>().is_ok(),
        "friend request has an invalid sender peer id"
    );
    ensure!(
        request.target_peer_id.parse::<PeerId>().is_ok(),
        "friend request has an invalid target peer id"
    );
    if let Some(label) = request.display_label.as_deref() {
        ensure!(
            crate::nickname::validate_nickname(label),
            "friend request has an invalid display label"
        );
    }
    if let Some(user_id) = request.user_id.as_deref() {
        ensure!(
            user_id.parse::<PeerId>().is_ok(),
            "friend request has an invalid account id"
        );
    }
    if let Some(decision) = request.decision.as_deref() {
        ensure!(
            matches!(decision, "accept" | "decline"),
            "unknown friend-request decision"
        );
    }
    Ok(())
}

/// Verify a self-contained account proof against the install it must belong to.
///
/// The account key is checked against its derived `user_id`, the device key
/// against the observed peer, and the canonical device-binding claim signature
/// against both. No local `users`/`device_bindings` row is consulted, so the
/// proof cannot depend on a prior local verification seam.
fn verify_account_proof_for_peer(
    peer_id: &str,
    proof: &FriendRequestAccountProof,
) -> color_eyre::Result<()> {
    ensure!(
        !proof.user_id.is_empty()
            && proof.user_id.len() <= 128
            && proof.user_id.parse::<PeerId>().is_ok(),
        "friend-request proof has an invalid account id"
    );
    ensure!(
        !proof.claim_id.is_empty() && proof.claim_id.len() <= 128,
        "friend-request proof has an invalid claim id"
    );
    let device_key = libp2p_identity::PublicKey::try_decode_protobuf(&proof.device_pubkey)
        .wrap_err("friend-request proof has an invalid device key")?;
    ensure!(
        libp2p::PeerId::from_public_key(&device_key).to_string() == peer_id,
        "friend-request proof names a different install"
    );
    ensure!(
        crate::identity::verify_account_device_proof(
            &proof.user_id,
            &proof.account_pubkey,
            &proof.device_pubkey,
            &proof.claim_id,
            &proof.signature,
        ),
        "friend-request account proof failed verification"
    );
    Ok(())
}

/// A friend request whose signatures have been checked.
///
/// The verified account id is the only account value a frontend notice may call
/// verified. A bare `user_id` hint stays on the request for display, but is not
/// promoted here; callers cannot accidentally present an unchecked proof as a
/// verified account.
#[derive(Clone, Copy, Debug)]
pub struct VerifiedFriendRequest<'a> {
    request: &'a FriendRequest,
    verified_account: Option<&'a str>,
}

impl<'a> VerifiedFriendRequest<'a> {
    /// The original signed request.
    #[must_use]
    pub const fn request(&self) -> &'a FriendRequest {
        self.request
    }

    /// Account id backed by a verified self-contained proof, if one was sent.
    #[must_use]
    pub const fn verified_account(&self) -> Option<&'a str> {
        self.verified_account
    }
}

/// Verify the signature and bind it to the Noise-authenticated connection peer.
///
/// A claim that `sender_peer_id` is somebody else is rejected even if its
/// signature is valid: the `request_response` transport already authenticated the
/// peer on the other end of the stream, and that is the authority here. An
/// attached account proof must agree with the hint and with that same peer.
///
/// # Errors
/// Returns an error for a malformed request, a foreign/malformed public key, a
/// bad signature, or an invalid account proof.
pub fn verify<'a>(
    request: &'a FriendRequest,
    observed_peer: &PeerId,
) -> color_eyre::Result<VerifiedFriendRequest<'a>> {
    validate_request(request)?;
    let public_key = libp2p_identity::PublicKey::try_decode_protobuf(&request.public_key)
        .wrap_err("friend request has an invalid public key")?;
    ensure!(
        public_key.to_peer_id().to_string() == request.sender_peer_id,
        "friend-request public key does not match its sender"
    );
    ensure!(
        observed_peer.to_string() == request.sender_peer_id,
        "friend-request sender does not match the connected peer"
    );
    ensure!(
        public_key.verify(&signing_bytes(request), &request.signature),
        "friend-request signature is invalid"
    );
    let verified_account = if let Some(proof) = &request.account_proof {
        ensure!(
            request.user_id.as_deref() == Some(proof.user_id.as_str()),
            "friend-request account hint does not match its proof"
        );
        verify_account_proof_for_peer(&request.sender_peer_id, proof)?;
        Some(proof.user_id.as_str())
    } else {
        None
    };
    Ok(VerifiedFriendRequest {
        request,
        verified_account,
    })
}

fn my_display_label() -> color_eyre::Result<String> {
    crate::nickname::ensure_self_nickname()
}

/// Build the account proof this install sends on a friend request.
///
/// A proof is only minted when the local device is already bound into the user
/// derived from its stored account key, so the hint and the proof can never
/// disagree. Unprovisioned installs keep sending a hint-only request.
fn my_account_proof() -> color_eyre::Result<Option<FriendRequestAccountProof>> {
    let Some(account_key) = crate::identity::get_stored_account_key()? else {
        return Ok(None);
    };
    let user_id = crate::identity::user_id_from_account_pubkey(&account_key.public());
    let local_peer = crate::get_local_peer_id()?.to_string();
    if crate::identity::find_user_id_for_peer(&local_peer)?.as_deref() != Some(user_id.as_str()) {
        return Ok(None);
    }
    let device_pubkey = crate::get_libp2p_identity()?.public().encode_protobuf();
    let claim_id = crate::gen_msg_id();
    let signature = crate::identity::sign_device_binding_claim(
        &account_key,
        &user_id,
        &device_pubkey,
        &claim_id,
    )?;
    Ok(Some(FriendRequestAccountProof {
        user_id,
        account_pubkey: account_key.public().encode_protobuf(),
        device_pubkey,
        claim_id,
        signature,
    }))
}

fn my_account_hint(
    proof: Option<&FriendRequestAccountProof>,
) -> color_eyre::Result<Option<String>> {
    if let Some(proof) = proof {
        return Ok(Some(proof.user_id.clone()));
    }
    let peer_id = crate::get_local_peer_id()?.to_string();
    crate::identity::find_user_id_for_peer(&peer_id)
}

fn sign(request: &mut FriendRequest) -> color_eyre::Result<()> {
    let key = crate::get_libp2p_identity()?;
    request.public_key = key.public().encode_protobuf();
    request.signature = key
        .sign(&signing_bytes(request))
        .wrap_err("failed to sign friend request")?;
    Ok(())
}

/// Build and sign an invite to `target_peer_id`.
///
/// # Errors
/// Returns an error if the local identity/nickname cannot be loaded or signing
/// fails.
pub fn invite(target_peer_id: &str) -> color_eyre::Result<FriendRequest> {
    ensure!(
        target_peer_id.parse::<PeerId>().is_ok(),
        "invalid target peer id"
    );
    let sender_peer_id = crate::get_local_peer_id()?.to_string();
    ensure!(sender_peer_id != target_peer_id, "cannot friend yourself");
    let account_proof = my_account_proof()?;
    let mut request = FriendRequest {
        kind: "invite".to_string(),
        request_id: crate::gen_msg_id(),
        sender_peer_id,
        target_peer_id: target_peer_id.to_string(),
        display_label: Some(my_display_label()?),
        user_id: my_account_hint(account_proof.as_ref())?,
        decision: None,
        public_key: Vec::new(),
        signature: Vec::new(),
        account_proof,
    };
    sign(&mut request)?;
    validate_request(&request)?;
    Ok(request)
}

/// Build a signed decision in reply to a verified invite.
///
/// The response echoes the original id/target so the requester can match it to
/// the invite it sent. Kept pure of DB writes: the caller persists acceptance
/// only after this returns a valid signed decision.
///
/// # Errors
/// Returns an error if the invite is invalid, is addressed to somebody else, or
/// signing fails.
pub fn decision(
    invite: &FriendRequest,
    observed_peer: &PeerId,
    accepted: bool,
) -> color_eyre::Result<FriendRequest> {
    verify(invite, observed_peer)?;
    ensure!(invite.kind == "invite", "friend decision needs an invite");
    let local_peer = crate::get_local_peer_id()?.to_string();
    ensure!(
        invite.target_peer_id == local_peer,
        "friend invite is addressed to another peer"
    );
    let account_proof = my_account_proof()?;
    let mut request = FriendRequest {
        kind: "decision".to_string(),
        request_id: invite.request_id.clone(),
        sender_peer_id: local_peer,
        target_peer_id: invite.sender_peer_id.clone(),
        display_label: Some(my_display_label()?),
        user_id: my_account_hint(account_proof.as_ref())?,
        decision: Some(if accepted { "accept" } else { "decline" }.to_string()),
        public_key: Vec::new(),
        signature: Vec::new(),
        account_proof,
    };
    sign(&mut request)?;
    validate_request(&request)?;
    Ok(request)
}

/// Persist the local half of an accepted friend request.
///
/// A peer-level contact is always written. An owner-level `contacts` row needs a
/// verified account: either a self-contained `account_proof` on the signed
/// request, or an already-known local device→user mapping. A bare `user_id`
/// hint alone never authorizes the owner row. When a proof verifies, the account
/// root and device binding are materialized from it before the contact is added.
///
/// # Errors
/// Returns an error if the proof/peer/nickname/contact write fails.
pub fn accept_contact(
    peer_id: &str,
    display_label: Option<&str>,
    account_proof: Option<&FriendRequestAccountProof>,
) -> color_eyre::Result<()> {
    ensure!(
        peer_id.parse::<PeerId>().is_ok(),
        "cannot accept a friend request from an invalid peer id"
    );
    crate::peers::save_peer(peer_id, &[])?;
    if let Some(label) = display_label
        && crate::nickname::validate_nickname(label)
    {
        crate::nickname::record_peer_received_name_change(peer_id, label)?;
    }

    let contact_user = if let Some(proof) = account_proof {
        verify_account_proof_for_peer(peer_id, proof)?;
        let user_id = proof.user_id.clone();
        let existing = crate::identity::find_user_id_for_peer(peer_id)?;
        if existing.as_deref() == Some(user_id.as_str()) {
            // A repeated accept must not insert a second binding row.
        } else {
            ensure!(
                existing.is_none(),
                "peer is already bound to another account"
            );
            crate::identity::ensure_user_root(&user_id, &proof.account_pubkey)?;
            crate::identity::save_device_binding(
                &user_id,
                peer_id,
                &proof.device_pubkey,
                &proof.claim_id,
                &proof.signature,
                None,
            )?;
        }
        Some(user_id)
    } else {
        crate::identity::find_user_id_for_peer(peer_id)?
    };
    if let Some(contact_user) = contact_user
        && let Some(owner) = crate::identity::my_user_id()?
        && contact_user != owner
    {
        crate::identity::add_contact(&owner, &contact_user)?;
    }
    Ok(())
}

/// Snapshot the proof of a still-pending incoming invite for an explicit accept.
///
/// The TUI accepts locally for immediate roster feedback before the queued
/// decision reaches the swarm handler, so it needs the verified proof that came
/// with the prompt. The invite stays pending until the decision command takes it.
#[must_use]
pub fn pending_incoming_proof(
    request_id: &str,
    peer_id: &str,
) -> Option<FriendRequestAccountProof> {
    let pending = lock_pending();
    let proof = pending.incoming.get(request_id).and_then(|(request, _)| {
        if request.sender_peer_id == peer_id {
            request.account_proof.clone()
        } else {
            None
        }
    });
    drop(pending);
    proof
}

/// Track an outgoing invite so a later decision can only be matched to a real
/// request this install sent.
///
/// # Errors
/// Returns an error if the invite is malformed or its signature does not verify.
pub fn track_outgoing(request: &FriendRequest) -> color_eyre::Result<()> {
    verify(request, &request.sender_peer_id.parse::<PeerId>()?)?;
    ensure!(
        request.kind == "invite",
        "only invites are tracked as outgoing"
    );
    lock_pending().prune(Instant::now());
    lock_pending().outgoing.insert(
        request.request_id.clone(),
        (request.target_peer_id.clone(), Instant::now()),
    );
    Ok(())
}

/// Claim a matching outgoing invite when its decision arrives.
///
/// Returns the target peer when the id and responder match; foreign/stale
/// decisions are refused before any contact write or event is produced.
#[must_use]
pub fn take_outgoing(request_id: &str, responder: &str) -> Option<String> {
    let mut pending = lock_pending();
    pending.prune(Instant::now());
    let matches = pending
        .outgoing
        .get(request_id)
        .is_some_and(|(target, _)| target == responder);
    if matches {
        pending.outgoing.remove(request_id)
    } else {
        None
    }
    .map(|(target, _)| target)
}

/// Store a verified incoming invite. Returns `false` for a retransmit of a
/// request that is already awaiting a decision.
#[must_use]
pub fn store_incoming(request: &FriendRequest) -> bool {
    let mut pending = lock_pending();
    pending.prune(Instant::now());
    if pending.incoming.contains_key(&request.request_id)
        || pending.answered_incoming.contains_key(&request.request_id)
    {
        return false;
    }
    pending.incoming.insert(
        request.request_id.clone(),
        (request.clone(), Instant::now()),
    );
    true
}

/// Whether an invite is still awaiting a decision from its own sender.
#[must_use]
pub fn has_incoming(request_id: &str, responder: &str) -> bool {
    let mut pending = lock_pending();
    pending.prune(Instant::now());
    pending
        .incoming
        .get(request_id)
        .is_some_and(|(request, _)| request.sender_peer_id == responder)
}

/// Take the stored invite when its own sender answers its request id.
#[must_use]
pub fn take_incoming(request_id: &str, responder: &str) -> Option<FriendRequest> {
    let mut pending = lock_pending();
    let now = Instant::now();
    pending.prune(now);
    let matches = pending
        .incoming
        .get(request_id)
        .is_some_and(|(request, _)| request.sender_peer_id == responder);
    if !matches {
        return None;
    }
    pending.incoming.remove(request_id).map(|(request, _)| {
        pending
            .answered_incoming
            .insert(request_id.to_string(), now);
        request
    })
}

/// Human-readable prompt shown by both frontends for an incoming invite.
///
/// The consent question is part of this canonical string so neither frontend
/// rebuilds it from a display label (which could disagree with the Rust label
/// or be missing on one transport). Taking [`VerifiedFriendRequest`] makes an
/// unchecked proof impossible to present as a verified account.
#[must_use]
pub fn incoming_notice(verified: &VerifiedFriendRequest<'_>) -> String {
    let request = verified.request();
    let label = request
        .display_label
        .as_deref()
        .unwrap_or(request.sender_peer_id.as_str());
    let suffix = crate::fmt::peer_id_suffix(&request.sender_peer_id);
    let details = verified.verified_account().map_or_else(
        || {
            request.user_id.as_deref().map_or_else(
                || format!("Friend request from {label} ({suffix})"),
                |user_id| {
                    format!(
                        "Friend request from {label} ({suffix}) \u{2014} claimed account {user_id} (unverified)"
                    )
                },
            )
        },
        |user_id| {
            format!("Friend request from {label} ({suffix}) \u{2014} verified account {user_id}")
        },
    );
    format!("{details}\n\nAdd {label} to your contacts?")
}

/// Human-readable result notice shown by both frontends for a decision.
#[must_use]
pub fn result_notice(peer_id: &str, accepted: bool) -> String {
    let suffix = crate::fmt::peer_id_suffix(peer_id);
    if accepted {
        format!("Friend request accepted by {suffix}")
    } else {
        format!("Friend request declined by {suffix}")
    }
}

/// Queue a signed invite and remember it so only its matching decision can add
/// a contact. Shared by the FRB/web bindings and the TUI's direct command path.
///
/// # Errors
/// Returns an error if the invite cannot be built or queued.
pub fn queue_invite(peer_id: &str, cmd_tx: &mpsc::Sender<SwarmCommand>) -> Result<(), String> {
    let request = invite(peer_id).map_err(|e| e.to_string())?;
    track_outgoing(&request).map_err(|e| e.to_string())?;
    cmd_tx
        .blocking_send(SwarmCommand::SendFriendRequest {
            peer_id: peer_id.to_string(),
            request: Box::new(request),
        })
        .map_err(|_| "Failed to queue friend request: node not running".to_string())
}

/// Build the decision command after checking the stored invite.
///
/// # Errors
/// Returns an error if the responder id is malformed or no matching invite is
/// awaiting this local decision.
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

#[cfg(test)]
#[path = "../tests/unit/unit_friend_request.rs"]
mod tests;
