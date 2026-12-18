//! Canonical user-facing strings for the FRB/web surface.
//!
//! Split out of [`super`]. Every function delegates to [`crate::fmt`] and is
//! re-exported through `crate::api` so FRB paths are unchanged.

mod message;
mod share;
mod ui;

pub use message::*;
pub use share::*;
pub use ui::*;

mod call;
mod friend;
mod group;
mod location;
mod network;
mod settings;

pub use call::*;
pub use friend::*;
pub use group::*;
pub use location::*;
pub use network::*;
pub use settings::*;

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

/// Placeholder shown when the node/service is not running.
#[must_use]
pub fn service_not_running_placeholder() -> String {
    crate::fmt::service_not_running_placeholder().to_owned()
}

/// Short status label shown when the service is offline.
#[must_use]
pub fn offline_label() -> String {
    crate::fmt::offline_label().to_owned()
}

/// Placeholder shown when no file shares exist.
#[must_use]
pub fn no_shares_yet_placeholder() -> String {
    crate::fmt::no_shares_yet_placeholder().to_owned()
}

/// Placeholder shown when a share has no manifest yet.
#[must_use]
pub fn no_share_manifest_placeholder() -> String {
    crate::fmt::no_share_manifest_placeholder().to_owned()
}

/// Placeholder shown when a private share has no explicit grants.
#[must_use]
pub fn no_share_grants_placeholder() -> String {
    crate::fmt::no_share_grants_placeholder().to_owned()
}

/// Neutral empty-shares hint for UIs without TUI keybindings.
#[must_use]
pub fn empty_shares_hint_neutral(has_discovered_offers: bool) -> String {
    crate::fmt::empty_shares_hint_neutral(has_discovered_offers).to_owned()
}

/// Placeholder shown when a DM conversation has no messages yet.
#[must_use]
pub fn no_dm_messages_placeholder() -> String {
    crate::fmt::no_dm_messages_placeholder().to_owned()
}

/// Placeholder shown when a group conversation has no messages yet.
#[must_use]
pub fn no_group_messages_placeholder() -> String {
    crate::fmt::no_group_messages_placeholder().to_owned()
}

/// Neutral unread-count label shared by frontends.
#[must_use]
pub fn unread_count_label(count: u32) -> Option<String> {
    crate::fmt::unread_count_label(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Canonical notice shown when messages were copied to the clipboard.
#[must_use]
pub fn messages_copied_notice(count: u32) -> String {
    crate::fmt::messages_copied_notice(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Canonical notice shown when logs were copied to the clipboard.
#[must_use]
pub fn logs_copied_notice() -> String {
    crate::fmt::logs_copied_notice().to_owned()
}

/// Canonical error text shown when copying logs fails.
#[must_use]
pub fn logs_copy_failed_notice() -> String {
    crate::fmt::logs_copy_failed_notice().to_owned()
}

/// Canonical error text shown when clearing logs fails.
#[must_use]
pub fn logs_clear_failed_notice() -> String {
    crate::fmt::logs_clear_failed_notice().to_owned()
}

/// Canonical error text shown when copying selected messages fails.
#[must_use]
pub fn messages_copy_failed_notice() -> String {
    crate::fmt::messages_copy_failed_notice().to_owned()
}
