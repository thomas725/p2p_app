//! Device-binding claim lane, split out of [`super`].
//!
//! The hostile-device invariant lives here: a binding row only exists after
//! its signed claim verifies against that user's stored account pubkey.
//! User/contact/keystore core stays in the parent module; everything here is
//! re-exported through `crate::identity`.

use super::{
    ensure_user_root, find_user, find_user_id_for_peer, get_stored_account_key,
    set_user_display_seams, user_id_from_account_pubkey,
};
use crate::generated::models_insertable::NewDeviceBinding;
use crate::generated::models_queryable::DeviceBinding;
use crate::generated::schema::device_bindings;
use color_eyre::eyre::WrapErr;
use diesel::prelude::*;
use diesel::{ExpressionMethods, OptionalExtension, QueryDsl, RunQueryDsl};

/// The exact bytes a device-binding claim signs over: `user_id ‖
/// device_pubkey ‖ claim_id`.
///
/// Both the verifier ([`verify_device_binding_claim`]) and the minters
/// ([`provision_my_user`], [`mint_device_binding`]) build the message through
/// this single helper, so signing and verification can never diverge byte-for-
/// byte. Note the committed layout does **not** include `bound_at` (the design
/// doc lists it, but the published verify + tests don't sign it; `bound_at` is
/// carried for display and ordering only).
#[must_use]
pub fn device_binding_claim_message(
    user_id: &str,
    device_pubkey: &[u8],
    claim_id: &str,
) -> Vec<u8> {
    let mut message = Vec::new();
    message.extend_from_slice(user_id.as_bytes());
    message.extend_from_slice(device_pubkey);
    message.extend_from_slice(claim_id.as_bytes());
    message
}

/// Verify a signed device-binding claim.
///
/// Two signers are accepted (hostile-device invariant preserved):
///
/// 1. The target user's **account key** — the root of trust. A claim signed by
///    it always verifies.
/// 2. An **already-bound sibling device** of the same user: the sender's
///    `peer_id` must resolve (via [`find_user_id_for_peer`]) to the same
///    `user_id`, and the signature must check out against that device's stored
///    pubkey. This widens the set of devices that may add further devices
///    without handing out the account private key.
///
/// `sender_peer_id` is the peer that transmitted the claim (the minting
/// device). It is `None` for locally minted claims that were signed with the
/// account key, in which case only path 1 applies.
///
/// The claim signs `user_id ‖ device_pubkey ‖ claim_id`
/// ([`device_binding_claim_message`]).
///
/// # Errors
/// Returns an error if the user is unknown or a database lookup fails.
pub fn verify_device_binding_claim(
    user_id: &str,
    device_pubkey: &[u8],
    claim_id: &str,
    claim: &[u8],
    sender_peer_id: Option<&str>,
) -> color_eyre::Result<bool> {
    let Some(user) = find_user(user_id)? else {
        return Ok(false);
    };
    let message = device_binding_claim_message(user_id, device_pubkey, claim_id);

    // Path 1: the account key (root of trust).
    if let Ok(account_pubkey) =
        libp2p_identity::PublicKey::try_decode_protobuf(&user.account_pubkey)
        && account_pubkey.verify(&message, claim)
    {
        return Ok(true);
    }

    // Path 2: an already-bound sibling device of the same user.
    if let Some(sender) = sender_peer_id
        && find_user_id_for_peer(sender)?.as_deref() == Some(user_id)
    {
        // Look up the sender's stored device pubkey.
        let conn = &mut crate::sqlite_connect()?;
        let sender_pubkey_bytes: Option<Vec<u8>> = device_bindings::table
            .filter(device_bindings::peer_id.eq(sender))
            .filter(device_bindings::revoked_at.is_null())
            .select(device_bindings::device_pubkey)
            .first(conn)
            .optional()
            .wrap_err("failed to look up sender device pubkey")?;
        if let Some(bytes) = sender_pubkey_bytes
            && let Ok(sender_pubkey) = libp2p_identity::PublicKey::try_decode_protobuf(&bytes)
            && sender_pubkey.verify(&message, claim)
        {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Verify a self-contained account→device proof without any local DB state.
///
/// This is the phase-4 friend-request path: the proof carries both the account
/// pubkey and the device claim signature, so the receiver can check that
/// `user_id` is the peer id of that key and that the key signed the claim for
/// the device. No pre-existing `users`/`device_bindings` row is needed — unlike
/// [`verify_device_binding_claim`], which resolves the account key locally.
///
/// Malformed inputs are treated as failed verification; this pure predicate
/// never returns an error.
#[must_use]
pub fn verify_account_device_proof(
    user_id: &str,
    account_pubkey: &[u8],
    device_pubkey: &[u8],
    claim_id: &str,
    signature: &[u8],
) -> bool {
    let Ok(account_key) = libp2p_identity::PublicKey::try_decode_protobuf(account_pubkey) else {
        return false;
    };
    if user_id_from_account_pubkey(&account_key) != user_id {
        return false;
    }
    account_key.verify(
        &device_binding_claim_message(user_id, device_pubkey, claim_id),
        signature,
    )
}

/// Verify and apply a device-binding claim received from the network.
///
/// This is the single choke point for the receive path. It holds the
/// hostile-device invariant end-to-end: an unauthenticated claim can never
/// overwrite a known account's display seams, because those are written only
/// after the signature verifies and the binding is accepted. The claim must
/// also be *about this install* (`peer_id` + `device_pubkey`), checked before
/// any row is inserted.
///
/// `sender_peer_id` is the peer that transmitted the claim (sibling path);
/// `local_peer_id` / `local_device_pubkey` identify the receiving install.
/// An identical retransmit that already bound this device is accepted.
///
/// # Errors
/// Returns an error if the claim is malformed, names another device, fails
/// verification, or any persistence step fails.
pub fn receive_device_binding_claim(
    request: &crate::behavior::DeviceBindingRequest,
    sender_peer_id: &str,
    local_peer_id: &str,
    local_device_pubkey: &[u8],
) -> color_eyre::Result<String> {
    let user_id = request
        .user_id
        .clone()
        .ok_or_else(|| color_eyre::eyre::eyre!("claim carries no user_id"))?;
    let account_pubkey = request
        .account_pubkey
        .clone()
        .ok_or_else(|| color_eyre::eyre::eyre!("claim carries no account_pubkey"))?;
    let claim_id = request
        .claim_id
        .clone()
        .ok_or_else(|| color_eyre::eyre::eyre!("claim carries no claim_id"))?;
    let signature = request
        .signature
        .clone()
        .ok_or_else(|| color_eyre::eyre::eyre!("claim carries no signature"))?;

    // The claim must target this device. Check before touching the DB so a
    // claim about somebody else leaves no rows behind at all.
    if request.peer_id != local_peer_id {
        return Err(color_eyre::eyre::eyre!(
            "claim names a different device than this node"
        ));
    }
    if request.device_pubkey != local_device_pubkey {
        return Err(color_eyre::eyre::eyre!(
            "claim names a different device key than this install's"
        ));
    }

    // Materialize the root without display data so verification can read the
    // stored account key. An existing user's key and seams are left intact.
    ensure_user_root(&user_id, &account_pubkey)?;

    // Verify before persisting anything derived from the claim's display lane.
    if !verify_device_binding_claim(
        &user_id,
        &request.device_pubkey,
        &claim_id,
        &signature,
        Some(sender_peer_id),
    )? {
        return Err(color_eyre::eyre::eyre!(
            "device-binding claim failed verification for user {user_id}"
        ));
    }

    match save_device_binding(
        &user_id,
        &request.peer_id,
        &request.device_pubkey,
        &claim_id,
        &signature,
        Some(sender_peer_id),
    ) {
        Ok(_) => {}
        // An identical claim already bound this device into the same user.
        Err(_)
            if find_user_id_for_peer(&request.peer_id)
                .unwrap_or(None)
                .as_deref()
                == Some(user_id.as_str()) => {}
        Err(e) => return Err(e),
    }

    // Only now — verification succeeded and the device is bound — may the
    // unauthenticated display seams be applied to the account row.
    set_user_display_seams(
        &user_id,
        request.self_username.as_deref(),
        request.self_nickname.as_deref(),
    )?;

    Ok(user_id)
}

/// Bind a device into a user's device-set, **only after its claim verifies**
/// against that user's account key (hostile-device invariant).
///
/// # Errors
/// Returns an error if the claim fails verification or the insert fails.
pub fn save_device_binding(
    user_id: &str,
    peer_id: &str,
    device_pubkey: &[u8],
    claim_id: &str,
    claim: &[u8],
    sender_peer_id: Option<&str>,
) -> color_eyre::Result<DeviceBinding> {
    if !verify_device_binding_claim(user_id, device_pubkey, claim_id, claim, sender_peer_id)? {
        return Err(color_eyre::eyre::eyre!(
            "device-binding claim failed verification for user {user_id}"
        ));
    }
    let conn = &mut crate::sqlite_connect()?;
    let new_binding = NewDeviceBinding {
        claim_id: claim_id.to_string(),
        user_id: user_id.to_string(),
        peer_id: peer_id.to_string(),
        device_pubkey: device_pubkey.to_vec(),
        claim: claim.to_vec(),
    };
    diesel::insert_into(device_bindings::table)
        .values(&new_binding)
        .returning(DeviceBinding::as_returning())
        .get_result(conn)
        .wrap_err("failed to save device binding")
}

/// List live (unrevoked) devices bound to a user, most recent first.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn list_user_devices(user_id: &str) -> color_eyre::Result<Vec<DeviceBinding>> {
    let conn = &mut crate::sqlite_connect()?;
    device_bindings::table
        .filter(device_bindings::user_id.eq(user_id))
        .filter(device_bindings::revoked_at.is_null())
        .order_by(device_bindings::bound_at.desc())
        .select(DeviceBinding::as_select())
        .load(conn)
        .wrap_err("failed to list user devices")
}

/// Sign a device-binding claim over `user_id ‖ device_pubkey ‖ claim_id` with
/// the account keypair ([`device_binding_claim_message`]).
///
/// # Errors
/// Returns an error if signing fails.
pub fn sign_device_binding_claim(
    account_key: &libp2p_identity::Keypair,
    user_id: &str,
    device_pubkey: &[u8],
    claim_id: &str,
) -> color_eyre::Result<Vec<u8>> {
    account_key
        .sign(&device_binding_claim_message(
            user_id,
            device_pubkey,
            claim_id,
        ))
        .wrap_err("failed to sign device-binding claim")
}

/// Build the `intro` request that advertises this device and its account.
///
/// The `intro` lets an account holder decide whether to mint a claim for the
/// device. It never requires prior provisioning — an unprovisioned device can
/// still be introduced and later bound by the account holder's explicit accept.
///
/// # Errors
/// Returns an error if the local peer ID or keypair cannot be loaded.
pub fn intro_device_binding_request() -> color_eyre::Result<crate::behavior::DeviceBindingRequest> {
    let peer_id = crate::get_local_peer_id()?.to_string();
    let device_pubkey = crate::get_libp2p_identity()?.public().encode_protobuf();
    let (user_id, self_username, self_nickname) = match find_user_id_for_peer(&peer_id)? {
        Some(uid) => match find_user(&uid)? {
            Some(user) => (
                Some(uid),
                user.self_username.as_deref().map(str::to_string),
                user.self_nickname.as_deref().map(str::to_string),
            ),
            None => (Some(uid), None, None),
        },
        None => (None, None, None),
    };
    Ok(crate::behavior::DeviceBindingRequest {
        kind: "intro".to_string(),
        user_id,
        account_pubkey: None,
        self_username,
        self_nickname,
        peer_id,
        device_pubkey,
        claim_id: None,
        bound_at: None,
        signature: None,
    })
}

/// Mint a signed device-binding claim for a device into **our** account.
///
/// The claim is persisted locally (so our own Contacts collapse that peer into
/// our user immediately), and returned ready to send to the device.
///
/// Requires this install to be provisioned (account key present). The claim is
/// signed over `user_id ‖ device_pubkey ‖ claim_id` and will only be accepted
/// by the target device — which stores it only after re-verifying against our
/// account pubkey.
///
/// # Errors
/// Returns an error if this install has no user/account key, the claim cannot
/// be signed or stored, or the local binding insert fails.
pub fn mint_device_binding(
    peer_id: &str,
    device_pubkey: impl AsRef<[u8]>,
) -> color_eyre::Result<crate::behavior::DeviceBindingRequest> {
    let device_pubkey = device_pubkey.as_ref();
    let local_peer = crate::get_local_peer_id()?.to_string();
    let Some(user_id) = find_user_id_for_peer(&local_peer)? else {
        return Err(color_eyre::eyre::eyre!(
            "this install has no user yet; provision one first"
        ));
    };
    let Some(user) = find_user(&user_id)? else {
        return Err(color_eyre::eyre::eyre!(
            "user {user_id} missing its account row"
        ));
    };

    // Signer selection: the account key when this install holds it (the
    // account holder), otherwise the local install key (a sibling device that
    // was bound into the user earlier). The latter widens the set of devices
    // that may add further devices without handing out the account private key.
    let account_key = get_stored_account_key()?;
    let signer: libp2p_identity::Keypair = match &account_key {
        Some(key) => key.clone(),
        None => crate::get_libp2p_identity()?,
    };
    let has_account_key = account_key.is_some();

    let account_pubkey_bytes = if has_account_key {
        signer.public().encode_protobuf()
    } else {
        user.account_pubkey.clone()
    };

    let claim_id = crate::gen_msg_id();
    let bound_at = crate::current_timestamp();
    let claim = sign_device_binding_claim(&signer, &user_id, device_pubkey, &claim_id)?;
    // The device-binding FK requires the peer row to exist: ensure the target
    // does (it normally does — it sent us the intro — but be safe).
    crate::peers::save_peer(peer_id, &[])?;
    save_device_binding(
        &user_id,
        peer_id,
        device_pubkey,
        &claim_id,
        &claim,
        Some(&local_peer),
    )?;
    Ok(crate::behavior::DeviceBindingRequest {
        kind: "claim".to_string(),
        user_id: Some(user_id),
        account_pubkey: Some(account_pubkey_bytes),
        self_username: user.self_username,
        self_nickname: user.self_nickname,
        peer_id: peer_id.to_string(),
        device_pubkey: device_pubkey.to_vec(),
        claim_id: Some(claim_id),
        bound_at: Some(bound_at),
        signature: Some(claim),
    })
}
