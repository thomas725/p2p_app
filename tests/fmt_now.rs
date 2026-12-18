//! Integration coverage for timestamp formatting.

use p2p_app::fmt::{now_timestamp, parse_last_seen_ms};

#[test]
fn now_timestamp_is_parseable() {
    let ts = now_timestamp();
    assert!(parse_last_seen_ms(&ts) > 0);
}
