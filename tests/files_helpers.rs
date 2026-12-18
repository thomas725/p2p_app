//! Integration coverage for pure file helper functions.

use p2p_app::files::{format_file_size, total_chunks};

#[test]
fn total_chunks_rounds_up() {
    assert_eq!(total_chunks(0), 0);
    assert_eq!(total_chunks(1), 1);
    assert_eq!(total_chunks(1024 * 1024), 1);
    assert_eq!(total_chunks(1024 * 1024 + 1), 2);
}

#[test]
fn format_file_size_uses_binary_units() {
    assert_eq!(format_file_size(512), "512 B");
    assert_eq!(format_file_size(1024), "1 KiB");
}
