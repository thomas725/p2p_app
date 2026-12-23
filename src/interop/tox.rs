//! Tox adapter (Zoxcore c-toxcore fork) — feature-gated.
//!
//! This hosts the in-process Tox integration targeting Trifa
//! compatibility. Current slice: link to toxcore and create a local
//! identity/address (no bootstrap, no messaging yet).

use super::{ExternalIdentity, ExternalTransport, InteropAdapter, OutboundMessage};
use core::ffi::c_void;
use std::fmt::Write as _;

#[path = "tox_sys.rs"]
mod tox_sys;

/// Owns a live toxcore instance.
pub struct ToxNode {
    ptr: *mut tox_sys::Tox,
}

// toxcore instance pointers are used from a single owner thread in this
// slice; the raw pointer is not shared implicitly.
unsafe impl Send for ToxNode {}

impl Drop for ToxNode {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: ptr came from tox_new and is owned by this node.
            unsafe { tox_sys::tox_kill(self.ptr) };
            self.ptr = std::ptr::null_mut();
        }
    }
}

impl ToxNode {
    /// Create a new local toxcore instance with default options.
    ///
    /// # Errors
    /// Returns an error when toxcore rejects creation.
    pub fn new() -> Result<Self, String> {
        let mut err: tox_sys::Tox_Err_New = 0;
        // SAFETY: options may be null for defaults; err is a valid out pointer.
        let ptr = unsafe { tox_sys::tox_new(std::ptr::null(), &raw mut err) };
        if ptr.is_null() {
            return Err(format!("tox_new failed (err={err})"));
        }
        Ok(Self { ptr })
    }

    /// Local Tox address as lowercase hex.
    #[must_use]
    pub fn address_hex(&self) -> String {
        let mut buf = [0_u8; tox_sys::TOX_ADDRESS_SIZE];
        // SAFETY: ptr is valid and buf is TOX_ADDRESS_SIZE bytes.
        unsafe { tox_sys::tox_self_get_address(self.ptr, buf.as_mut_ptr()) };
        let mut out = String::with_capacity(buf.len() * 2);
        for b in buf {
            let _ = write!(out, "{b:02x}");
        }
        out
    }

    /// Run one tox iterate tick.
    pub fn iterate(&mut self) {
        // SAFETY: ptr is valid; no callback user data in this slice.
        unsafe { tox_sys::tox_iterate(self.ptr, std::ptr::null_mut::<c_void>()) };
    }

    /// Suggested next iterate delay in milliseconds.
    #[must_use]
    pub fn iteration_interval_ms(&self) -> u32 {
        // SAFETY: ptr is valid.
        unsafe { tox_sys::tox_iteration_interval(self.ptr) }
    }
}

/// Placeholder Tox adapter until messaging is wired.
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
