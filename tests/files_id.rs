//! Integration coverage for file-id validation/hash helpers.

use p2p_app::files::{hash_bytes, is_valid_file_id};

#[test]
fn hash_bytes_and_valid_file_id_match() {
    let id = hash_bytes(b"hello");
    assert!(is_valid_file_id(&id));
    assert_eq!(id.len(), 64);
    assert!(!is_valid_file_id("not-a-hash"));
}
