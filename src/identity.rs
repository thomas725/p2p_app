//! Identity lane (§11 of the backlog; design doc 2026-09-21). Typed DB API for
//! the three identity-lane tables (`users`, `device_bindings`, `contacts`).
//!
//! Hostile-device invariant (enforced here, not trusted): a `device_bindings`
//! row only exists after its signed claim verifies against **that user's**
//! stored account pubkey. A device that lacks a foreign account key can never
//! mint a binding into a foreign user's device-set, because it cannot produce a
//! claim that verifies against that foreign account key. `save_device_binding`
//! refuses to insert unless `verify_device_binding_claim` succeeds first.

use crate::generated::models_insertable::{NewContact, NewUser};
use crate::generated::models_queryable::{Contact, User};
use crate::generated::schema::{contacts, device_bindings, identities, users};
use color_eyre::eyre::{WrapErr, bail, ensure};
use diesel::prelude::*;
use diesel::{ExpressionMethods, OptionalExtension, QueryDsl, RunQueryDsl};

mod binding;

pub use binding::{
    device_binding_claim_message, intro_device_binding_request, list_user_devices,
    mint_device_binding, receive_device_binding_claim, save_device_binding,
    sign_device_binding_claim, verify_account_device_proof, verify_device_binding_claim,
};

/// Persist a stable account (root of trust). Idempotent on `user_id`: an
/// existing account keeps its `account_pubkey` (the root never changes);
/// only the self-username/nickname seams may be refreshed.
///
/// # Errors
/// Returns an error if the insert/update fails.
pub fn save_user(
    user_id: &str,
    account_pubkey: &[u8],
    self_username: Option<&str>,
    self_nickname: Option<&str>,
) -> color_eyre::Result<User> {
    let conn = &mut crate::sqlite_connect()?;
    let self_username = self_username.map(str::to_string);
    let self_nickname = self_nickname.map(str::to_string);
    let new_user = NewUser {
        user_id: user_id.to_string(),
        account_pubkey: account_pubkey.to_vec(),
        self_username: self_username.clone(),
        self_nickname: self_nickname.clone(),
    };
    diesel::insert_into(users::table)
        .values(&new_user)
        .on_conflict(users::user_id)
        .do_update()
        .set((
            users::self_username.eq(self_username),
            users::self_nickname.eq(self_nickname),
        ))
        .returning(User::as_returning())
        .get_result(conn)
        .wrap_err("failed to save user")
}

/// Insert the account root for a `user_id` if it does not exist yet, without
/// touching display seams.
///
/// Unlike [`save_user`], this never overwrites an existing row: a known
/// account's stored `account_pubkey` and self-declared display names stay
/// authoritative. The receive path uses this to materialize the root so the
/// claim signature can be verified *before* any unauthenticated display data
/// from a network request is persisted.
///
/// # Errors
/// Returns an error if the insert fails.
pub fn ensure_user_root(user_id: &str, account_pubkey: &[u8]) -> color_eyre::Result<()> {
    let conn = &mut crate::sqlite_connect()?;
    diesel::insert_into(users::table)
        .values(NewUser {
            user_id: user_id.to_string(),
            account_pubkey: account_pubkey.to_vec(),
            self_username: None,
            self_nickname: None,
        })
        .on_conflict_do_nothing()
        .execute(conn)
        .wrap_err("failed to ensure user root")?;
    Ok(())
}

/// Refresh the self-declared display names of an account.
///
/// Call only after [`verify_device_binding_claim`] succeeded for a claim
/// carrying these fields: they are unauthenticated (not covered by the claim
/// signature) and must never be persisted for a rejected claim.
///
/// # Errors
/// Returns an error if the update fails.
pub fn set_user_display_seams(
    user_id: &str,
    self_username: Option<&str>,
    self_nickname: Option<&str>,
) -> color_eyre::Result<()> {
    let conn = &mut crate::sqlite_connect()?;
    diesel::update(users::table)
        .filter(users::user_id.eq(user_id))
        .set((
            users::self_username.eq(self_username),
            users::self_nickname.eq(self_nickname),
        ))
        .execute(conn)
        .wrap_err("failed to update user display seams")?;
    Ok(())
}

/// Look up an account by stable `user_id`.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn find_user(user_id: &str) -> color_eyre::Result<Option<User>> {
    let conn = &mut crate::sqlite_connect()?;
    users::table
        .filter(users::user_id.eq(user_id))
        .select(User::as_select())
        .first(conn)
        .optional()
        .wrap_err("failed to look up user")
}

/// Bulk lookup: map several `user_id`s to their full account rows in one round
/// trip.
///
/// Feeds the canonical contact-roster display-name resolution
/// (`contacts::load_contacts`), which needs each grouped user's
/// `self_nickname`/`self_username` but would otherwise pay one query per user.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn find_users(
    user_ids: &[String],
) -> color_eyre::Result<std::collections::HashMap<String, User>> {
    let conn = &mut crate::sqlite_connect()?;
    users::table
        .filter(users::user_id.eq_any(user_ids))
        .select(User::as_select())
        .load::<User>(conn)
        .map(|rows| rows.into_iter().map(|u| (u.user_id.clone(), u)).collect())
        .wrap_err("failed to look up users")
}

/// Resolve the user bound to a given device peer ID.
///
/// This is the reverse edge of [`list_user_devices`]: given the peer ID of a
/// bound device, return the user it belongs to. Returns `None` when the peer
/// is not bound to any user.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn find_user_id_for_peer(peer_id: &str) -> color_eyre::Result<Option<String>> {
    let conn = &mut crate::sqlite_connect()?;
    find_user_id_for_peer_conn(conn, peer_id)
}

/// Resolve a peer's user on an existing connection.
///
/// Share submissions run this inside their write transaction, so the ACL sees
/// the same committed state as the revision check and the manifest write.
///
/// # Errors
/// Returns an error if the binding query fails.
pub(crate) fn find_user_id_for_peer_conn(
    conn: &mut diesel::SqliteConnection,
    peer_id: &str,
) -> color_eyre::Result<Option<String>> {
    device_bindings::table
        .filter(device_bindings::peer_id.eq(peer_id))
        .filter(device_bindings::revoked_at.is_null())
        .select(device_bindings::user_id)
        .first(conn)
        .optional()
        .wrap_err("failed to resolve user for peer")
}

/// Bulk reverse lookup: map each live-bound device peer ID to its user in one
/// round trip.
///
/// Feeds the canonical contact-roster grouping (`contacts::load_contacts`),
/// which would otherwise pay one query per peer. Peers with no live binding
/// (or with no `device_bindings` row at all) are simply absent from the map.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn find_user_ids_for_peers(
    peer_ids: &[String],
) -> color_eyre::Result<std::collections::HashMap<String, String>> {
    let conn = &mut crate::sqlite_connect()?;
    device_bindings::table
        .filter(device_bindings::peer_id.eq_any(peer_ids))
        .filter(device_bindings::revoked_at.is_null())
        .select((device_bindings::peer_id, device_bindings::user_id))
        .load::<(String, String)>(conn)
        .map(|rows| rows.into_iter().collect())
        .wrap_err("failed to resolve users for peers")
}

/// Resolve this install's user ID from its stored identity and self-binding.
///
/// Returns `None` before the install has been provisioned and bound to a user
/// (the TUI and mobile both auto-provision at start, so it is `Some` on any
/// running install).
///
/// # Errors
/// Returns an error if the local peer ID cannot be resolved or the DB lookup
/// fails.
pub fn my_user_id() -> color_eyre::Result<Option<String>> {
    let local_peer = crate::get_local_peer_id()?.to_string();
    find_user_id_for_peer(&local_peer)
}

/// The devices bound into this install's user, newest first, as
/// `(peer_id, bound_at)` pairs.
///
/// Empty before the install belongs to a user (see [`my_user_id`]); formatting
/// of `bound_at` is left to the caller (`crate::format_peer_datetime`).
///
/// # Errors
/// Returns an error if the local peer/user cannot be resolved or the DB query
/// fails.
pub fn my_user_devices() -> color_eyre::Result<Vec<(String, chrono::NaiveDateTime)>> {
    match my_user_id()? {
        Some(user_id) => Ok(list_user_devices(&user_id)?
            .into_iter()
            .map(|d| (d.peer_id, d.bound_at))
            .collect()),
        None => Ok(Vec::new()),
    }
}

/// Update the user-level nickname this install announces to its contacts.
///
/// No-op when this install is not provisioned (there is no `users` row to
/// update); the canonical device-level self nickname stay authoritative in
/// that case (`identities.self_nickname`). This is the announced-name seam the
/// two-sided-nickname rule (`nickname_override` → `users.self_nickname` →
/// device) reads on the receiver side.
///
/// # Errors
/// Returns an error if the local peer/user cannot be resolved or the update
/// fails.
pub fn set_my_user_nickname(nickname: &str) -> color_eyre::Result<()> {
    let Some(user_id) = my_user_id()? else {
        return Ok(());
    };
    let conn = &mut crate::sqlite_connect()?;
    diesel::update(users::table)
        .filter(users::user_id.eq(&user_id))
        .set(users::self_nickname.eq(nickname))
        .execute(conn)?;
    Ok(())
}

/// Set this install's owner-side display name for a user contact.
///
/// The owner is always derived from the local device binding, so a frontend
/// cannot claim to write an override for another user. `None` clears an
/// existing override (and is a no-op when there is no row yet). The nickname
/// rules are validated here, not in a frontend, and a missing/unknown contact
/// or an unprovisioned local user is refused rather than creating a row that no
/// roster can ever display.
///
/// # Errors
/// Returns an error if the local user is unavailable, the target is not a known
/// user, the nickname is invalid, or the upsert fails.
pub fn set_contact_nickname(
    contact_user_id: String,
    nickname: Option<String>,
) -> color_eyre::Result<()> {
    let nickname = nickname.and_then(|name| {
        let trimmed = name.trim().to_string();
        (!trimmed.is_empty()).then_some(trimmed)
    });
    let Some(owner_user_id) = my_user_id()? else {
        bail!("cannot set a contact nickname before this install is bound to a user");
    };
    ensure!(
        contact_user_id != owner_user_id,
        "an install cannot nickname itself as a contact"
    );
    if find_user(&contact_user_id)?.is_none() {
        bail!("contact user {contact_user_id} is unknown");
    }
    if let Some(name) = &nickname {
        ensure!(
            crate::nickname::validate_nickname(name),
            "invalid contact nickname: letters, numbers or dashes (max 20 characters)"
        );
    }

    let conn = &mut crate::sqlite_connect()?;
    let target = contacts::table
        .filter(contacts::owner_user_id.eq(&owner_user_id))
        .filter(contacts::contact_user_id.eq(&contact_user_id));
    match nickname {
        Some(name) => {
            let new_contact = NewContact {
                owner_user_id,
                contact_user_id,
                nickname_override: Some(name.clone()),
            };
            diesel::insert_into(contacts::table)
                .values(&new_contact)
                .on_conflict((contacts::owner_user_id, contacts::contact_user_id))
                .do_update()
                .set(contacts::nickname_override.eq(name))
                .execute(conn)
                .wrap_err("failed to set contact nickname")?;
        }
        None => {
            diesel::update(target)
                .set(contacts::nickname_override.eq(None::<String>))
                .execute(conn)
                .wrap_err("failed to clear contact nickname")?;
        }
    }
    Ok(())
}

/// Add a verified user contact idempotently.
///
/// Used only after a signed friend request was explicitly accepted and the
/// peer's device→user mapping was resolved locally. Callers must not pass an
/// unverified claimed account id, and an install cannot contact itself.
///
/// # Errors
/// Returns an error if the target user is unknown or the insert fails.
pub fn add_contact(owner_user_id: &str, contact_user_id: &str) -> color_eyre::Result<()> {
    ensure!(
        owner_user_id != contact_user_id,
        "an install cannot contact itself"
    );
    ensure!(
        find_user(contact_user_id)?.is_some(),
        "contact user {contact_user_id} is unknown"
    );
    let conn = &mut crate::sqlite_connect()?;
    let new_contact = NewContact {
        owner_user_id: owner_user_id.to_string(),
        contact_user_id: contact_user_id.to_string(),
        nickname_override: None,
    };
    diesel::insert_into(contacts::table)
        .values(&new_contact)
        .on_conflict((contacts::owner_user_id, contacts::contact_user_id))
        .do_nothing()
        .execute(conn)
        .wrap_err("failed to add contact")?;
    Ok(())
}

/// List a user's contacts.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn list_contacts(owner_user_id: &str) -> color_eyre::Result<Vec<Contact>> {
    let conn = &mut crate::sqlite_connect()?;
    contacts::table
        .filter(contacts::owner_user_id.eq(owner_user_id))
        .order_by(contacts::added_at.asc())
        .select(Contact::as_select())
        .load(conn)
        .wrap_err("failed to list contacts")
}

/// Derive the canonical account `user_id` from the account public key.
///
/// The `user_id` is the peer ID of the key itself; nodes that adopt the same
/// account key converge on the same `user_id`, which is what makes the account
/// portable across devices.
#[must_use]
pub fn user_id_from_account_pubkey(pubkey: &libp2p_identity::PublicKey) -> String {
    libp2p::PeerId::from_public_key(pubkey).to_string()
}

/// Persist the account keypair that signs this install's device-binding claims.
///
/// The key is stored on the `identities` row's `account_key` column (NULL until
/// this install provisions a user). Retaining the private account key is a
/// deliberate deviation from the design doc's "identities unchanged" (§11):
/// sibling-device claims can only be minted by the account holder, so the
/// provisioning, self-binding, and accepting flows all need it locally. It
/// unlocks display of the peer id → account mapping but never leaves the
/// device.
///
/// # Errors
/// Returns an error if the identity row cannot be updated or the key cannot be
/// encoded.
pub fn store_account_key(account_key: &libp2p_identity::Keypair) -> color_eyre::Result<()> {
    let encoded = account_key
        .to_protobuf_encoding()
        .wrap_err("failed to encode account key")?;
    let conn = &mut crate::sqlite_connect()?;
    diesel::update(identities::table)
        .set(identities::account_key.eq(Some(encoded)))
        .execute(conn)
        .wrap_err("failed to store account key")?;
    Ok(())
}

/// Load the stored account keypair, if this install has provisioned a user.
///
/// # Errors
/// Returns an error if the identity row cannot be read or the stored key is
/// invalid.
pub fn get_stored_account_key() -> color_eyre::Result<Option<libp2p_identity::Keypair>> {
    let conn = &mut crate::sqlite_connect()?;
    let encoded: Option<Vec<u8>> = identities::table
        .select(identities::account_key)
        .first(conn)
        .optional()
        .wrap_err("failed to read stored account key")?
        .flatten();
    match encoded {
        Some(bytes) => Ok(Some(
            libp2p_identity::Keypair::from_protobuf_encoding(&bytes)
                .wrap_err("stored account key is invalid")?,
        )),
        None => Ok(None),
    }
}

/// Provision this install as a user.
///
/// Mints a fresh account keypair (unless a previous interrupted attempt left
/// one stored), derives the root `user_id` from it, stores the account key,
/// persists the account, and signs our own first device-binding claim so the
/// install's peer ID is bound into its own user's device-set.
///
/// Idempotent and retry-safe: if this install is already bound into a user,
/// returns that `user_id` without touching anything; otherwise a stored account
/// key is reused, so a retry after a partial failure converges on the same
/// account root instead of replacing it with a fresh one.
///
/// # Errors
/// Returns an error if any persistence or signing step fails, including when a
/// stored account key exists but cannot be decoded (rather than silently
/// replacing the account root with a different key).
pub fn provision_my_user(
    self_username: Option<&str>,
    self_nickname: Option<&str>,
) -> color_eyre::Result<String> {
    let peer_id = crate::get_local_peer_id()?.to_string();
    if let Some(user_id) = find_user_id_for_peer(&peer_id)? {
        return Ok(user_id);
    }
    // Resume an interrupted provisioning from the stored key rather than
    // minting a new root: the key is written before the user row, so any partial
    // state carries the root we must keep.
    let account_key =
        get_stored_account_key()?.unwrap_or_else(libp2p_identity::Keypair::generate_ed25519);
    let user_id = user_id_from_account_pubkey(&account_key.public());
    // Store the key first: a crash before `save_user` leaves only a key, which
    // the next attempt reuses. Storing it last would orphan user rows and let a
    // retry overwrite the stored key with a different account root.
    store_account_key(&account_key)?;
    save_user(
        &user_id,
        &account_key.public().encode_protobuf(),
        self_username,
        self_nickname,
    )?;
    // The device-binding FK requires the peer row to exist: ensure ours does.
    crate::peers::save_peer(&peer_id, &[])?;
    let device_pubkey = crate::get_libp2p_identity()?.public().encode_protobuf();
    let claim_id = crate::gen_msg_id();
    let claim = sign_device_binding_claim(&account_key, &user_id, &device_pubkey, &claim_id)?;
    save_device_binding(&user_id, &peer_id, &device_pubkey, &claim_id, &claim, None)?;
    Ok(user_id)
}

#[cfg(test)]
#[path = "../tests/unit/unit_identity.rs"]
mod tests;
