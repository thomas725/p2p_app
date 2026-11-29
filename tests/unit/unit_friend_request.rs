#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction,
    clippy::used_underscore_binding,
    clippy::significant_drop_tightening
)]

use super::*;
use libp2p::identity::Keypair;
use serial_test::serial;
use std::sync::{Mutex, OnceLock};
use tempfile::TempDir;

fn db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn with_test_db(f: impl FnOnce()) {
    let _guard = db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    crate::db::set_db_url(db_path.to_str().expect("db path"));
    crate::db::init_database().expect("init db");
    f();
    crate::db::release_db_lock();
    crate::db::reset_db_url();
}

fn peer() -> PeerId {
    PeerId::from_public_key(&Keypair::generate_ed25519().public())
}

fn sign_with(request: &mut FriendRequest, sender: &Keypair) {
    request.public_key = sender.public().encode_protobuf();
    request.signature = sender
        .sign(&signing_bytes(request))
        .expect("sign friend request");
}

fn signed_request(
    kind: &str,
    sender: &Keypair,
    target: &PeerId,
    request_id: &str,
    decision: Option<&str>,
) -> FriendRequest {
    let mut request = FriendRequest {
        kind: kind.to_string(),
        request_id: request_id.to_string(),
        sender_peer_id: PeerId::from_public_key(&sender.public()).to_string(),
        target_peer_id: target.to_string(),
        display_label: None,
        user_id: None,
        decision: decision.map(str::to_string),
        public_key: Vec::new(),
        signature: Vec::new(),
        account_proof: None,
    };
    sign_with(&mut request, sender);
    request
}

/// Build the phase-4 proof an account holder attaches to a friend request.
fn account_proof(account: &Keypair, device: &Keypair) -> FriendRequestAccountProof {
    let user_id = crate::identity::user_id_from_account_pubkey(&account.public());
    let device_pubkey = device.public().encode_protobuf();
    let claim_id = "friend-account-proof".to_string();
    let signature = account
        .sign(&crate::identity::device_binding_claim_message(
            &user_id,
            &device_pubkey,
            &claim_id,
        ))
        .expect("sign account proof");
    FriendRequestAccountProof {
        user_id,
        account_pubkey: account.public().encode_protobuf(),
        device_pubkey,
        claim_id,
        signature,
    }
}

#[test]
fn signature_binds_the_request_to_the_observed_noise_peer() {
    let sender = Keypair::generate_ed25519();
    let observed = PeerId::from_public_key(&sender.public());
    let target = peer();
    let request = signed_request("invite", &sender, &target, "req-sender-binding", None);

    verify(&request, &observed).expect("own signed request verifies");
    assert!(
        verify(&request, &target).is_err(),
        "a valid signature from a different connected peer must be rejected"
    );

    let mut spoofed = request.clone();
    spoofed.sender_peer_id = target.to_string();
    assert!(
        verify(&spoofed, &observed).is_err(),
        "public key must derive the claimed sender"
    );

    let mut tampered = request;
    tampered.display_label = Some("Mallory".to_string());
    assert!(
        verify(&tampered, &observed).is_err(),
        "signed bytes cover the display label"
    );
}

#[test]
fn kind_and_decision_fields_must_agree() {
    let sender = Keypair::generate_ed25519();
    let sender_id = PeerId::from_public_key(&sender.public());
    let target = peer();
    let invite_with_decision = signed_request(
        "invite",
        &sender,
        &target,
        "req-invite-with-decision",
        Some("accept"),
    );
    assert!(verify(&invite_with_decision, &sender_id).is_err());

    let decision_without_verdict =
        signed_request("decision", &sender, &target, "req-empty-decision", None);
    assert!(verify(&decision_without_verdict, &sender_id).is_err());

    let unknown_decision = signed_request(
        "decision",
        &sender,
        &target,
        "req-unknown-decision",
        Some("maybe"),
    );
    assert!(verify(&unknown_decision, &sender_id).is_err());
}

#[test]
fn request_tracking_is_idempotent_and_responder_scoped() {
    let sender = Keypair::generate_ed25519();
    let sender_id = PeerId::from_public_key(&sender.public());
    let target = peer();
    let request = signed_request("invite", &sender, &target, "req-tracking", None);
    let request_id = request.request_id.clone();

    track_outgoing(&request).expect("track outgoing invite");
    assert_eq!(
        take_outgoing(&request_id, &target.to_string()),
        Some(target.to_string())
    );
    assert!(
        take_outgoing(&request_id, &sender_id.to_string()).is_none(),
        "a decision is consumed only once and only from its target"
    );

    assert!(store_incoming(&request), "first invite opens the prompt");
    assert!(
        !store_incoming(&request),
        "a retransmit must not open a second prompt"
    );
    assert!(has_incoming(&request_id, &sender_id.to_string()));
    assert!(
        !has_incoming(&request_id, &target.to_string()),
        "a foreign responder cannot decide this invite"
    );
    let taken = take_incoming(&request_id, &sender_id.to_string()).expect("take stored invite");
    assert_eq!(taken.request_id, request_id);
    assert!(
        take_incoming(&request_id, &sender_id.to_string()).is_none(),
        "the invite is taken once"
    );
    assert!(
        !store_incoming(&request),
        "a retransmit after answering stays idempotent"
    );
}

#[test]
fn incoming_notice_labels_the_proofless_account_hint_as_unverified() {
    let sender = Keypair::generate_ed25519();
    let sender_id = PeerId::from_public_key(&sender.public());
    let target = peer();
    let account = peer();
    let mut request = signed_request("invite", &sender, &target, "req-notice-hint", None);
    request.display_label = Some("Alice".to_string());
    request.user_id = Some(account.to_string());
    sign_with(&mut request, &sender);
    let verified = verify(&request, &sender_id).expect("valid invite");

    let notice = incoming_notice(&verified);
    assert!(notice.contains("Alice"));
    assert!(notice.contains(&account.to_string()));
    assert!(notice.contains("unverified"));
    assert!(
        notice.ends_with("\n\nAdd Alice to your contacts?"),
        "the Rust notice owns the consent question: {notice:?}"
    );
}

#[test]
fn incoming_notice_labels_a_verified_proof_as_verified() {
    let account = Keypair::generate_ed25519();
    let device = Keypair::generate_ed25519();
    let device_id = PeerId::from_public_key(&device.public());
    let target = peer();
    let proof = account_proof(&account, &device);
    let mut request = signed_request("invite", &device, &target, "req-notice-proof", None);
    request.display_label = Some("Alice".to_string());
    request.user_id = Some(proof.user_id.clone());
    request.account_proof = Some(proof.clone());
    sign_with(&mut request, &device);
    let verified = verify(&request, &device_id).expect("proof-bearing invite verifies");

    let notice = incoming_notice(&verified);
    assert_eq!(verified.verified_account(), Some(proof.user_id.as_str()));
    assert!(
        notice.contains(&format!("verified account {}", proof.user_id)),
        "a verified proof must not be described as a bare claim: {notice:?}"
    );
    assert!(!notice.contains("unverified"));
    assert!(notice.ends_with("\n\nAdd Alice to your contacts?"));
}

#[test]
fn incoming_notice_without_account_hint_keeps_the_existing_wording() {
    let sender = Keypair::generate_ed25519();
    let sender_id = PeerId::from_public_key(&sender.public());
    let target = peer();
    let mut request = signed_request("invite", &sender, &target, "req-notice-no-hint", None);
    request.display_label = Some("Alice".to_string());
    sign_with(&mut request, &sender);
    let verified = verify(&request, &sender_id).expect("valid invite");

    let notice = incoming_notice(&verified);
    assert!(notice.starts_with("Friend request from Alice ("));
    assert!(!notice.contains("unverified"));
    assert!(notice.ends_with("\n\nAdd Alice to your contacts?"));
}

#[cfg(feature = "test-utils")]
#[test]
#[serial(db)]
fn incoming_invite_writes_no_contact_but_accept_does() {
    with_test_db(|| {
        let sender = Keypair::generate_ed25519();
        let sender_id = PeerId::from_public_key(&sender.public());
        let local = crate::get_local_peer_id().expect("local peer");
        let mut request = signed_request("invite", &sender, &local, "req-persistence", None);
        request.display_label = Some("Alice".to_string());
        sign_with(&mut request, &sender);
        verify(&request, &sender_id).expect("valid invite");
        assert!(store_incoming(&request));

        assert!(
            !crate::peers::load_peers()
                .expect("load peers")
                .iter()
                .any(|p| p.peer_id == sender_id.to_string()),
            "an unanswered invite is live-only: it must not create a contact"
        );

        accept_contact(
            &sender_id.to_string(),
            request.display_label.as_deref(),
            request.account_proof.as_ref(),
        )
        .expect("persist accepted friend");
        assert!(
            crate::peers::load_peers()
                .expect("load peers")
                .iter()
                .any(|p| p.peer_id == sender_id.to_string())
        );
        assert_eq!(
            crate::get_peer_received_nickname(&sender_id.to_string()).expect("nickname"),
            Some("Alice".to_string())
        );
    });
}

#[cfg(feature = "test-utils")]
#[test]
#[serial(db)]
fn accept_contact_updates_received_nickname() {
    with_test_db(|| {
        let sender = Keypair::generate_ed25519();
        let sender_id = PeerId::from_public_key(&sender.public());
        let peer = sender_id.to_string();

        accept_contact(&peer, Some("Alice"), None).expect("first accept");
        assert_eq!(
            crate::get_peer_received_nickname(&peer).expect("nickname"),
            Some("Alice".to_string())
        );

        accept_contact(&peer, Some("Bob"), None).expect("second accept");
        assert_eq!(
            crate::get_peer_received_nickname(&peer).expect("nickname"),
            Some("Bob".to_string())
        );
    });
}

#[cfg(feature = "test-utils")]
#[test]
#[serial(db)]
fn accept_contact_ignores_invalid_display_label() {
    with_test_db(|| {
        let sender = Keypair::generate_ed25519();
        let peer = PeerId::from_public_key(&sender.public()).to_string();

        accept_contact(&peer, Some("bad name!"), None).expect("invalid label ignored");
        assert_eq!(
            crate::get_peer_received_nickname(&peer).expect("nickname"),
            None
        );

        accept_contact(&peer, Some("Alice"), None).expect("valid label");
        accept_contact(&peer, Some(""), None).expect("empty label ignored");
        assert_eq!(
            crate::get_peer_received_nickname(&peer).expect("nickname"),
            Some("Alice".to_string())
        );
    });
}

#[cfg(feature = "test-utils")]
#[test]
#[serial(db)]
fn declined_invite_leaves_no_contact() {
    with_test_db(|| {
        let sender = Keypair::generate_ed25519();
        let sender_id = PeerId::from_public_key(&sender.public());
        let local = crate::get_local_peer_id().expect("local peer");
        let request = signed_request(
            "invite",
            &sender,
            &local,
            "req-friend-decline-no-contact",
            None,
        );
        assert!(store_incoming(&request));

        // The user's decision consumes the pending invite; the decline path has
        // no contact-writing branch at all, so only the live prompt disappears.
        let taken = take_incoming(&request.request_id, &sender_id.to_string())
            .expect("take pending invite");
        assert_eq!(taken.request_id, request.request_id);
        assert!(
            !crate::peers::load_peers()
                .expect("load peers")
                .iter()
                .any(|p| p.peer_id == sender_id.to_string()),
            "declining must never persist the sender"
        );
    });
}

#[cfg(feature = "test-utils")]
#[test]
#[serial(db)]
fn accepted_contact_adds_owner_row_only_for_a_verified_device_mapping() {
    with_test_db(|| {
        let owner = crate::identity::provision_my_user(None, None).expect("provision local user");
        let contact_account = Keypair::generate_ed25519();
        let contact_user = crate::identity::user_id_from_account_pubkey(&contact_account.public());
        crate::identity::save_user(
            &contact_user,
            &contact_account.public().encode_protobuf(),
            None,
            None,
        )
        .expect("save contact account");

        let contact_peer = peer();
        crate::peers::save_peer(&contact_peer.to_string(), &[]).expect("save contact peer");
        let device_pubkey = contact_account.public().encode_protobuf();
        let claim_message = crate::identity::device_binding_claim_message(
            &contact_user,
            &device_pubkey,
            "friend-claim",
        );
        let claim = contact_account.sign(&claim_message).expect("sign claim");
        crate::identity::save_device_binding(
            &contact_user,
            &contact_peer.to_string(),
            &device_pubkey,
            "friend-claim",
            &claim,
            None,
        )
        .expect("bind contact device");

        accept_contact(&contact_peer.to_string(), None, None).expect("persist accepted friend");
        assert!(
            crate::identity::list_contacts(&owner)
                .expect("list contacts")
                .iter()
                .any(|c| c.contact_user_id == contact_user)
        );
    });
}

#[cfg(feature = "test-utils")]
#[test]
#[serial(db)]
fn account_proof_authorizes_owner_contact_without_a_local_binding() {
    with_test_db(|| {
        let owner = crate::identity::provision_my_user(None, None).expect("provision local user");
        let account = Keypair::generate_ed25519();
        let device = Keypair::generate_ed25519();
        let device_id = PeerId::from_public_key(&device.public());
        let device_id_str = device_id.to_string();
        let local = crate::get_local_peer_id().expect("local peer");
        let proof = account_proof(&account, &device);
        let mut request = signed_request("invite", &device, &local, "req-proof-owner", None);
        request.user_id = Some(proof.user_id.clone());
        request.account_proof = Some(proof.clone());
        request.display_label = Some("Alice".to_string());
        sign_with(&mut request, &device);

        verify(&request, &device_id).expect("proof-bearing invite verifies");
        assert!(
            crate::identity::find_user_id_for_peer(&device_id_str)
                .expect("lookup device")
                .is_none(),
            "no local binding may exist before acceptance"
        );
        assert!(store_incoming(&request));
        assert_eq!(
            pending_incoming_proof(&request.request_id, &device_id_str),
            Some(proof.clone()),
            "the TUI must be able to snapshot the proof while the invite is pending"
        );
        assert_eq!(
            pending_incoming_proof(&request.request_id, &local.to_string()),
            None,
            "a foreign peer cannot read another invite's proof"
        );

        accept_contact(
            &device_id_str,
            request.display_label.as_deref(),
            request.account_proof.as_ref(),
        )
        .expect("persist accepted friend");

        assert_eq!(
            crate::identity::find_user_id_for_peer(&device_id_str)
                .expect("lookup bound device")
                .as_deref(),
            Some(proof.user_id.as_str()),
        );
        assert!(
            crate::identity::find_user(&proof.user_id)
                .expect("lookup account")
                .is_some(),
            "the verified proof materializes the account root"
        );
        assert!(
            crate::identity::list_contacts(&owner)
                .expect("list contacts")
                .iter()
                .any(|c| c.contact_user_id == proof.user_id),
            "the verified account becomes an owner-level contact"
        );
    });
}

#[test]
fn invalid_account_proof_is_rejected_even_with_a_valid_install_signature() {
    let account = Keypair::generate_ed25519();
    let device = Keypair::generate_ed25519();
    let device_id = PeerId::from_public_key(&device.public());
    let target = peer();
    let mut request = signed_request("invite", &device, &target, "req-bad-proof", None);
    let mut proof = account_proof(&account, &device);
    proof.signature = vec![0; proof.signature.len()];
    request.user_id = Some(proof.user_id.clone());
    request.account_proof = Some(proof);
    sign_with(&mut request, &device);

    assert!(
        verify(&request, &device_id).is_err(),
        "the account signature is independent of the install signature"
    );
}

#[cfg(feature = "test-utils")]
#[test]
#[serial(db)]
fn repeated_verified_accept_is_idempotent_and_conflicting_mapping_is_rejected() {
    with_test_db(|| {
        crate::identity::provision_my_user(None, None).expect("provision local user");
        let account = Keypair::generate_ed25519();
        let device = Keypair::generate_ed25519();
        let device_id = PeerId::from_public_key(&device.public()).to_string();
        let local = crate::get_local_peer_id().expect("local peer");
        let proof = account_proof(&account, &device);
        let mut request = signed_request("invite", &device, &local, "req-proof-repeat", None);
        request.user_id = Some(proof.user_id.clone());
        request.account_proof = Some(proof.clone());
        sign_with(&mut request, &device);
        verify(&request, &device_id.parse::<PeerId>().expect("device id"))
            .expect("valid proof invite");

        for _ in 0..2 {
            accept_contact(&device_id, None, request.account_proof.as_ref())
                .expect("repeated accept stays idempotent");
        }
        assert_eq!(
            crate::identity::list_user_devices(&proof.user_id)
                .expect("list bound devices")
                .len(),
            1,
            "the same peer must not gain a second binding row"
        );

        let rival_account = Keypair::generate_ed25519();
        let rival_proof = account_proof(&rival_account, &device);
        let mut rival_request = signed_request("invite", &device, &local, "req-proof-rival", None);
        rival_request.user_id = Some(rival_proof.user_id.clone());
        rival_request.account_proof = Some(rival_proof.clone());
        sign_with(&mut rival_request, &device);
        verify(
            &rival_request,
            &device_id.parse::<PeerId>().expect("device id"),
        )
        .expect("rival proof is independently valid");

        assert!(
            accept_contact(&device_id, None, rival_request.account_proof.as_ref()).is_err(),
            "a device already bound to one account cannot be rebound to another"
        );
        assert_eq!(
            crate::identity::find_user_id_for_peer(&device_id)
                .expect("lookup device")
                .as_deref(),
            Some(proof.user_id.as_str()),
        );
    });
}

#[test]
fn account_proof_is_covered_by_the_install_signature() {
    let account = Keypair::generate_ed25519();
    let device = Keypair::generate_ed25519();
    let device_id = PeerId::from_public_key(&device.public());
    let target = peer();
    let mut request = signed_request("invite", &device, &target, "req-proof-tamper", None);
    let proof = account_proof(&account, &device);
    request.user_id = Some(proof.user_id.clone());
    request.account_proof = Some(proof);
    sign_with(&mut request, &device);
    verify(&request, &device_id).expect("valid signed invite");

    let mut tampered = request.clone();
    let proof = tampered.account_proof.as_mut().expect("proof is present");
    proof.claim_id = "replayed-claim".to_string();
    assert!(
        verify(&tampered, &device_id).is_err(),
        "a substituted account proof must break the install signature"
    );
}
