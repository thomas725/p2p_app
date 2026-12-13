use p2p_app::fmt::device_binding_received_notice;

#[test]
fn device_binding_received_notice_uses_user_suffix() {
    let notice = device_binding_received_notice("12D3KooWUserBoundToThisDevice");
    assert_eq!(notice, "This device was bound into user ice");
}

#[test]
fn device_binding_received_notice_handles_short_id() {
    let notice = device_binding_received_notice("ab");
    assert_eq!(notice, "This device was bound into user ab");
}

#[test]
fn device_binding_received_notice_handles_empty_id() {
    let notice = device_binding_received_notice("");
    assert_eq!(notice, "This device was bound into user ");
}
