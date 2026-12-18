//! Integration coverage for shared emoji validation.

use p2p_app::reactions::validate_emoji;

#[test]
fn validate_emoji_rejects_empty_and_accepts_basic_emoji() {
    assert!(validate_emoji("👍").is_ok());
    assert!(validate_emoji("").is_err());
}
