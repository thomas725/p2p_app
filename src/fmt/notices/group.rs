/// Error shown when creating or joining a group fails.
#[must_use]
pub fn group_create_failed_notice(err: &str) -> String {
    format!("Could not create/join group: {err}")
}

/// Confirmation shown after a group invite is accepted locally.
#[must_use]
pub fn group_joined_notice(display_name: &str) -> String {
    format!("Joined group: {display_name}")
}

/// Error shown when a group invite cannot be accepted.
#[must_use]
pub fn group_invite_failed_notice(err: &str) -> String {
    format!("Failed to accept group invite: {err}")
}

/// Confirmation shown after leaving a group locally.
#[must_use]
pub fn group_left_notice(display_name: &str) -> String {
    format!("Left group \"{display_name}\".")
}

/// Error shown when leaving a group fails.
#[must_use]
pub fn group_leave_failed_notice(err: &str) -> String {
    format!("Failed to leave group: {err}")
}

/// Title for the local group-leave confirmation dialog.
#[must_use]
pub fn group_leave_confirm_title(display_name: &str) -> String {
    format!("Leave group \"{display_name}\"?")
}

/// Body for the local group-leave confirmation dialog.
#[must_use]
pub const fn group_leave_confirm_body() -> &'static str {
    "This deletes the group and its history from this device. Other members keep their copy."
}

/// Confirm button label for the local group-leave dialog.
#[must_use]
pub const fn group_leave_confirm_button() -> &'static str {
    "Leave"
}

/// Menu label for leaving a group.
#[must_use]
pub const fn group_leave_menu_label() -> &'static str {
    "Leave group…"
}

/// Validation notice when a message body is empty.
#[must_use]
pub const fn message_body_empty_notice() -> &'static str {
    "Message body cannot be empty"
}

/// Error shown when sending a group message fails.
#[must_use]
pub fn group_send_failed_notice(err: &str) -> String {
    format!("Failed to send group message: {err}")
}

/// Error shown when sending a group attachment fails.
#[must_use]
pub fn group_attachment_send_failed_notice(err: &str) -> String {
    format!("Failed to send group attachment: {err}")
}
