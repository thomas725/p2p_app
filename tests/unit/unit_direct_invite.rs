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

fn local_peer() -> PeerId {
    crate::get_local_peer_id().expect("local peer")
}

fn signed_invite(addresses: Vec<String>, issued_at: u64, expires_at: u64) -> DirectInvite {
    let key = crate::get_libp2p_identity().expect("identity");
    let peer_id = key.public().to_peer_id().to_string();
    let mut invite = DirectInvite {
        version: INVITE_VERSION,
        peer_id,
        addresses,
        issued_at,
        expires_at,
        intent: INVITE_INTENT.to_string(),
        public_key: key.public().encode_protobuf(),
        signature: Vec::new(),
    };
    invite.signature = key.sign(&signing_bytes(&invite)).expect("sign");
    invite
}

#[test]
#[serial]
fn generate_and_verify_round_trip() {
    with_test_db(|| {
        let addr = "/ip4/203.0.113.9/tcp/4001".to_string();
        let summary = generate(&[addr.clone()], DEFAULT_VALIDITY_SECS).expect("generate");
        let verified = verify(&summary.invite).expect("verify");
        assert_eq!(verified.peer_id, local_peer().to_string());
        assert_eq!(verified.addresses.len(), 1);
        assert!(verified.addresses[0].ends_with(&format!("/p2p/{}", verified.peer_id)));
        assert!(summary.invite.contains(&verified.peer_id));
    });
}

#[test]
#[serial]
fn verify_rejects_tampered_address() {
    with_test_db(|| {
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{}", local_peer());
        let mut invite = signed_invite(vec![addr], 100, 200);
        invite.addresses[0] = format!("/ip4/203.0.113.10/tcp/4001/p2p/{}", local_peer());
        let err = verify_at(&serde_json::to_string(&invite).expect("json"), 150)
            .expect_err("tampered should fail");
        let msg = err.to_string();
        assert!(
            msg.contains("signature") || msg.contains("canonical"),
            "unexpected error: {msg}"
        );
    });
}

#[test]
#[serial]
fn verify_rejects_expired_invite() {
    with_test_db(|| {
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{}", local_peer());
        let invite = signed_invite(vec![addr], 100, 200);
        let err = verify_at(&serde_json::to_string(&invite).expect("json"), 201)
            .expect_err("expired should fail");
        assert!(err.to_string().contains("expired"), "{err}");
    });
}

#[test]
#[serial]
fn verify_rejects_not_yet_valid_invite() {
    with_test_db(|| {
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{}", local_peer());
        let invite = signed_invite(vec![addr], 100, 200);
        let err = verify_at(&serde_json::to_string(&invite).expect("json"), 99)
            .expect_err("future should fail");
        assert!(err.to_string().contains("not valid yet"), "{err}");
    });
}

#[test]
#[serial]
fn verify_rejects_wrong_peer_binding() {
    with_test_db(|| {
        let other = PeerId::from_public_key(&Keypair::generate_ed25519().public());
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{other}");
        let mut invite = signed_invite(vec![addr.clone()], 100, 200);
        // Keep signature over original peer_id but change addresses to other peer.
        invite.addresses = vec![addr];
        let err = verify_at(&serde_json::to_string(&invite).expect("json"), 150)
            .expect_err("binding mismatch should fail");
        let msg = err.to_string();
        assert!(
            msg.contains("binding") || msg.contains("signature") || msg.contains("canonical"),
            "unexpected error: {msg}"
        );
    });
}

#[test]
#[serial]
fn verify_rejects_blocked_peer() {
    with_test_db(|| {
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{}", local_peer());
        let invite = signed_invite(vec![addr], 100, 200);
        crate::blocklist::block_peer(&local_peer().to_string()).expect("block");
        // Blocked local peer path is unusual, but blocklist check is by invite peer.
        // Use a different peer: create invite signed by a fresh key.
        let foreign = Keypair::generate_ed25519();
        let foreign_peer = foreign.public().to_peer_id().to_string();
        let mut foreign_invite = DirectInvite {
            version: INVITE_VERSION,
            peer_id: foreign_peer.clone(),
            addresses: vec![format!("/ip4/203.0.113.9/tcp/4001/p2p/{foreign_peer}")],
            issued_at: 100,
            expires_at: 200,
            intent: INVITE_INTENT.to_string(),
            public_key: foreign.public().encode_protobuf(),
            signature: Vec::new(),
        };
        foreign_invite.signature = foreign.sign(&signing_bytes(&foreign_invite)).expect("sign");
        crate::blocklist::block_peer(&foreign_peer).expect("block foreign");
        let err = verify_at(&serde_json::to_string(&foreign_invite).expect("json"), 150)
            .expect_err("blocked should fail");
        assert!(err.to_string().contains("blocked"), "{err}");
        let _ = invite;
    });
}

#[test]
#[serial]
fn verify_rejects_own_invite() {
    with_test_db(|| {
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{}", local_peer());
        let invite = signed_invite(vec![addr], 100, 200);
        let err = verify_at(&serde_json::to_string(&invite).expect("json"), 150)
            .expect_err("self should fail");
        assert!(err.to_string().contains("own invite"), "{err}");
    });
}

#[test]
#[serial]
fn canonicalize_address_appends_peer_id() {
    with_test_db(|| {
        let peer = local_peer();
        let got = canonicalize_address(&peer, "/ip4/203.0.113.9/tcp/4001").expect("canonical");
        assert_eq!(got, format!("/ip4/203.0.113.9/tcp/4001/p2p/{peer}"));
    });
}

#[test]
#[serial]
fn canonicalize_address_rejects_other_peer() {
    with_test_db(|| {
        let peer = local_peer();
        let other = PeerId::from_public_key(&Keypair::generate_ed25519().public());
        let err = canonicalize_address(&peer, &format!("/ip4/203.0.113.9/tcp/4001/p2p/{other}"))
            .expect_err("mismatch");
        assert!(err.contains("different peer"), "{err}");
    });
}
