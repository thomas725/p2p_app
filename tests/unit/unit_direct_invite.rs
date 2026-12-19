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

fn foreign_key() -> Keypair {
    Keypair::generate_ed25519()
}

fn signed_invite_from(
    key: &Keypair,
    addresses: Vec<String>,
    issued_at: u64,
    expires_at: u64,
) -> DirectInvite {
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

fn signed_foreign_invite(addresses: Vec<String>, issued_at: u64, expires_at: u64) -> DirectInvite {
    let key = foreign_key();
    signed_invite_from(&key, addresses, issued_at, expires_at)
}

#[test]
#[serial]
fn generate_produces_signed_canonical_invite() {
    with_test_db(|| {
        let addr = "/ip4/203.0.113.9/tcp/4001".to_string();
        let summary =
            generate(std::slice::from_ref(&addr), DEFAULT_VALIDITY_SECS).expect("generate");
        assert_eq!(summary.peer_id, local_peer().to_string());
        assert_eq!(summary.addresses.len(), 1);
        assert!(summary.addresses[0].ends_with(&format!("/p2p/{}", summary.peer_id)));
        let invite: DirectInvite = serde_json::from_str(&summary.invite).expect("json");
        assert_eq!(invite.version, INVITE_VERSION);
        assert_eq!(invite.intent, INVITE_INTENT);
        assert!(!invite.signature.is_empty(), "signature should be present");
    });
}

#[test]
#[serial]
fn verify_accepts_foreign_signed_invite() {
    with_test_db(|| {
        let key = foreign_key();
        let peer = key.public().to_peer_id().to_string();
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{peer}");
        let invite = signed_invite_from(&key, vec![addr.clone()], 100, 200);
        let verified =
            verify_at(&serde_json::to_string(&invite).expect("json"), 150).expect("verify");
        assert_eq!(verified.peer_id, peer);
        assert_eq!(verified.addresses, vec![addr]);
    });
}

#[test]
#[serial]
fn verify_rejects_tampered_address() {
    with_test_db(|| {
        let key = foreign_key();
        let peer = key.public().to_peer_id().to_string();
        let addr = format!("/ip4/203.0.113.9/tcp/4001/p2p/{peer}");
        let mut invite = signed_invite_from(&key, vec![addr], 100, 200);
        invite.addresses[0] = format!("/ip4/203.0.113.10/tcp/4001/p2p/{peer}");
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
        let key = foreign_key();
        let peer = key.public().to_peer_id().to_string();
        let invite = signed_invite_from(
            &key,
            vec![format!("/ip4/203.0.113.9/tcp/4001/p2p/{peer}")],
            100,
            200,
        );
        let err = verify_at(&serde_json::to_string(&invite).expect("json"), 201)
            .expect_err("expired should fail");
        assert!(err.to_string().contains("expired"), "{err}");
    });
}

#[test]
#[serial]
fn verify_rejects_not_yet_valid_invite() {
    with_test_db(|| {
        let key = foreign_key();
        let peer = key.public().to_peer_id().to_string();
        let invite = signed_invite_from(
            &key,
            vec![format!("/ip4/203.0.113.9/tcp/4001/p2p/{peer}")],
            100,
            200,
        );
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
        let mut invite = signed_foreign_invite(vec![addr.clone()], 100, 200);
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
        let foreign = Keypair::generate_ed25519();
        let foreign_peer = foreign.public().to_peer_id().to_string();
        let invite = signed_invite_from(
            &foreign,
            vec![format!("/ip4/203.0.113.9/tcp/4001/p2p/{foreign_peer}")],
            100,
            200,
        );
        crate::blocklist::block_peer(&foreign_peer).expect("block foreign");
        let err = verify_at(&serde_json::to_string(&invite).expect("json"), 150)
            .expect_err("blocked should fail");
        assert!(err.to_string().contains("blocked"), "{err}");
    });
}

#[test]
#[serial]
fn verify_rejects_own_invite() {
    with_test_db(|| {
        let key = crate::get_libp2p_identity().expect("identity");
        let peer = local_peer().to_string();
        let invite = signed_invite_from(
            &key,
            vec![format!("/ip4/203.0.113.9/tcp/4001/p2p/{peer}")],
            100,
            200,
        );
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

#[test]
fn generated_notice_mentions_copy_and_invite() {
    let summary = DirectInviteSummary {
        invite: "SIGNED-INVITE".to_string(),
        peer_id: "12D3KooW".to_string(),
        addresses: vec!["/ip4/1.2.3.4/tcp/1".to_string()],
        issued_at: 10,
        expires_at: 20,
    };
    let notice = generated_notice(&summary);
    assert!(notice.contains("copied to clipboard"));
    assert!(notice.contains("valid until 20 unix seconds"));
    assert!(notice.contains("1 address(es)"));
    assert!(notice.contains("SIGNED-INVITE"));
}
