/// Canonical error text shown when creating a group fails.
#[must_use]
pub fn group_create_failed_notice(err: &str) -> String {
    crate::fmt::group_create_failed_notice(err)
}

/// Canonical confirmation text shown after a group invite is accepted.
#[must_use]
pub fn group_joined_notice(display_name: &str) -> String {
    crate::fmt::group_joined_notice(display_name)
}

/// Canonical error text shown when a group invite cannot be accepted.
#[must_use]
pub fn group_invite_failed_notice(err: &str) -> String {
    crate::fmt::group_invite_failed_notice(err)
}

/// Canonical confirmation text shown after leaving a group locally.
#[must_use]
pub fn group_left_notice(display_name: &str) -> String {
    crate::fmt::group_left_notice(display_name)
}

/// Canonical error text shown when leaving a group fails.
#[must_use]
pub fn group_leave_failed_notice(err: &str) -> String {
    crate::fmt::group_leave_failed_notice(err)
}

/// Title for the local group-leave confirmation dialog.
#[must_use]
pub fn group_leave_confirm_title(display_name: &str) -> String {
    crate::fmt::group_leave_confirm_title(display_name)
}

/// Body for the local group-leave confirmation dialog.
#[must_use]
pub const fn group_leave_confirm_body() -> &'static str {
    crate::fmt::group_leave_confirm_body()
}

/// Confirm button label for the local group-leave dialog.
#[must_use]
pub const fn group_leave_confirm_button() -> &'static str {
    crate::fmt::group_leave_confirm_button()
}

/// Menu label for leaving a group.
#[must_use]
pub const fn group_leave_menu_label() -> &'static str {
    crate::fmt::group_leave_menu_label()
}

/// Canonical error text shown when sending a group message fails.
#[must_use]
pub fn group_send_failed_notice(err: &str) -> String {
    crate::fmt::group_send_failed_notice(err)
}

/// Canonical error text shown when sending a group attachment fails.
#[must_use]
pub fn group_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::group_attachment_send_failed_notice(err)
}
