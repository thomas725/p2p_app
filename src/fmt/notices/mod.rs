//! User-facing notice strings, grouped by domain.

mod group;
mod location;
mod message;
mod peer;
mod settings;
mod share;

pub use group::*;
pub use location::*;
pub use message::*;
pub use peer::*;
pub use settings::*;
pub use share::*;

/// Error shown when a direct invite cannot be generated.
#[must_use]
pub fn direct_invite_generate_failed_notice(error: &str) -> String {
    format!("Could not generate invite: {error}")
}

/// Notice shown after a direct invite is copied to the clipboard.
#[must_use]
pub fn direct_invite_copied_notice() -> String {
    "Direct invite copied to clipboard".to_string()
}

/// Error shown when a pasted direct invite is rejected.
#[must_use]
pub fn direct_invite_not_accepted_notice(error: &str) -> String {
    format!("Invite not accepted: {error}")
}
