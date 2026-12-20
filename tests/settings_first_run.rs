//! Integration coverage for first-run setup detection.

use p2p_app::settings::{
    PublicDhtChoice, first_run_setup_needed, public_dht_choice, set_public_dht_enabled,
};
use p2p_app_test_support as test_utils;
use test_utils::with_test_db;

#[test]
fn first_run_setup_needed_when_unset_then_false_after_choice() {
    with_test_db(|| {
        assert_eq!(public_dht_choice(), PublicDhtChoice::Unset);
        assert!(first_run_setup_needed());

        set_public_dht_enabled(false).expect("set choice");
        assert!(!first_run_setup_needed());

        set_public_dht_enabled(true).expect("set choice");
        assert!(!first_run_setup_needed());
    });
}
