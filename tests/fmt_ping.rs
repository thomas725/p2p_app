//! Integration coverage for shared ping formatting helpers.

use p2p_app::fmt::{format_ping_loss, format_rtt};

#[test]
fn ping_formatters_match_shared_rules() {
    assert_eq!(format_rtt(None), "n/a");
    assert_eq!(format_ping_loss(0, 0), "n/a");
    assert_eq!(format_ping_loss(1, 4), "25% (1/4)");
}
