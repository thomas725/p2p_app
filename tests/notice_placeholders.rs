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
