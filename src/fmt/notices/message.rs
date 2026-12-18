/// Error shown when editing a message fails.
#[must_use]
pub fn message_edit_failed_notice(err: &str) -> String {
    format!("Could not edit message: {err}")
}

/// Error shown when deleting a message fails.
#[must_use]
pub fn message_delete_failed_notice(err: &str) -> String {
    format!("Could not delete message: {err}")
}

/// Notice shown when an edited message is no longer loaded in memory.
#[must_use]
pub const fn message_edit_stale_notice() -> &'static str {
    "Message edited, but its line is no longer loaded"
}

/// Notice shown when a deleted message is no longer loaded in memory.
#[must_use]
pub const fn message_delete_stale_notice() -> &'static str {
    "Message deleted, but its line is no longer loaded"
}

/// Notice shown when there is no sent message to delete in the conversation.
#[must_use]
pub const fn no_sent_message_to_delete_notice() -> &'static str {
    "No sent message to delete in this conversation"
}

/// Notice shown when there is no sent message to edit in the conversation.
#[must_use]
pub const fn no_sent_message_to_edit_notice() -> &'static str {
    "No sent message to edit in this conversation"
}

/// Notice shown when messages were copied to the clipboard.
#[must_use]
pub fn messages_copied_notice(count: usize) -> String {
    if count == 1 {
        "1 message copied".to_string()
    } else {
        format!("{count} messages copied")
    }
}

/// Notice shown when there is no message to copy.
#[must_use]
pub const fn no_message_to_copy_notice() -> &'static str {
    "No message to copy"
}

/// Placeholder shown when a chat has no messages yet.
#[must_use]
pub const fn no_messages_yet_placeholder() -> &'static str {
    "No messages yet. Send one!"
}

/// Placeholder shown when the node/service is not running.
#[must_use]
pub const fn service_not_running_placeholder() -> &'static str {
    "Start the service to chat."
}

/// Short status label shown when the service is offline.
#[must_use]
pub const fn offline_label() -> &'static str {
    "Offline"
}

/// Placeholder shown when no file shares exist.
#[must_use]
pub const fn no_shares_yet_placeholder() -> &'static str {
    "No shares yet."
}

/// Summary shown after deleting selected sent messages locally.
#[must_use]
pub fn message_delete_summary_notice(deleted: u32, failed: u32) -> String {
    let noun = if deleted == 1 { "message" } else { "messages" };
    let summary = format!("Deleted {deleted} sent {noun} on this device");
    if failed == 0 {
        summary
    } else {
        format!("{summary}; {failed} failed")
    }
}

/// Title for the local message-delete confirmation dialog.
#[must_use]
pub fn delete_message_confirm_title(count: u32) -> String {
    if count == 1 {
        "Delete message?".to_string()
    } else {
        format!("Delete {count} messages?")
    }
}

/// Body for the local message-delete confirmation dialog.
#[must_use]
pub const fn delete_message_confirm_body() -> &'static str {
    "This hides the message only on this device. Other people keep their copies; no retraction is sent."
}

/// Confirm button label for the local message-delete dialog.
#[must_use]
pub const fn delete_message_confirm_button() -> &'static str {
    "Delete"
}

/// Cancel button label for the local message-delete dialog.
#[must_use]
pub const fn delete_message_cancel_button() -> &'static str {
    "Cancel"
}

/// Placeholder shown when no groups exist.
#[must_use]
pub const fn empty_group_list_placeholder() -> &'static str {
    "No groups yet. Create or join one!"
}

/// Placeholder shown when no contacts exist.
#[must_use]
pub const fn no_contacts_yet_placeholder() -> &'static str {
    "No contacts yet."
}

/// Placeholder shown when a contact search has no matches.
#[must_use]
pub const fn no_contacts_match_placeholder() -> &'static str {
    "No contacts match."
}

/// Placeholder for the contacts list: no-match when searching, else no-contacts-yet.
#[must_use]
pub const fn contacts_empty_placeholder(search_active: bool) -> &'static str {
    if search_active {
        no_contacts_match_placeholder()
    } else {
        no_contacts_yet_placeholder()
    }
}
