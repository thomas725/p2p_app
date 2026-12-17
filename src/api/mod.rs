//! Flutter Rust Bridge API surface.
//!
//! This module defines the functions and types exposed to Dart via FRB.

use crate::mobile_api::{MobileContactRow, MobileDeviceInfo};

pub mod location;
pub use location::*;

mod notices;
pub use notices::*;

mod node;
pub use node::*;

mod messaging;
pub use messaging::*;

mod shares;
pub use shares::*;

/// Set the local user's nickname.
///
/// Validated against the canonical nickname rules ([`validate_nickname`]) just
/// like [`set_peer_local_nickname`], so every frontend accepts the same input.
///
/// # Errors
/// Returns an error if the nickname is invalid or cannot be persisted.
pub fn set_self_nickname(nickname: &str) -> Result<(), String> {
    let nickname = nickname.trim();
    if !validate_nickname(nickname) {
        return Err(format!("invalid nickname: {nickname}"));
    }
    crate::set_self_nickname(nickname).map_err(|e| e.to_string())
}

/// Set a per-peer local nickname (the name only this install shows for that
/// peer). Validated against the canonical nickname rules
/// ([`validate_nickname`]) so every frontend accepts the same input.
///
/// # Errors
/// Returns an error if the nickname is invalid or cannot be persisted.
pub fn set_peer_local_nickname(peer_id: &str, nickname: &str) -> Result<(), String> {
    let nickname = nickname.trim();
    if !crate::nickname::validate_nickname(nickname) {
        return Err(format!("invalid nickname: {nickname}"));
    }
    crate::nickname::set_peer_local_nickname(peer_id, nickname).map_err(|e| e.to_string())
}

/// Set the owner-side display name this install uses for a user contact.
///
/// The owner is derived in Rust from the local device binding; `None` clears
/// the override. Validation and upsert live in [`crate::identity`] so no
/// frontend can supply an owner or bypass the nickname rules.
///
/// # Errors
/// Returns an error if the local user is unavailable, the contact is unknown,
/// the nickname is invalid, or the write fails.
pub fn set_contact_nickname(
    contact_user_id: String,
    nickname: Option<String>,
) -> Result<(), String> {
    crate::identity::set_contact_nickname(contact_user_id, nickname).map_err(|e| e.to_string())
}

/// Validate a nickname before persisting it.
///
/// Single source of truth shared with the desktop/TUI path
/// ([`crate::nickname::validate_nickname`]). Exposed so the Flutter UI can
/// reject invalid input without re-implementing the rules in Dart.
#[must_use]
pub fn validate_nickname(nickname: &str) -> bool {
    crate::nickname::validate_nickname(nickname)
}

/// Validate a reaction token before the Flutter UI sends it.
///
/// Single source of truth shared with the TUI/TUI reaction editor
/// ([`crate::reactions::validate_emoji`]). Exposed so the Flutter "Custom…"
/// reaction dialog can reject empty or overlong tokens without re-implementing
/// the rules in Dart. [`toggle_reaction`] re-validates on write, so this
/// is purely an early, user-facing check.
#[must_use]
pub fn validate_emoji(emoji: &str) -> bool {
    crate::reactions::validate_emoji(emoji).is_ok()
}

/// Default reaction choices offered by the UI.
///
/// The list comes from [`crate::reactions::QUICK_REACTIONS`] so Flutter's menu
/// and the TUI's number shortcuts cannot drift; both still validate tokens
/// through the same Rust rule before writing anything.
#[must_use]
pub fn quick_reactions() -> Vec<String> {
    crate::reactions::quick_reactions()
}

/// Human-readable network-size class ("Small" / "Medium" / "Large") for a peer
/// count. Mirrors [`crate::network::NetworkSize`] so the Flutter UI doesn't
/// re-derive the thresholds in Dart.
#[must_use]
pub fn network_size_label(peer_count: i64) -> String {
    crate::network::network_size_label(peer_count)
}

// --- Location sharing ---

// --- Identity lane ---

/// Resolve this install's user ID from its stored identity and binding.
///
/// Returns `None` until this install's peer ID is bound into some user's
/// device-set ([`crate::generated::models_queryable::DeviceBinding`]).
///
/// # Errors
/// Returns an error if the local peer ID cannot be resolved or the DB lookup
/// fails.
pub fn get_my_user_id() -> Result<Option<String>, String> {
    crate::mobile_api::get_my_user_id()
}

/// Send a device-binding `intro` request to a peer over the swarm.
///
/// # Errors
/// Returns an error if the request cannot be queued.
pub fn send_device_binding_intro(peer_id: String) -> Result<(), String> {
    crate::mobile_node::send_device_binding_intro(peer_id)
}

/// Mint a signed claim binding `device_pubkey` at `peer_id` into this
/// install's user, persist the local binding, and send the claim to the device.
///
/// # Errors
/// Returns an error if this install has no user, the claim cannot be minted,
/// or the request cannot be queued.
pub fn accept_device_binding(peer_id: String, device_pubkey: Vec<u8>) -> Result<(), String> {
    // FFI boundary: FRB's Dart `List<int>` only deserializes into an owned
    // `Vec<u8>`; `&[u8]` is unsupported by codegen 2.13.0. The owned bytes are
    // moved all the way into `mint_device_binding`, so nothing needs an allow.
    crate::mobile_node::accept_device_binding(peer_id, device_pubkey)
}

/// Send a signed friend request to a peer (public-DHT discovery, phase 3).
///
/// # Errors
/// Returns an error if the invite cannot be signed or queued.
pub fn send_friend_request(peer_id: String) -> Result<(), String> {
    crate::mobile_node::send_friend_request(peer_id)
}

/// Accept or decline a signed incoming friend request.
///
/// # Errors
/// Returns an error if the request is unknown or the decision cannot be queued.
pub fn respond_friend_request(
    request_id: String,
    responder: String,
    accepted: bool,
) -> Result<(), String> {
    crate::mobile_node::respond_friend_request(request_id, responder, accepted)
}

/// Place an outgoing call: mint a session id, queue its `invite`.
///
/// Returns the fresh `call_id` so the caller can track the session end-to-end
/// (a session ends via [`send_call_signal`] with kind `end`).
///
/// # Errors
/// Returns an error if the request is refused by the running node.
pub fn start_call(peer_id: String) -> Result<String, String> {
    crate::mobile_node::start_call(peer_id)
}

/// Queue a call signal (`accept`/`reject`/`end`) over the calls lane; `call_id`
/// is echoed by every kind and pins the session (mint a fresh one with
/// [`start_call`]).
///
/// # Errors
/// Returns an error if the request is refused by the running node.
pub fn send_call_signal(peer_id: String, call_id: String, kind: String) -> Result<(), String> {
    crate::mobile_node::send_call_signal(peer_id, call_id, kind)
}

/// Open the Rust-owned media session for an accepted call (calls lane, US-044).
/// Inbound voice arrives as a `call_media` event with decoded PCM in `audio`.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn start_call_media(call_id: String, peer_id: String) -> Result<(), String> {
    crate::mobile_node::start_call_media(call_id, peer_id)
}

/// Close the active media session (hang-up, reject, or leaving the call screen).
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn stop_call_media() -> Result<(), String> {
    crate::mobile_node::stop_call_media()
}

/// Encode and send one 16 kHz mono PCM block on the active session.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn send_call_media(call_id: String, pcm: Vec<i16>) -> Result<(), String> {
    crate::mobile_node::send_call_media(call_id, pcm)
}

/// Mute or unmute outgoing audio without tearing the session down.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn set_call_media_mute(muted: bool) -> Result<(), String> {
    crate::mobile_node::set_call_media_mute(muted)
}

/// Send a transient DM typing state (`true` = started, `false` = stopped) on the
/// dedicated typing lane (US-009). Fire-and-forget: no message is persisted or
/// receipt expected by the caller.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn send_typing(peer_id: String, is_typing: bool) -> Result<(), String> {
    crate::mobile_node::send_typing(peer_id, is_typing)
}

/// Toggle this install's reaction on a message and return the fresh aggregated
/// chips (US-008).
///
/// The change is applied locally first, then synced to the peers holding the
/// message on the dedicated reaction lane.
///
/// # Errors
/// Returns an error if the emoji is invalid or the local change cannot be saved.
pub fn toggle_reaction(
    msg_id: String,
    emoji: String,
) -> Result<Vec<crate::reactions::ReactionSummary>, String> {
    crate::mobile_node::toggle_reaction(msg_id, emoji)
}

/// Load the aggregated reactions for one message (US-008).
#[must_use]
pub fn get_reactions(msg_id: &str) -> Vec<crate::reactions::ReactionSummary> {
    crate::mobile_node::get_reactions(msg_id)
}

/// List the live devices bound to a user, most recent first.
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn get_user_devices(user_id: String) -> Result<Vec<MobileDeviceInfo>, String> {
    crate::mobile_api::get_user_devices(user_id)
}

/// Load the canonical Contacts-tab roster in a single round trip.
///
/// # Errors
/// Returns an error if the roster cannot be loaded.
pub fn get_contacts_with_stats() -> Result<Vec<MobileContactRow>, String> {
    crate::mobile_api::get_contacts_with_stats()
}

/// Read the persisted database encryption mode (defaults to identity-derived).
///
/// Web-only: the in-process FRB transport has no DB-encryption setting
/// (`FrbNodeApi` reports it unsupported), so codegen must not scan the
/// keychain types behind it.
///
/// # Errors
/// Returns an error if the config cannot be loaded.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_db_encryption_mode() -> Result<String, String> {
    let db_path = crate::db::get_database_url();
    let config = crate::db_encryption::load_config(&db_path);
    Ok(format!("{:?}", config.mode))
}

/// Persist a new database encryption mode. Takes effect on the next restart
/// (the running connection keeps its current key).
///
/// `passphrase` is required for `Passphrase` mode and ignored otherwise.
/// `os_keychain` availability is platform-dependent; falls back to
/// identity-derived when unavailable.
///
/// Web-only, like [`get_db_encryption_mode`]: no FRB binding is generated.
///
/// # Errors
/// Returns an error if the config cannot be saved or the mode is unknown.
#[flutter_rust_bridge::frb(ignore)]
pub fn set_db_encryption_mode(mode: &str, passphrase: Option<&str>) -> Result<(), String> {
    use crate::db_encryption::{DbEncryptionConfig, DbEncryptionMode, new_passphrase_salt};
    let db_path = crate::db::get_database_url();
    let mode = match mode {
        "identityDerived" | "IdentityDerived" => DbEncryptionMode::IdentityDerived,
        "passphrase" | "Passphrase" => DbEncryptionMode::Passphrase,
        "osKeychain" | "OsKeychain" => DbEncryptionMode::OsKeychain,
        "plainText" | "PlainText" => DbEncryptionMode::PlainText,
        other => return Err(format!("unknown encryption mode: {other}")),
    };
    let salt = if mode == DbEncryptionMode::Passphrase {
        match passphrase {
            Some(p) if !p.is_empty() => new_passphrase_salt().to_vec(),
            _ => return Err("passphrase is required for passphrase mode".to_string()),
        }
    } else {
        Vec::new()
    };
    let config = DbEncryptionConfig { mode, salt };
    crate::db_encryption::save_config(&db_path, &config).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/unit_api.rs"]
mod tests;
