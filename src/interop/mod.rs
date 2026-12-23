//! External-messenger interoperability adapters (optional).
//!
//! This module defines the transport-neutral boundary for bridging external
//! networks into `p2p_app`. External identities are namespaced and never mixed
//! with libp2p peer IDs. Concrete adapters are feature-gated (e.g. `tox`).

/// External network a bridged contact belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalTransport {
    /// Telegram Bot API (bot chats only; not a user-account bridge).
    TelegramBot,
    /// Signal linked-device bridge.
    SignalBridge,
    /// `WhatsApp` bridge (DMA/official or unofficial, depending on deployment).
    WhatsAppBridge,
    /// Tox network (Trifa/qTox/etc.; Zoxcore fork targeted for Trifa compat).
    Tox,
}

impl ExternalTransport {
    /// Stable namespace label used in persisted mappings and logs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TelegramBot => "telegram_bot",
            Self::SignalBridge => "signal_bridge",
            Self::WhatsAppBridge => "whatsapp_bridge",
            Self::Tox => "tox",
        }
    }

    /// Parse a stored namespace label.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "telegram_bot" => Some(Self::TelegramBot),
            "signal_bridge" => Some(Self::SignalBridge),
            "whatsapp_bridge" => Some(Self::WhatsAppBridge),
            "tox" => Some(Self::Tox),
            _ => None,
        }
    }
}

/// Namespaced identity on an external network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalIdentity {
    /// Which external network owns this identity.
    pub transport: ExternalTransport,
    /// Network-native identifier (e.g. Tox public key / Tox ID), namespaced by
    /// `transport`. Never a libp2p peer ID.
    pub external_id: String,
    /// Human-readable label shown in the UI.
    pub display: String,
}

/// Outbound bridged message (minimal first slice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundMessage {
    /// UTF-8 message body.
    pub body: String,
}

/// Inbound bridged message (minimal first slice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboundMessage {
    /// Sender identity on the external network.
    pub from: ExternalIdentity,
    /// UTF-8 message body.
    pub body: String,
}

/// Direction of a bridged message relative to this node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageDirection {
    /// Received from the external network.
    Inbound,
    /// Sent to the external network.
    Outbound,
}

impl MessageDirection {
    /// Stable DB/wire label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inbound => "in",
            Self::Outbound => "out",
        }
    }

    /// Parse a stored label.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "in" => Some(Self::Inbound),
            "out" => Some(Self::Outbound),
            _ => None,
        }
    }
}

/// Common adapter boundary. Concrete adapters are feature-gated.
pub trait InteropAdapter {
    /// Human-readable adapter/transport name.
    fn name(&self) -> &'static str;

    /// Send one outbound message.
    ///
    /// # Errors
    /// Returns an error when the external transport rejects or cannot deliver
    /// the message.
    fn send(&self, to: &ExternalIdentity, msg: OutboundMessage) -> Result<(), String>;
}

pub mod store;

#[cfg(feature = "tox")]
pub mod service;

#[cfg(feature = "tox")]
pub mod tox;
