use p2p_app::fmt;

#[test]
fn delete_confirm_title_is_count_aware() {
    assert_eq!(fmt::delete_message_confirm_title(1), "Delete message?");
    assert_eq!(fmt::delete_message_confirm_title(2), "Delete 2 messages?");
    assert_eq!(fmt::delete_message_confirm_button(), "Delete");
    assert_eq!(fmt::delete_message_cancel_button(), "Cancel");
    assert_eq!(
        fmt::delete_message_confirm_body(),
        "This hides the message only on this device. Other people keep their copies; no retraction is sent."
    );
}

#[test]
fn empty_state_placeholders_are_stable() {
    assert_eq!(
        fmt::empty_group_list_placeholder(),
        "No groups yet. Create or join one!"
    );
    assert_eq!(fmt::no_contacts_yet_placeholder(), "No contacts yet.");
    assert_eq!(fmt::no_contacts_match_placeholder(), "No contacts match.");
}

#[test]
fn contacts_section_labels_are_stable() {
    assert_eq!(fmt::friend_requests_section_label(2), "Friend requests (2)");
    assert_eq!(fmt::friends_section_label(3), "Friends (3)");
    assert_eq!(
        fmt::discovered_peers_section_label(1),
        "Discovered peers (1)"
    );
    assert_eq!(fmt::no_friends_yet_placeholder(), "No friends yet.");
    assert_eq!(
        fmt::no_pending_friend_requests_placeholder(),
        "No pending friend requests."
    );
    assert_eq!(
        fmt::no_discovered_peers_placeholder(),
        "No discovered peers."
    );
    assert_eq!(fmt::contacts_empty_placeholder(false), "No contacts yet.");
    assert_eq!(fmt::contacts_empty_placeholder(true), "No contacts match.");
    assert_eq!(
        p2p_app::api::contacts_empty_placeholder(false),
        "No contacts yet."
    );
    assert_eq!(
        p2p_app::api::contacts_empty_placeholder(true),
        "No contacts match."
    );
}

#[test]
fn share_delete_confirm_strings_are_stable() {
    assert_eq!(
        fmt::share_delete_confirm_title("Docs"),
        "Delete share \"Docs\"?"
    );
    assert_eq!(
        fmt::share_delete_confirm_body(),
        "This removes the share, its entries and grants from this device. Files in the bound folder and stored blobs are kept; peers that already accepted the share keep their copy."
    );
}

#[test]
fn share_delete_notices_are_stable() {
    assert_eq!(
        p2p_app::api::share_delete_failed_notice("boom"),
        "Could not delete share: boom"
    );
    assert_eq!(
        p2p_app::api::share_deleted_notice("Docs"),
        "Share deleted: Docs"
    );
}

#[test]
fn group_leave_confirm_strings_are_stable() {
    assert_eq!(
        p2p_app::fmt::group_leave_confirm_title("Team"),
        "Leave group \"Team\"?"
    );
    assert_eq!(
        p2p_app::fmt::group_leave_confirm_body(),
        "This deletes the group and its history from this device. Other members keep their copy."
    );
    assert_eq!(
        p2p_app::api::group_leave_confirm_title("Team"),
        "Leave group \"Team\"?"
    );
    assert_eq!(
        p2p_app::api::group_leave_confirm_body(),
        "This deletes the group and its history from this device. Other members keep their copy."
    );
    assert_eq!(p2p_app::fmt::group_leave_menu_label(), "Leave group…");
    assert_eq!(p2p_app::api::group_leave_menu_label(), "Leave group…");
}

#[test]
fn share_create_notices_are_stable() {
    assert_eq!(
        p2p_app::api::share_create_failed_notice("boom"),
        "Could not create share: boom"
    );
    assert_eq!(
        p2p_app::api::share_created_notice("Docs"),
        "Share created: Docs"
    );
}

#[test]
fn share_snapshot_notices_are_stable() {
    assert_eq!(
        p2p_app::api::share_snapshot_failed_notice("boom"),
        "Could not snapshot share folder: boom"
    );
}

#[test]
fn share_bind_folder_notices_are_stable() {
    assert_eq!(
        p2p_app::api::share_bind_folder_failed_notice("boom"),
        "Could not bind share folder: boom"
    );
    assert_eq!(
        p2p_app::api::share_clear_folder_failed_notice("boom"),
        "Could not clear share folder: boom"
    );
}

#[test]
fn share_upload_no_bytes_notice_is_stable() {
    assert_eq!(
        p2p_app::api::share_upload_no_bytes_notice(),
        "No bytes to upload."
    );
}

#[test]
fn direct_invite_notices_are_stable() {
    assert_eq!(
        p2p_app::api::direct_invite_not_accepted_notice("bad sig"),
        "Invite not accepted: bad sig"
    );
}

#[test]
fn share_picker_notices_are_stable() {
    assert_eq!(
        p2p_app::api::share_pick_folder_failed_notice("boom"),
        "Failed to pick folder: boom"
    );
    assert_eq!(
        p2p_app::api::share_pick_files_failed_notice("boom"),
        "Failed to pick files: boom"
    );
}

#[test]
fn share_bind_folder_required_notice_is_stable() {
    assert_eq!(
        p2p_app::api::share_bind_folder_required_notice(),
        "Bind a local folder before taking a snapshot."
    );
}

#[test]
fn share_grant_failure_notices_are_stable() {
    assert_eq!(
        p2p_app::api::share_grant_set_failed_notice("boom"),
        "Could not set grant: boom"
    );
    assert_eq!(
        p2p_app::api::share_grant_revoke_failed_notice("u1", "boom"),
        "Could not revoke u1: boom"
    );
}

#[test]
fn share_revision_submitted_notice_is_stable() {
    assert_eq!(
        p2p_app::api::share_revision_submitted_notice(3),
        "Submitted revision 3; the owner may still reject it."
    );
}

#[test]
fn device_intro_notice_is_stable() {
    assert_eq!(
        p2p_app::api::device_intro_sent_notice("Alice"),
        "Device intro sent to Alice"
    );
}

#[test]
fn share_visibility_notice_is_stable() {
    assert_eq!(
        p2p_app::api::share_visibility_notice("public", false),
        "Share is public (public write: no)"
    );
    assert_eq!(
        p2p_app::api::share_visibility_notice("public", true),
        "Share is public (public write: yes)"
    );
}

#[test]
fn unread_count_label_is_stable() {
    assert_eq!(p2p_app::api::unread_count_label(0), None);
    assert_eq!(
        p2p_app::api::unread_count_label(1),
        Some("1 new message".to_string())
    );
    assert_eq!(
        p2p_app::api::unread_count_label(2),
        Some("2 new messages".to_string())
    );
}

#[test]
fn copy_notice_wrappers_are_stable() {
    assert_eq!(p2p_app::api::messages_copied_notice(1), "1 message copied");
    assert_eq!(p2p_app::api::messages_copied_notice(2), "2 messages copied");
    assert_eq!(
        p2p_app::api::logs_copied_notice(),
        "Logs copied to clipboard"
    );
    assert_eq!(
        p2p_app::api::logs_copy_failed_notice(),
        "Failed to copy logs"
    );
    assert_eq!(
        p2p_app::api::logs_clear_failed_notice(),
        "Failed to clear logs"
    );
}

#[test]
fn chat_empty_placeholders_are_stable() {
    assert_eq!(
        fmt::no_dm_messages_placeholder(),
        "No messages with this peer."
    );
    assert_eq!(
        fmt::no_group_messages_placeholder(),
        "No messages in this group yet."
    );
    assert_eq!(
        fmt::no_dm_broadcast_messages_placeholder(),
        "No broadcast messages"
    );
    assert_eq!(
        p2p_app::api::no_dm_messages_placeholder(),
        "No messages with this peer."
    );
    assert_eq!(
        p2p_app::api::no_group_messages_placeholder(),
        "No messages in this group yet."
    );
}
