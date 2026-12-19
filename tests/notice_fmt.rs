use p2p_app::fmt::{
    broadcast_attachment_send_failed_notice, broadcast_send_failed_notice,
    call_start_failed_notice, device_binding_received_notice, device_intro_send_failed_notice,
    device_intro_sent_notice, direct_invite_copied_notice, direct_invite_generate_failed_notice,
    direct_invite_not_accepted_notice, dm_attachment_send_failed_notice, dm_send_failed_notice,
    group_attachment_send_failed_notice, group_create_failed_notice, group_send_failed_notice,
    logs_clear_failed_notice, logs_copied_notice, logs_copy_failed_notice,
    message_body_empty_notice, message_delete_summary_notice, message_edit_failed_notice,
    messages_copy_failed_notice, share_add_files_failed_notice, share_bind_folder_failed_notice,
    share_clear_folder_failed_notice, share_grant_revoke_failed_notice,
    share_grant_set_failed_notice, share_publish_failed_notice, share_snapshot_failed_notice,
    share_visibility_change_failed_notice,
};

#[test]
fn share_folder_failure_notices_distinguish_bind_and_clear() {
    assert_eq!(
        share_bind_folder_failed_notice("bad path"),
        "Could not bind share folder: bad path"
    );
    assert_eq!(
        share_clear_folder_failed_notice("db locked"),
        "Could not clear share folder: db locked"
    );
}

#[test]
fn share_publish_failed_notice_is_canonical() {
    assert_eq!(share_publish_failed_notice("boom"), "Publish failed: boom");
}

#[test]
fn share_snapshot_and_add_files_failure_notices_are_canonical() {
    assert_eq!(
        share_snapshot_failed_notice("io"),
        "Could not snapshot share folder: io"
    );
    assert_eq!(
        share_add_files_failed_notice("missing"),
        "Could not add share file: missing"
    );
}

#[test]
fn group_create_failed_notice_is_canonical() {
    assert_eq!(
        group_create_failed_notice("db locked"),
        "Could not create/join group: db locked"
    );
}

#[test]
fn share_grant_and_visibility_failure_notices_are_canonical() {
    assert_eq!(
        share_visibility_change_failed_notice("denied"),
        "Could not change share visibility: denied"
    );
    assert_eq!(
        share_grant_set_failed_notice("unknown user"),
        "Could not set grant: unknown user"
    );
    assert_eq!(
        share_grant_revoke_failed_notice("user-2", "nope"),
        "Could not revoke user-2: nope"
    );
}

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

#[test]
fn message_action_notices_are_canonical() {
    assert_eq!(
        dm_send_failed_notice("offline"),
        "Failed to send DM: offline"
    );
    assert_eq!(
        group_send_failed_notice("offline"),
        "Failed to send group message: offline"
    );
    assert_eq!(
        group_attachment_send_failed_notice("offline"),
        "Failed to send group attachment: offline"
    );
    assert_eq!(
        dm_attachment_send_failed_notice("offline"),
        "Failed to send DM attachment: offline"
    );
    assert_eq!(
        broadcast_send_failed_notice("offline"),
        "Failed to send broadcast: offline"
    );
    assert_eq!(
        broadcast_attachment_send_failed_notice("offline"),
        "Failed to send broadcast attachment: offline"
    );
    assert_eq!(
        call_start_failed_notice("busy"),
        "Failed to start call: busy"
    );
    assert_eq!(
        device_intro_send_failed_notice("no route"),
        "Failed to send device intro: no route"
    );
    assert_eq!(
        device_intro_sent_notice("Alice"),
        "Device intro sent to Alice"
    );
    assert_eq!(message_body_empty_notice(), "Message body cannot be empty");
    assert_eq!(
        message_edit_failed_notice("db locked"),
        "Could not edit message: db locked"
    );
    assert_eq!(
        message_delete_summary_notice(1, 0),
        "Deleted 1 sent message on this device"
    );
    assert_eq!(
        message_delete_summary_notice(2, 1),
        "Deleted 2 sent messages on this device; 1 failed"
    );
}

#[test]
fn log_and_copy_action_notices_are_canonical() {
    assert_eq!(logs_copied_notice(), "Logs copied to clipboard");
    assert_eq!(logs_copy_failed_notice(), "Failed to copy logs");
    assert_eq!(logs_clear_failed_notice(), "Failed to clear logs");
    assert_eq!(messages_copy_failed_notice(), "Failed to copy messages");
}

#[test]
fn direct_invite_notices_are_stable() {
    assert_eq!(
        direct_invite_copied_notice(),
        "Direct invite copied to clipboard"
    );
    assert_eq!(
        direct_invite_generate_failed_notice("boom"),
        "Could not generate invite: boom"
    );
    assert_eq!(
        direct_invite_not_accepted_notice("bad"),
        "Invite not accepted: bad"
    );
}

#[test]
fn friend_request_result_notice_reflects_acceptance() {
    assert!(p2p_app::friend_request::result_notice("peer-1", true).contains("accepted"));
    assert!(p2p_app::friend_request::result_notice("peer-1", false).contains("declined"));
}
