#[test]
fn device_binding_received_notice_uses_user_suffix() {
    let notice = p2p_app::fmt::device_binding_received_notice("12D3KooWUserBoundToThisDevice");
    assert_eq!(notice, "This device was bound into user ice");
}
