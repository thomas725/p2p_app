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
    };
    sign_with(&mut request, sender);
    request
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
fn incoming_notice_labels_the_account_hint_as_unverified() {
    let sender = Keypair::generate_ed25519();
    let target = peer();
    let account = peer();
    let mut request = signed_request("invite", &sender, &target, "req-notice-hint", None);
    request.display_label = Some("Alice".to_string());
    request.user_id = Some(account.to_string());
    sign_with(&mut request, &sender);

    let notice = incoming_notice(&request);
    assert!(notice.contains("Alice"));
    assert!(notice.contains(&account.to_string()));
    assert!(notice.contains("unverified"));
}

#[test]
fn incoming_notice_without_account_hint_keeps_the_existing_wording() {
    let sender = Keypair::generate_ed25519();
    let target = peer();
    let mut request = signed_request("invite", &sender, &target, "req-notice-no-hint", None);
    request.display_label = Some("Alice".to_string());
    sign_with(&mut request, &sender);

    let notice = incoming_notice(&request);
    assert!(notice.starts_with("Friend request from Alice ("));
    assert!(!notice.contains("unverified"));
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

        accept_contact(&sender_id.to_string(), request.display_label.as_deref())
            .expect("persist accepted friend");
        assert!(
            crate::peers::load_peers()
                .expect("load peers")
                .iter()
                .any(|p| p.peer_id == sender_id.to_string())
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

        accept_contact(&contact_peer.to_string(), None).expect("persist accepted friend");
        assert!(
            crate::identity::list_contacts(&owner)
                .expect("list contacts")
                .iter()
                .any(|c| c.contact_user_id == contact_user)
        );
    });
}
