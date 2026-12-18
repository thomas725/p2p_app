//! Integration coverage for share offer materialisation.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use p2p_app::shares::{ShareKind, ShareOffer};
use p2p_app_test_support as test_utils;

#[test]
fn accept_offer_materialises_unverified_stub_and_round_trips() {
    test_utils::with_test_db(|| {
        let offer = ShareOffer {
            share_id: "share-offer-1".to_string(),
            name: "Docs".to_string(),
            kind: ShareKind::Private,
            revision: 3,
            public_write: false,
            owner_user_id: Some("claimed-owner".to_string()),
        };
        let share = p2p_app::shares::accept_offer(&offer, None).expect("accept offer");
        assert_eq!(share.share_id, "share-offer-1");
        assert_eq!(share.name, "Docs");
        // A claimed owner is recorded unverified, never trusted as verified.
        assert!(
            share
                .owner_user_id
                .starts_with("unknown:claim:claimed-owner")
        );

        // Idempotent: accepting again returns the same local row.
        let again = p2p_app::shares::accept_offer(&offer, None).expect("accept again");
        assert_eq!(again.share_id, share.share_id);

        // Re-advertising reports no verified owner for the stub.
        let advertised = p2p_app::shares::offer_for_share("share-offer-1")
            .expect("offer lookup")
            .expect("offer present");
        assert_eq!(advertised.name, "Docs");
        assert_eq!(advertised.owner_user_id, None);
    });
}
