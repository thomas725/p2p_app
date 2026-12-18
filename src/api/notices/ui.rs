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
