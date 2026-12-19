//! Direct-address invites (no DHT): signed, time-limited bootstrap data.
//!
//! An invite lets a peer with a reachable address share a dialable endpoint
//! without DHT lookup. It is *bootstrap data*, not account authority:
//! verifying and accepting an invite only dials the advertised addresses. It
//! never persists a contact, never creates a user/binding row, and never
//! bypasses the normal signed friend-request consent flow. After connecting,
//! the user may send an ordinary friend request.
//!
//! The invite is signed by the local install identity (the same libp2p key that
//! owns the peer ID). The signature covers format version, peer id, canonical
//! addresses, issued/expiry timestamps and intent metadata so a receiver can
//! verify the peer/address/time-window binding before any dial.

use color_eyre::eyre::{WrapErr, ensure};
use libp2p::{Multiaddr, PeerId, multiaddr::Protocol};
use serde::{Deserialize, Serialize};

/// Wire/format version. Included in the signed payload and the serialized form
/// so a parser can reject unknown formats before trusting fields.
const INVITE_VERSION: u8 = 1;
/// Signing-domain label, length-prefixed into the canonical bytes.
const SIGNING_LABEL: &str = "p2p-chat-direct-invite-v1\n";
/// Intent metadata covered by the signature. This is not user-supplied; it
/// fixes the meaning of the signed bytes to "dial bootstrap invite".
const INVITE_INTENT: &str = "direct-dial-invite";
/// Upper bound on addresses carried by one invite. Keeps the UI readable and
/// bounds verification work.
pub const MAX_INVITE_ADDRESSES: usize = 8;
/// Minimum accepted validity window.
pub const MIN_VALIDITY_SECS: u64 = 60;
/// Maximum accepted validity window (30 days).
pub const MAX_VALIDITY_SECS: u64 = 30 * 24 * 60 * 60;
/// Default validity window shown by frontends (24 hours).
pub const DEFAULT_VALIDITY_SECS: u64 = 24 * 60 * 60;

/// Signed, time-limited direct-address invite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectInvite {
    /// Format version; must be [`INVITE_VERSION`].
    pub version: u8,
    /// Peer ID of the install that minted the invite.
    pub peer_id: String,
    /// Canonical dialable multiaddrs, each carrying `/p2p/<peer_id>`.
    pub addresses: Vec<String>,
    /// Unix epoch seconds when the invite was minted.
    pub issued_at: u64,
    /// Unix epoch seconds after which the invite must be rejected.
    pub expires_at: u64,
    /// Fixed intent metadata covered by the signature.
    pub intent: String,
    /// Sender install public key (protobuf), must derive `peer_id`.
    pub public_key: Vec<u8>,
    /// Signature over [`signing_bytes`].
    pub signature: Vec<u8>,
}

/// A direct invite whose signature, binding, expiry and blocklist status have
/// been checked. Carries only the data a dial path needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDirectInvite {
    /// Canonical peer ID named by the invite.
    pub peer_id: String,
    /// Canonical dialable addresses, already verified to name `peer_id`.
    pub addresses: Vec<String>,
    /// Unix epoch seconds when the invite was minted.
    pub issued_at: u64,
    /// Unix epoch seconds when the invite expires.
    pub expires_at: u64,
}

/// Human-readable summary of a generated invite, returned to frontends so they
/// can show/copy the invite string without re-implementing formatting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectInviteSummary {
    /// The signed invite string (JSON) to share out of band.
    pub invite: String,
    /// Canonical peer ID named by the invite.
    pub peer_id: String,
    /// Canonical addresses included in the invite.
    pub addresses: Vec<String>,
    /// Unix epoch seconds when the invite was minted.
    pub issued_at: u64,
    /// Unix epoch seconds when the invite expires.
    pub expires_at: u64,
}

/// Human-readable summary of an accepted (verified, dial-queued) invite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectInviteAcceptResult {
    /// Canonical peer ID named by the invite.
    pub peer_id: String,
    /// Addresses that were queued for dialing.
    pub addresses: Vec<String>,
    /// Rust-rendered notice suitable for popup/snackbar display.
    pub notice: String,
}

fn push_field(bytes: &mut String, field: &str) {
    bytes.push_str(&field.len().to_string());
    bytes.push(':');
    bytes.push_str(field);
    bytes.push('\n');
}

/// Length-prefixed canonical bytes signed by the invite issuer.
///
/// Every trust-relevant field is included: version, peer id, each canonical
/// address in order, issued/expiry timestamps, and intent. Length framing keeps
/// the encoding unambiguous.
#[must_use]
pub fn signing_bytes(invite: &DirectInvite) -> Vec<u8> {
    let mut bytes = String::from(SIGNING_LABEL);
    push_field(&mut bytes, &invite.version.to_string());
    push_field(&mut bytes, &invite.peer_id);
    push_field(&mut bytes, &invite.addresses.len().to_string());
    for addr in &invite.addresses {
        push_field(&mut bytes, addr);
    }
    push_field(&mut bytes, &invite.issued_at.to_string());
    push_field(&mut bytes, &invite.expires_at.to_string());
    push_field(&mut bytes, &invite.intent);
    bytes.into_bytes()
}

fn now_secs() -> u64 {
    num_traits::ToPrimitive::to_u64(&crate::current_timestamp().max(0.0).floor())
        .unwrap_or(u64::MAX)
}

/// Canonicalize one invite address: it must parse, must name `peer_id`
/// (or be completable with it), and must not name a different peer.
fn canonicalize_address(peer_id: &PeerId, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("invite address must not be empty".to_string());
    }
    let addr = trimmed
        .parse::<Multiaddr>()
        .map_err(|e| format!("invalid invite address {trimmed:?}: {e}"))?;
    let canonical = match addr.iter().last() {
        Some(Protocol::P2p(other)) if other != *peer_id => {
            return Err(format!("invite address names a different peer: {trimmed}"));
        }
        Some(Protocol::P2p(_)) => addr,
        _ => addr
            .with_p2p(*peer_id)
            .map_err(|original| format!("could not append peer id to {original}"))?,
    };
    Ok(canonical.to_string())
}

fn canonicalize_addresses(peer_id: &PeerId, addresses: &[String]) -> Result<Vec<String>, String> {
    if addresses.is_empty() {
        return Err("invite needs at least one address".to_string());
    }
    let mut out = Vec::new();
    for raw in addresses {
        let canonical = canonicalize_address(peer_id, raw)?;
        if !out.contains(&canonical) {
            out.push(canonical);
        }
        if out.len() > MAX_INVITE_ADDRESSES {
            return Err(format!(
                "invite has too many addresses (max {MAX_INVITE_ADDRESSES})"
            ));
        }
    }
    if out.is_empty() {
        return Err("invite needs at least one usable address".to_string());
    }
    Ok(out)
}

fn validate_invite_shape(invite: &DirectInvite) -> color_eyre::Result<PeerId> {
    ensure!(
        invite.version == INVITE_VERSION,
        "unsupported invite version {}",
        invite.version
    );
    ensure!(invite.intent == INVITE_INTENT, "invalid invite intent");
    let peer_id = invite
        .peer_id
        .parse::<PeerId>()
        .wrap_err("invite has an invalid peer id")?;
    ensure!(
        !invite.addresses.is_empty(),
        "invite must contain at least one address"
    );
    ensure!(
        invite.addresses.len() <= MAX_INVITE_ADDRESSES,
        "invite has too many addresses"
    );
    ensure!(invite.issued_at > 0, "invite has an invalid issued_at");
    ensure!(
        invite.expires_at > invite.issued_at,
        "invite expiry must be after issued_at"
    );
    let validity = invite.expires_at.saturating_sub(invite.issued_at);
    ensure!(
        validity >= MIN_VALIDITY_SECS,
        "invite validity window is too short"
    );
    ensure!(
        validity <= MAX_VALIDITY_SECS,
        "invite validity window is too long"
    );
    Ok(peer_id)
}

/// Build and sign a direct invite for this install.
///
/// `addresses` are user-selected/entered candidates; they are normalized to
/// canonical dialable multiaddrs carrying `/p2p/<local-peer-id>`. `validity_secs`
/// is clamped to [`MIN_VALIDITY_SECS`]..=[`MAX_VALIDITY_SECS`].
///
/// # Errors
/// Returns an error if the local identity cannot be loaded, addresses are
/// invalid, or signing fails.
pub fn generate(
    addresses: &[String],
    validity_secs: u64,
) -> color_eyre::Result<DirectInviteSummary> {
    let validity_secs = validity_secs.clamp(MIN_VALIDITY_SECS, MAX_VALIDITY_SECS);
    let local_peer = crate::get_local_peer_id()?;
    let peer_id_str = local_peer.to_string();
    let canonical =
        canonicalize_addresses(&local_peer, addresses).map_err(|e| color_eyre::eyre::eyre!(e))?;
    let issued_at = now_secs();
    let expires_at = issued_at.saturating_add(validity_secs);
    let key = crate::get_libp2p_identity()?;
    let mut invite = DirectInvite {
        version: INVITE_VERSION,
        peer_id: peer_id_str.clone(),
        addresses: canonical.clone(),
        issued_at,
        expires_at,
        intent: INVITE_INTENT.to_string(),
        public_key: key.public().encode_protobuf(),
        signature: Vec::new(),
    };
    invite.signature = key
        .sign(&signing_bytes(&invite))
        .wrap_err("failed to sign direct invite")?;
    let invite_json =
        serde_json::to_string(&invite).wrap_err("failed to serialize direct invite")?;
    Ok(DirectInviteSummary {
        invite: invite_json,
        peer_id: peer_id_str,
        addresses: canonical,
        issued_at,
        expires_at,
    })
}

/// Parse, verify, and check expiry/blocklist for a direct invite.
///
/// Verification checks: JSON shape, supported version/intent, peer id validity,
/// address canonicality and peer binding, timestamp window, signature by the
/// invite's peer key, local blocklist, and that the invite does not target the
/// local peer itself. No dial is performed.
///
/// # Errors
/// Returns an error for malformed, tampered, expired, blocked, or self-targeted
/// invites.
pub fn verify(text: &str) -> color_eyre::Result<VerifiedDirectInvite> {
    verify_at(text, now_secs())
}

fn verify_at(text: &str, now: u64) -> color_eyre::Result<VerifiedDirectInvite> {
    let invite: DirectInvite =
        serde_json::from_str(text.trim()).wrap_err("invite is not valid JSON")?;
    let peer_id = validate_invite_shape(&invite)?;
    let canonical = canonicalize_addresses(&peer_id, &invite.addresses)
        .map_err(|e| color_eyre::eyre::eyre!("invite address binding failed: {e}"))?;
    ensure!(
        canonical == invite.addresses,
        "invite addresses are not canonical"
    );
    ensure!(now >= invite.issued_at, "invite is not valid yet");
    ensure!(now <= invite.expires_at, "invite has expired");

    let public_key = libp2p_identity::PublicKey::try_decode_protobuf(&invite.public_key)
        .wrap_err("invite has an invalid public key")?;
    ensure!(
        public_key.to_peer_id() == peer_id,
        "invite public key does not match peer id"
    );
    ensure!(
        public_key.verify(&signing_bytes(&invite), &invite.signature),
        "invite signature is invalid"
    );

    let peer_id_str = peer_id.to_string();
    ensure!(
        crate::get_local_peer_id().map_or(true, |local| local != peer_id),
        "cannot accept your own invite"
    );
    ensure!(
        !crate::blocklist::is_blocked(&peer_id_str),
        "invite peer is blocked"
    );

    Ok(VerifiedDirectInvite {
        peer_id: peer_id_str,
        addresses: canonical,
        issued_at: invite.issued_at,
        expires_at: invite.expires_at,
    })
}

/// Canonical dialable candidate addresses for an invite generated on this node.
///
/// Uses the current network snapshot's reachable/listen view and normalizes each
/// address to carry `/p2p/<local-peer-id>`. Loopback addresses are excluded by
/// [`crate::net_diag::NetworkDetails::reachable_addresses`]; callers may still
/// add manual public IP:port candidates before generating.
#[must_use]
pub fn candidate_addresses() -> Vec<String> {
    let Ok(local_peer) = crate::get_local_peer_id() else {
        return Vec::new();
    };
    let details = crate::net_diag::snapshot();
    let mut out = Vec::new();
    for addr in details.reachable_addresses() {
        let Ok(canonical) = canonicalize_address(&local_peer, &addr) else {
            continue;
        };
        if !out.contains(&canonical) {
            out.push(canonical);
        }
        if out.len() >= MAX_INVITE_ADDRESSES {
            break;
        }
    }
    out
}

/// Verify an invite and queue dials for its addresses.
///
/// This performs no contact persistence and sends no friend request. It only
/// verifies the invite and asks the running node to dial the advertised
/// endpoints. After a connection is established the user can send the normal
/// signed friend request.
///
/// # Errors
/// Returns an error if the invite is invalid/expired/blocked, or if dialing
/// cannot be queued because the node is not running.
pub fn accept(text: &str) -> Result<DirectInviteAcceptResult, String> {
    let verified = verify(text).map_err(|e| e.to_string())?;
    let mut queued = Vec::new();
    for address in &verified.addresses {
        queue_dial(address)?;
        queued.push(address.clone());
    }
    let notice = format!(
        "Verified invite from {}. Dialing {} address(es); send a friend request after connecting.",
        crate::fmt::short_peer_id(&verified.peer_id),
        queued.len()
    );
    Ok(DirectInviteAcceptResult {
        peer_id: verified.peer_id,
        addresses: queued,
        notice,
    })
}

/// Queue one verified address on the shared node's dial lane.
///
/// The command lane lives on `mobile_node`, which every interactive frontend
/// (TUI, Flutter, web) drives. The reduced headless build has no such backend,
/// so it compiles a never-called fallback that reports the missing lane instead
/// of failing to build.
#[cfg(feature = "mobile")]
fn queue_dial(address: &str) -> Result<(), String> {
    crate::mobile_node::dial_peer(address.to_string())
}

/// Reduced-build fallback: no shared node command lane exists to dial from.
#[cfg(not(feature = "mobile"))]
fn queue_dial(address: &str) -> Result<(), String> {
    Err(format!(
        "cannot dial {address}: this build has no shared node command lane"
    ))
}

/// Generate an invite using the node's current reachable-address candidates.
///
/// Frontends that need manual address selection should call
/// [`candidate_addresses`] and [`generate`] instead.
///
/// # Errors
/// Returns an error if no usable candidates are available or signing fails.
pub fn generate_default() -> color_eyre::Result<DirectInviteSummary> {
    let candidates = candidate_addresses();
    ensure!(
        !candidates.is_empty(),
        "no reachable address candidates available; add a public IP:port or multiaddr"
    );
    generate(&candidates, DEFAULT_VALIDITY_SECS)
}

/// Rust-rendered popup/snackbar text for a generated invite.
#[must_use]
pub fn generated_notice(summary: &DirectInviteSummary) -> String {
    format!(
        "Direct invite copied to clipboard (valid until {} unix seconds, {} address(es)):\n{}",
        summary.expires_at,
        summary.addresses.len(),
        summary.invite
    )
}

#[cfg(test)]
#[path = "../tests/unit/unit_direct_invite.rs"]
mod tests;
