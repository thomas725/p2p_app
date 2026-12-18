//! Integration coverage for shared id-shortening helpers.

use p2p_app::fmt::{peer_id_suffix, short_id_tail, short_peer_id};

#[test]
fn id_shortening_uses_tail_rules() {
    assert_eq!(short_peer_id("0123456789abcdef"), "89abcdef");
    assert_eq!(peer_id_suffix("0123456789abcdef"), "def");
    assert_eq!(short_id_tail("abcdef", 3), "def");
    assert_eq!(short_id_tail("ab", 3), "ab");
}
