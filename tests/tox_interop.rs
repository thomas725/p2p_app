#![cfg(feature = "tox")]

#[test]
fn zoxcore_tox_instance_reports_local_address() {
    let node = p2p_app::interop::tox::ToxNode::new().expect("tox_new");
    let addr = node.address_hex();
    assert_eq!(addr.len(), 76); // 38 bytes * 2
    assert!(addr.chars().all(|c| c.is_ascii_hexdigit()));
}
