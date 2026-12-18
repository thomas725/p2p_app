//! Integration coverage for shared hex formatting.

use p2p_app::fmt::to_lower_hex;

#[test]
fn to_lower_hex_formats_bytes() {
    assert_eq!(to_lower_hex(&[0x0a, 0xff, 0x00]), "0aff00");
}
