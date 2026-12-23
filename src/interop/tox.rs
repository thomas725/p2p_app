//! Tox adapter (Zoxcore c-toxcore fork) — feature-gated scaffold.
//!
//! This will host the in-process Tox integration targeting Trifa
//! compatibility. No toxcore linkage yet; this establishes the module
//! boundary behind `feature = "tox"`.

use super::{ExternalIdentity, ExternalTransport, InteropAdapter, OutboundMessage};

/// Placeholder Tox adapter until the Zoxcore toxcore binding is wired.
#[derive(Debug, Default)]
pub struct ToxAdapter;

impl ToxAdapter {
    /// Create a new placeholder adapter.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl InteropAdapter for ToxAdapter {
    fn name(&self) -> &'static str {
        "tox"
    }

    fn send(&self, to: &ExternalIdentity, _msg: OutboundMessage) -> Result<(), String> {
        if to.transport != ExternalTransport::Tox {
            return Err("tox adapter requires a tox external identity".to_owned());
        }
        Err("tox adapter not wired yet".to_owned())
    }
}
