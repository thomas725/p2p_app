//! Integration coverage for shared nickname validation.

use p2p_app::nickname::validate_nickname;

#[test]
fn validate_nickname_rejects_blank_and_accepts_normal_name() {
    assert!(!validate_nickname("   "));
    assert!(validate_nickname("Alice"));
}
