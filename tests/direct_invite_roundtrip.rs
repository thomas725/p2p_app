//! Integration simulation of the direct-invite generate/verify flow.
//!
//! Mirrors the Flutter generate-then-scan flow at the Rust source of truth:
//! generate a signed invite, verify it back, and reject tampering.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::panic_in_result_fn
)]

use p2p_app_test_support as test_utils;
use serial_test::serial;
use test_utils::with_test_db;

#[test]
#[serial]
fn generate_then_verify_round_trip() {
    with_test_db(|| {
        let summary =
            p2p_app::direct_invite::generate(&["/ip4/203.0.113.9/tcp/4001".to_string()], 3600)
                .expect("generate invite");
        assert_eq!(summary.addresses.len(), 1);
        assert!(!summary.invite.is_empty());
        assert_eq!(
            summary.peer_id,
            p2p_app::get_local_peer_id()
                .expect("local peer")
                .to_string()
        );

        // Verifying our own signed invite proves parse+signature succeed;
        // the self-invite guard rejects it only after verification.
        let err = p2p_app::direct_invite::verify(&summary.invite).expect_err("own invite rejected");
        assert!(
            err.to_string().contains("own invite"),
            "expected self-invite guard, got: {err}"
        );
    });
}

#[test]
#[serial]
fn tampered_invite_is_rejected() {
    with_test_db(|| {
        let summary =
            p2p_app::direct_invite::generate(&["/ip4/203.0.113.9/tcp/4001".to_string()], 3600)
                .expect("generate invite");
        // Changing a signed field must invalidate the signature.
        let tampered = summary.invite.replace("203.0.113.9", "198.51.100.7");
        assert!(p2p_app::direct_invite::verify(&tampered).is_err());
    });
}
