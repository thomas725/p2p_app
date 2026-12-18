//! Integration coverage for pure settings parsing/labels.

use p2p_app::settings::DhtMode;

#[test]
fn dht_mode_parse_and_label_round_trip() {
    assert_eq!(DhtMode::parse("off"), Some(DhtMode::Off));
    assert_eq!(DhtMode::parse(" public "), Some(DhtMode::Public));
    assert_eq!(DhtMode::parse("PRIVATE"), Some(DhtMode::Private));
    assert_eq!(DhtMode::parse("unknown"), None);
    assert_eq!(DhtMode::Off.as_str(), "off");
    assert_eq!(DhtMode::Public.as_str(), "public");
    assert_eq!(DhtMode::Private.as_str(), "private");
}
