//! Integration coverage for shared attachment chip formatting.

use p2p_app::files::{MessageAttachment, file_chip};

#[test]
fn file_chip_matches_shared_format() {
    let attachment = MessageAttachment {
        file_id: "abc".to_string(),
        name: "photo.png".to_string(),
        size: 2048,
        mime: Some("image/png".to_string()),
    };
    assert_eq!(file_chip(&attachment), "[file] photo.png (2 KiB)");
}
