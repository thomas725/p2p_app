/// Canonical validation notice shown when a message body is empty.
#[must_use]
pub fn message_body_empty_notice() -> String {
    crate::fmt::message_body_empty_notice().to_owned()
}

/// Canonical error text shown when editing a message fails.
#[must_use]
pub fn message_edit_failed_notice(err: &str) -> String {
    crate::fmt::message_edit_failed_notice(err)
}

/// Canonical error text shown when deleting a message fails.
#[must_use]
pub fn message_delete_failed_notice(err: &str) -> String {
    crate::fmt::message_delete_failed_notice(err)
}

/// Placeholder shown when a chat has no messages yet.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_messages_yet_placeholder() -> String {
    crate::fmt::no_messages_yet_placeholder().to_owned()
}

/// Canonical summary shown after deleting selected sent messages locally.
#[must_use]
pub fn message_delete_summary_notice(deleted: u32, failed: u32) -> String {
    crate::fmt::message_delete_summary_notice(deleted, failed)
}

/// Title for the local message-delete confirmation dialog.
#[must_use]
pub fn delete_message_confirm_title(count: u32) -> String {
    crate::fmt::delete_message_confirm_title(count)
}

/// Body for the local message-delete confirmation dialog.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn delete_message_confirm_body() -> String {
    crate::fmt::delete_message_confirm_body().to_owned()
}

/// Confirm button label for the local message-delete dialog.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn delete_message_confirm_button() -> String {
    crate::fmt::delete_message_confirm_button().to_owned()
}

/// Cancel button label for the local message-delete dialog.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn delete_message_cancel_button() -> String {
    crate::fmt::delete_message_cancel_button().to_owned()
}

/// Canonical error text shown when sending a direct message fails.
#[must_use]
pub fn dm_send_failed_notice(err: &str) -> String {
    crate::fmt::dm_send_failed_notice(err)
}

/// Canonical error text shown when sending a direct-message attachment fails.
#[must_use]
pub fn dm_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::dm_attachment_send_failed_notice(err)
}

/// Canonical error text shown when sending a broadcast fails.
#[must_use]
pub fn broadcast_send_failed_notice(err: &str) -> String {
    crate::fmt::broadcast_send_failed_notice(err)
}

/// Canonical error text shown when sending a broadcast attachment fails.
#[must_use]
pub fn broadcast_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::broadcast_attachment_send_failed_notice(err)
}
