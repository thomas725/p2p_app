//! Tox adapter (Zoxcore c-toxcore fork) — feature-gated.
//!
//! This hosts the in-process Tox integration targeting Trifa
//! compatibility. Current slice: link to toxcore, create/load a local
//! identity, bootstrap, add friends, and exchange 1:1 messages.

use super::{ExternalIdentity, ExternalTransport, InboundMessage, InteropAdapter, OutboundMessage};
use core::ffi::c_void;
use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};

#[path = "tox_sys.rs"]
pub mod tox_sys;

/// Tox message type for Zoxcore high-level ACK.
pub const TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK: i32 = tox_sys::TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK;
/// Tox hash length used by message v3 IDs.
pub const TOX_HASH_LENGTH: usize = tox_sys::TOX_HASH_LENGTH;

/// A message received from a Tox friend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedMessage {
    /// Friend number reported by toxcore.
    pub friend_number: u32,
    /// Tox message type (normal/action/high-level-ack).
    pub message_type: i32,
    /// Raw message bytes.
    pub body: Vec<u8>,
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
    message_type: tox_sys::Tox_Message_Type,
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
    inbox.push(ReceivedMessage {
        friend_number,
        message_type,
        body: bytes.to_vec(),
    });
}

unsafe extern "C" fn on_friend_request(
    tox: *mut tox_sys::Tox,
    public_key: *const u8,
    _message: *const u8,
    _length: usize,
    _user_data: *mut c_void,
) {
    if tox.is_null() || public_key.is_null() {
        return;
    }
    let mut err: tox_sys::Tox_Err_Friend_Add = 0;
    unsafe {
        let _ = tox_sys::tox_friend_add_norequest(tox, public_key, &raw mut err);
    }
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

/// Public DHT bootstrap node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapNode {
    /// Hostname or IP address.
    pub host: String,
    /// UDP port.
    pub port: u16,
    /// Node public key (32 bytes).
    pub public_key: [u8; 32],
}

impl ToxNode {
    /// Create a new local toxcore instance with default options.
    ///
    /// # Errors
    /// Returns an error when toxcore rejects creation.
    pub fn new() -> Result<Self, String> {
        Self::from_savedata_opt(None)
    }

    /// Load a toxcore instance from savedata bytes.
    ///
    /// # Errors
    /// Returns an error when toxcore rejects the savedata.
    pub fn from_savedata(savedata: &[u8]) -> Result<Self, String> {
        Self::from_savedata_opt(Some(savedata))
    }

    fn from_savedata_opt(savedata: Option<&[u8]>) -> Result<Self, String> {
        let mut err: tox_sys::Tox_Err_New = 0;
        let ptr = if let Some(bytes) = savedata {
            let mut opt_err: tox_sys::Tox_Err_Options_New = 0;
            // SAFETY: opt_err is a valid out pointer.
            let opts = unsafe { tox_sys::tox_options_new(&raw mut opt_err) };
            if opts.is_null() || opt_err != 0 {
                return Err(format!("tox_options_new failed (err={opt_err})"));
            }
            // SAFETY: opts is valid.
            unsafe {
                tox_sys::tox_options_default(opts);
                tox_sys::tox_options_set_savedata_type(opts, tox_sys::TOX_SAVEDATA_TYPE_TOX_SAVE);
                tox_sys::tox_options_set_savedata_data(opts, bytes.as_ptr(), bytes.len());
            }
            // SAFETY: opts is valid for tox_new.
            let ptr = unsafe { tox_sys::tox_new(opts, &raw mut err) };
            // SAFETY: opts was allocated by tox_options_new.
            unsafe { tox_sys::tox_options_free(opts) };
            ptr
        } else {
            // SAFETY: options may be null for defaults; err is a valid out pointer.
            unsafe { tox_sys::tox_new(std::ptr::null(), &raw mut err) }
        };
        if ptr.is_null() {
            return Err(format!("tox_new failed (err={err})"));
        }
        let inbox = Box::new(Inbox::new());
        // SAFETY: ptr is valid; callback lives as long as the node.
        unsafe {
            tox_sys::tox_callback_friend_message(ptr, on_friend_message);
        }
        Ok(Self { ptr, inbox })
    }

    /// Serialize current toxcore state for persistence.
    #[must_use]
    pub fn savedata(&self) -> Vec<u8> {
        // SAFETY: ptr is valid.
        let size = unsafe { tox_sys::tox_get_savedata_size(self.ptr) };
        let mut out = vec![0_u8; size];
        // SAFETY: out has `size` bytes.
        unsafe { tox_sys::tox_get_savedata(self.ptr, out.as_mut_ptr()) };
        out
    }

    /// Local Tox address as raw bytes.
    #[must_use]
    pub fn address(&self) -> [u8; tox_sys::TOX_ADDRESS_SIZE] {
        let mut buf = [0_u8; tox_sys::TOX_ADDRESS_SIZE];
        // SAFETY: ptr is valid and buf is TOX_ADDRESS_SIZE bytes.
        unsafe { tox_sys::tox_self_get_address(self.ptr, buf.as_mut_ptr()) };
        buf
    }

    /// Local Tox address as lowercase hex.
    #[must_use]
    pub fn address_hex(&self) -> String {
        hex_encode(&self.address())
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

    /// Own DHT connection status (`TOX_CONNECTION_NONE` means not connected).
    #[must_use]
    pub fn self_connection_status(&self) -> i32 {
        // SAFETY: ptr is valid.
        unsafe { tox_sys::tox_self_get_connection_status(self.ptr) }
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

    /// Bootstrap against the built-in public Tox DHT nodes.
    ///
    /// Returns the number of nodes that accepted the bootstrap request.
    pub fn bootstrap_public(&mut self) -> usize {
        let nodes = default_bootstrap_nodes();
        let mut ok_count = 0_usize;
        for node in nodes {
            if self
                .bootstrap(&node.host, node.port, &node.public_key)
                .is_ok()
            {
                ok_count = ok_count.saturating_add(1);
            }
        }
        ok_count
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

    /// Find friend number by public key.
    ///
    /// # Errors
    /// Returns an error when no friend exists for that key.
    pub fn friend_by_public_key(&self, public_key: &[u8; 32]) -> Result<u32, String> {
        let mut err: tox_sys::Tox_Err_Friend_By_Public_Key = 0;
        // SAFETY: ptr is valid and public_key points to 32 bytes.
        let friend = unsafe {
            tox_sys::tox_friend_by_public_key(self.ptr, public_key.as_ptr(), &raw mut err)
        };
        if err != 0 {
            return Err(format!("tox_friend_by_public_key failed (err={err})"));
        }
        Ok(friend)
    }

    /// Send a normal text message to a friend.
    ///
    /// # Errors
    /// Returns an error when toxcore rejects the send.
    pub fn send_message(&mut self, friend_number: u32, body: &str) -> Result<u32, String> {
        self.send_typed_message(
            friend_number,
            tox_sys::TOX_MESSAGE_TYPE_NORMAL,
            body.as_bytes(),
        )
    }

    /// Send a typed message to a friend (supports Trifa/Zoxcore ACK type).
    ///
    /// # Errors
    /// Returns an error when toxcore rejects the send.
    pub fn send_typed_message(
        &mut self,
        friend_number: u32,
        message_type: i32,
        body: &[u8],
    ) -> Result<u32, String> {
        let mut err: tox_sys::Tox_Err_Friend_Send_Message = 0;
        // SAFETY: ptr is valid; body bytes are passed with explicit length.
        let msg_id = unsafe {
            tox_sys::tox_friend_send_message(
                self.ptr,
                friend_number,
                message_type,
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

    /// Generate a new message v3 identifier (Zoxcore extension).
    ///
    /// # Errors
    /// Returns an error when toxcore cannot generate an id.
    pub fn messagev3_new_id() -> Result<[u8; tox_sys::TOX_HASH_LENGTH], String> {
        let mut out = [0_u8; tox_sys::TOX_HASH_LENGTH];
        // SAFETY: out is TOX_HASH_LENGTH bytes.
        let ok = unsafe { tox_sys::tox_messagev3_get_new_message_id(out.as_mut_ptr()) };
        if !ok {
            return Err("tox_messagev3_get_new_message_id failed".to_owned());
        }
        Ok(out)
    }

    /// Send a tracked msg v3 text message (`MSGV3:<id-hex>:<body>`).
    ///
    /// # Errors
    /// Returns an error when id generation or send fails.
    pub fn send_msgv3_tracked(
        &mut self,
        friend_number: u32,
        body: &str,
        tracker: &mut MsgV3AckTracker,
    ) -> Result<[u8; TOX_HASH_LENGTH], String> {
        let msg_id = Self::messagev3_new_id()?;
        let payload = format!("MSGV3:{}:{body}", hex_encode(&msg_id));
        self.send_message(friend_number, &payload)?;
        tracker.record_sent(friend_number, body.to_owned(), msg_id);
        Ok(msg_id)
    }

    /// Send a high-level ACK carrying a msg v3 id.
    ///
    /// # Errors
    /// Returns an error when send fails.
    pub fn send_high_level_ack(
        &mut self,
        friend_number: u32,
        msg_id: &[u8; TOX_HASH_LENGTH],
    ) -> Result<u32, String> {
        self.send_typed_message(
            friend_number,
            tox_sys::TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK,
            msg_id,
        )
    }

    /// Parse a tracked msg v3 payload (`MSGV3:<id-hex>:<body>`).
    #[must_use]
    pub fn parse_msgv3_payload(payload: &str) -> Option<([u8; TOX_HASH_LENGTH], String)> {
        let rest = payload.strip_prefix("MSGV3:")?;
        let (id_hex, body) = rest.split_once(':')?;
        let bytes = hex_decode(id_hex).ok()?;
        let id: [u8; TOX_HASH_LENGTH] = bytes.try_into().ok()?;
        Some((id, body.to_owned()))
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

    /// Get a friend's public key as hex.
    ///
    /// # Errors
    /// Returns an error when the friend number is invalid.
    pub fn friend_public_key_hex(&self, friend_number: u32) -> Result<String, String> {
        let mut buf = [0_u8; tox_sys::TOX_PUBLIC_KEY_SIZE];
        let mut err: tox_sys::Tox_Err_Friend_Get_Public_Key = 0;
        // SAFETY: ptr is valid and buf is TOX_PUBLIC_KEY_SIZE bytes.
        let ok = unsafe {
            tox_sys::tox_friend_get_public_key(
                self.ptr,
                friend_number,
                buf.as_mut_ptr(),
                &raw mut err,
            )
        };
        if !ok || err != 0 {
            return Err(format!(
                "tox_friend_get_public_key failed (ok={ok}, err={err})"
            ));
        }
        Ok(hex_encode(&buf))
    }

    /// Run one tox iterate tick and deliver callbacks.
    pub fn iterate(&mut self) {
        let inbox_ptr = (&raw const *self.inbox).cast_mut().cast::<c_void>();
        // SAFETY: inbox_ptr points to the inbox owned by this node.
        unsafe { self.iterate_with(inbox_ptr) };
    }

    /// Run one tox iterate tick with explicit callback user data.
    ///
    /// # Safety
    /// `user_data` must be valid for any callbacks invoked during this iteration.
    pub unsafe fn iterate_with(&mut self, user_data: *mut core::ffi::c_void) {
        // SAFETY: ptr is valid; caller controls user_data lifetime.
        unsafe { tox_sys::tox_iterate(self.ptr, user_data) };
    }

    /// Raw tox pointer for low-level integration/tests.
    #[must_use]
    pub const fn as_raw(&self) -> *mut tox_sys::Tox {
        self.ptr
    }

    /// Auto-accept incoming friend requests (adds norequest).
    pub fn enable_auto_accept_friend_requests(&mut self) {
        // SAFETY: ptr is valid.
        unsafe { tox_sys::tox_callback_friend_request(self.ptr, on_friend_request) };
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

/// Encode bytes as lowercase hex.
#[must_use]
pub fn hex_encode(bytes: &[u8]) -> String {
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

/// Default public Tox DHT bootstrap nodes (small built-in subset).
#[must_use]
pub fn default_bootstrap_nodes() -> Vec<BootstrapNode> {
    [
        (
            "tox1.mf-net.eu",
            33445_u16,
            "B3E5FA80DC8EBD1149AD2AB35ED8B85BD546DEDE261CA593234C619249419506",
        ),
        (
            "tox2.mf-net.eu",
            33445_u16,
            "70EA214FDE161E7432530605213F18F7427DC773E276B3E317A07531F548545F",
        ),
        (
            "tox3.mf-net.eu",
            33445_u16,
            "F4FC9398B7167668ED2BCF85634E04D4CDCDD2F95DA5F305BD234888B6E6A771",
        ),
        (
            "tox.initramfs.io",
            33445_u16,
            "3F0A45A268367C1BEA652F258C85F4A66DA76BCAA667A49E770BCC4917AB6A25",
        ),
    ]
    .into_iter()
    .filter_map(|(host, port, key_hex)| {
        let bytes = hex_decode(key_hex).ok()?;
        let key: [u8; 32] = bytes.try_into().ok()?;
        Some(BootstrapNode {
            host: host.to_owned(),
            port,
            public_key: key,
        })
    })
    .collect()
}

/// Map a tox friend public key + received message into `p2p_app` interop records.
#[must_use]
pub fn map_incoming_friend_message(friend_public_key_hex: &str, body: &str) -> InboundMessage {
    let short = friend_public_key_hex
        .get(..12)
        .unwrap_or(friend_public_key_hex);
    let from = ExternalIdentity {
        transport: ExternalTransport::Tox,
        external_id: friend_public_key_hex.to_owned(),
        display: format!("tox:{short}"),
    };
    InboundMessage {
        from,
        body: body.to_owned(),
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

/// Minimal msg v3 ACK tracking state.
#[derive(Debug, Default)]
pub struct MsgV3AckTracker {
    pending: std::collections::HashMap<String, PendingMsgV3>,
    acked: std::collections::HashSet<String>,
}

/// A sent msg v3 message awaiting high-level ACK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMsgV3 {
    /// Friend number.
    pub friend_number: u32,
    /// Message body.
    pub body: String,
    /// Hex msg v3 id.
    pub msg_id_hex: String,
}

impl MsgV3AckTracker {
    /// Create an empty tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a pending sent message.
    pub fn record_sent(&mut self, friend_number: u32, body: String, msg_id: [u8; TOX_HASH_LENGTH]) {
        let msg_id_hex = hex_encode(&msg_id);
        self.pending.insert(
            msg_id_hex.clone(),
            PendingMsgV3 {
                friend_number,
                body,
                msg_id_hex,
            },
        );
    }

    /// Mark a msg v3 id as acked. Returns true if it was pending.
    pub fn mark_acked(&mut self, msg_id: &[u8]) -> bool {
        let msg_id_hex = hex_encode(msg_id);
        let was_pending = self.pending.remove(&msg_id_hex).is_some();
        if was_pending || !msg_id_hex.is_empty() {
            self.acked.insert(msg_id_hex);
        }
        was_pending
    }

    /// Whether a msg v3 id is acked.
    #[must_use]
    pub fn is_acked(&self, msg_id: &[u8]) -> bool {
        self.acked.contains(&hex_encode(msg_id))
    }

    /// Pending message count.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
}
