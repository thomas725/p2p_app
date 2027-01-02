//! Call session model (calls lane).
//!
//! The wire protocol ([`CallSignal`]/[`crate::behavior::CallSignalAck`], plus the
//! transport lane) lives in [`crate::behavior`]; this module holds the canonical
//! per-session state machine both frontends evolve. Signals only *carry* the
//! wire intent — a local session is updated here when a matching signal lands
//! (an inbound request, or the peer's answer to one of our own signals).
//!
//! The media transport itself is un-gated and lives in [`crate::call_media`];
//! [`CallSignal::descriptor`] remains the reserved seam for an offer/answer
//! payload if one is ever needed.

use crate::behavior::{CallSignal, CallSignalKind};

/// The stage a call session is in, as seen by the local side.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CallState {
    /// We sent an invite and are waiting for the callee to answer.
    Calling,
    /// The other side invited us; we have not answered yet.
    Ringing,
    /// Both sides agreed; the call is live (media transport lands later).
    InCall,
    /// Nothing live: the call ended or was declined, or it never started.
    #[default]
    Ended,
}

/// A single call session between this install and one device.
///
/// One session at a time (mirrors the single-slot device-binding prompt). A
/// default value is `Ended` with empty ids — the "no active call" sentinel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallSession {
    /// End-to-end session id (minted by the caller; echoed by every signal).
    pub call_id: String,
    /// The device (libp2p peer) this call is (or was) with.
    pub device_id: String,
    /// The local side's view of the session.
    pub state: CallState,
}

impl CallSession {
    /// Start an outgoing call to `device_id`, minting a fresh session id.
    #[must_use]
    pub fn outgoing(device_id: &str) -> Self {
        Self {
            call_id: crate::gen_msg_id(),
            device_id: device_id.to_string(),
            state: CallState::Calling,
        }
    }

    /// Adopt an incoming invite from `device_id` into a ringing session.
    #[must_use]
    pub fn incoming(call_id: &str, device_id: &str) -> Self {
        Self {
            call_id: call_id.to_string(),
            device_id: device_id.to_string(),
            state: CallState::Ringing,
        }
    }

    /// Whether this session is live (ringing or talking).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        !matches!(self.state, CallState::Ended)
    }

    /// Apply an inbound signal to this session.
    ///
    /// Only a signal addressed to *this* session's `call_id` mutates state; a
    /// stale or foreign `call_id` returns `false` and leaves state untouched.
    /// Incoming invites are adopted via [`Self::incoming`], never here.
    pub fn on_signal(&mut self, signal: &CallSignal) -> bool {
        if signal.call_id != self.call_id {
            return false;
        }
        match signal.kind {
            CallSignalKind::Accept => self.state = CallState::InCall,
            CallSignalKind::Reject | CallSignalKind::End => self.state = CallState::Ended,
            CallSignalKind::Invite => return false,
        }
        true
    }
}

#[cfg(test)]
#[path = "../tests/unit/unit_calls.rs"]
mod tests;
