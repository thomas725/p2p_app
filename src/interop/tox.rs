//! Tox adapter (Zoxcore c-toxcore fork) — feature-gated.
//!
//! This hosts the in-process Tox integration targeting Trifa
//! compatibility. Current slice: link to toxcore, create a local
//! identity/address, add friends, and exchange 1:1 messages.

use super::{ExternalIdentity, ExternalTransport, InteropAdapter, OutboundMessage};
use core::ffi::c_void;
use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};

#[path = "tox_sys.rs"]
mod tox_sys;

/// A message received from a Tox friend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedMessage {
    /// Friend number reported by toxcore.
    pub friend_number: u32,
    /// UTF-8 message body.
    pub body: String,
}

struct Inbox {
    messages: Mutex<Vec<ReceivedMessage>>,
}

impl Inbox {
    const fn new() -> Self {
        Self {
            messages: Mutex::new(Vec::new()),
        }
    }

    fn push(&self, msg: ReceivedMessage) {
        self.messages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(msg);
    }

    fn drain(&self) -> Vec<ReceivedMessage> {
        std::mem::take(&mut *self.messages.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

unsafe extern "C" fn on_friend_message(
    _tox: *mut tox_sys::Tox,
    friend_number: u32,
    _type: tox_sys::Tox_Message_Type,
    message: *const u8,
    length: usize,
    user_data: *mut c_void,
) {
    if user_data.is_null() || message.is_null() {
        return;
    }
    // SAFETY: user_data is a pointer to the Inbox owned by ToxNode.
    let inbox = unsafe { &*user_data.cast::<Inbox>() };
    // SAFETY: message points to `length` bytes provided by toxcore for this callback.
    let bytes = unsafe { std::slice::from_raw_parts(message, length) };
    let body = String::from_utf8_lossy(bytes).into_owned();
    inbox.push(ReceivedMessage {
        friend_number,
        body,
    });
}

/// Owns a live toxcore instance.
pub struct ToxNode {
    ptr: *mut tox_sys::Tox,
    inbox: Box<Inbox>,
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
        let inbox = Box::new(Inbox::new());
        let inbox_ptr = (&raw const *inbox).cast_mut().cast::<c_void>();
        // SAFETY: ptr is valid; callback and user_data live as long as the node.
        unsafe {
            tox_sys::tox_callback_friend_message(ptr, on_friend_message);
        }
        let node = Self { ptr, inbox };
        // Store inbox pointer in a side channel by passing it to iterate calls;
        // toxcore callbacks receive the user_data passed to tox_iterate.
        let _ = inbox_ptr;
        Ok(node)
    }

    /// Local Tox address as lowercase hex.
    #[must_use]
    pub fn address_hex(&self) -> String {
        let mut buf = [0_u8; tox_sys::TOX_ADDRESS_SIZE];
        // SAFETY: ptr is valid and buf is TOX_ADDRESS_SIZE bytes.
        unsafe { tox_sys::tox_self_get_address(self.ptr, buf.as_mut_ptr()) };
        hex_encode(&buf)
    }

    /// Local Tox public key as raw bytes.
    #[must_use]
    pub fn public_key(&self) -> [u8; tox_sys::TOX_PUBLIC_KEY_SIZE] {
        let mut buf = [0_u8; tox_sys::TOX_PUBLIC_KEY_SIZE];
        // SAFETY: ptr is valid and buf is TOX_PUBLIC_KEY_SIZE bytes.
        unsafe { tox_sys::tox_self_get_public_key(self.ptr, buf.as_mut_ptr()) };
        buf
    }

    /// Local Tox public key as lowercase hex.
    #[must_use]
    pub fn public_key_hex(&self) -> String {
        hex_encode(&self.public_key())
    }

    /// UDP port this instance is bound to.
    ///
    /// # Errors
    /// Returns an error when toxcore cannot report the port.
    pub fn udp_port(&self) -> Result<u16, String> {
        let mut err: tox_sys::Tox_Err_Get_Port = 0;
        // SAFETY: ptr is valid.
        let port = unsafe { tox_sys::tox_self_get_udp_port(self.ptr, &raw mut err) };
        if err != 0 {
            return Err(format!("tox_self_get_udp_port failed (err={err})"));
        }
        Ok(port)
    }

    /// Bootstrap against a DHT node (used for local test peering too).
    ///
    /// # Errors
    /// Returns an error when the bootstrap request is rejected.
    pub fn bootstrap(
        &mut self,
        host: &str,
        port: u16,
        public_key: &[u8; 32],
    ) -> Result<(), String> {
        let host_c =
            std::ffi::CString::new(host).map_err(|_| "bootstrap host contains NUL".to_owned())?;
        let mut err: tox_sys::Tox_Err_Bootstrap = 0;
        // SAFETY: ptr is valid; host_c is NUL-terminated; public_key is 32 bytes.
        let ok = unsafe {
            tox_sys::tox_bootstrap(
                self.ptr,
                host_c.as_ptr(),
                port,
                public_key.as_ptr(),
                &raw mut err,
            )
        };
        if !ok || err != 0 {
            return Err(format!("tox_bootstrap failed (ok={ok}, err={err})"));
        }
        Ok(())
    }

    /// Add a friend by public key without a friend request.
    ///
    /// # Errors
    /// Returns an error when toxcore rejects the key or friend add.
    pub fn add_friend_norequest(&mut self, public_key: &[u8; 32]) -> Result<u32, String> {
        let mut err: tox_sys::Tox_Err_Friend_Add = 0;
        // SAFETY: ptr is valid and public_key points to 32 bytes.
        let friend = unsafe {
            tox_sys::tox_friend_add_norequest(self.ptr, public_key.as_ptr(), &raw mut err)
        };
        if err != 0 {
            return Err(format!("tox_friend_add_norequest failed (err={err})"));
        }
        Ok(friend)
    }

    /// Send a normal text message to a friend.
    ///
    /// # Errors
    /// Returns an error when toxcore rejects the send.
    pub fn send_message(&mut self, friend_number: u32, body: &str) -> Result<u32, String> {
        let mut err: tox_sys::Tox_Err_Friend_Send_Message = 0;
        // SAFETY: ptr is valid; body bytes are passed with explicit length.
        let msg_id = unsafe {
            tox_sys::tox_friend_send_message(
                self.ptr,
                friend_number,
                tox_sys::TOX_MESSAGE_TYPE_NORMAL,
                body.as_ptr(),
                body.len(),
                &raw mut err,
            )
        };
        if err != 0 {
            return Err(format!("tox_friend_send_message failed (err={err})"));
        }
        Ok(msg_id)
    }

    /// Query friend connection status (`TOX_CONNECTION_NONE` means offline).
    ///
    /// # Errors
    /// Returns an error when the friend number is invalid.
    pub fn friend_connection_status(&self, friend_number: u32) -> Result<i32, String> {
        let mut err: tox_sys::Tox_Err_Friend_Query = 0;
        // SAFETY: ptr is valid.
        let status = unsafe {
            tox_sys::tox_friend_get_connection_status(self.ptr, friend_number, &raw mut err)
        };
        if err != 0 {
            return Err(format!(
                "tox_friend_get_connection_status failed (err={err})"
            ));
        }
        Ok(status)
    }

    /// Run one tox iterate tick and deliver callbacks.
    pub fn iterate(&mut self) {
        let inbox_ptr = (&raw const *self.inbox).cast_mut().cast::<c_void>();
        // SAFETY: ptr is valid; inbox_ptr points to an inbox owned by this node.
        unsafe { tox_sys::tox_iterate(self.ptr, inbox_ptr) };
    }

    /// Drain received messages captured since the last drain.
    #[must_use]
    pub fn drain_messages(&self) -> Vec<ReceivedMessage> {
        self.inbox.drain()
    }

    /// Suggested next iterate delay in milliseconds.
    #[must_use]
    pub fn iteration_interval_ms(&self) -> u32 {
        // SAFETY: ptr is valid.
        unsafe { tox_sys::tox_iteration_interval(self.ptr) }
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Decode lowercase/uppercase hex into bytes.
///
/// # Errors
/// Returns an error for odd length or invalid hex digits.
pub fn hex_decode(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err("hex string has odd length".to_owned());
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let mut iter = hex.as_bytes().iter().copied();
    while let (Some(hi), Some(lo)) = (iter.next(), iter.next()) {
        let hi = hex_value(hi)?;
        let lo = hex_value(lo)?;
        out.push(hi.saturating_mul(16).saturating_add(lo));
    }
    Ok(out)
}

fn hex_value(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b.saturating_sub(b'0')),
        b'a'..=b'f' => Ok(b.saturating_sub(b'a').saturating_add(10)),
        b'A'..=b'F' => Ok(b.saturating_sub(b'A').saturating_add(10)),
        _ => Err(format!("invalid hex byte: {b}")),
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
