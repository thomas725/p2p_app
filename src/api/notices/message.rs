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
pub const fn delete_message_confirm_body() -> &'static str {
    crate::fmt::delete_message_confirm_body()
}

/// Confirm button label for the local message-delete dialog.
#[must_use]
pub const fn delete_message_confirm_button() -> &'static str {
    crate::fmt::delete_message_confirm_button()
}

/// Placeholder shown when no groups exist.
#[must_use]
pub const fn empty_group_list_placeholder() -> &'static str {
    crate::fmt::empty_group_list_placeholder()
}

/// Placeholder shown when no contacts exist.
#[must_use]
pub const fn no_contacts_yet_placeholder() -> &'static str {
    crate::fmt::no_contacts_yet_placeholder()
}

/// Placeholder shown when a contact search has no matches.
#[must_use]
pub const fn no_contacts_match_placeholder() -> &'static str {
    crate::fmt::no_contacts_match_placeholder()
}
