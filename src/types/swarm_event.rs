//! Swarm-to-frontend events (`types::SwarmEvent`).

use super::{GroupMessageEvent, MessageEvent};
use libp2p::Multiaddr;

/// High-level application events from the swarm
#[derive(Debug, Clone)]
pub enum SwarmEvent {
    /// Broadcast message received from peer
    BroadcastMessage(MessageEvent),
    /// Direct message received from peer
    DirectMessage(MessageEvent),
    /// Group message received from a peer
    GroupMessage(GroupMessageEvent),
    /// Invitation to join a private group the local peer does not yet belong to
    GroupInvite {
        /// The group we are being invited to
        group_id: String,
        /// Peer ID of the peer extending the invitation
        inviter_peer: String,
    },
    /// Receipt confirmation received from a peer (for either broadcast or direct messages).
    Receipt {
        /// Peer ID of the sender who acknowledged the message
        peer_id: String,
        /// Message ID this receipt is acknowledging
        ack_for: String,
        /// Receipt kind: 0 = broadcast delivery ack, 1 = DM delivery ack,
        /// 2 = read receipt ("seen", opt-in). Consumers persist and render by
        /// this kind instead of re-deriving it from the DB.
        kind: i32,
        /// Timestamp (seconds since epoch) when the peer received the message
        received_at: Option<f64>,
    },
    /// Transient DM typing state from a peer (US-009). Frontends apply their
    /// own short TTL; nothing is persisted.
    Typing {
        /// Peer ID of the person typing (or who just stopped).
        peer_id: String,
        /// Whether the peer is currently composing a DM.
        is_typing: bool,
    },
    /// A reaction was added to or removed from a message (US-008). Frontends
    /// fetch the fresh aggregated chips via `get_reactions(msg_id)`; carrying
    /// only the id keeps the event small and avoids duplicating the summary
    /// shape in the flattened Dart event envelope.
    Reaction {
        /// Stable wire id of the message that changed.
        msg_id: String,
    },
    /// Peer connected to the network
    PeerConnected(String),
    /// Peer disconnected from the network, with the Rust clock at close time
    PeerDisconnected {
        /// Peer whose connection ended
        peer_id: String,
        /// Epoch seconds when the connection closed
        at: f64,
    },
    /// Local address established for listening
    ListenAddrEstablished(String),
    /// An externally observed address (from `AutoNAT`/identify) — means we may be
    /// reachable from the public internet.
    ExternalAddressAdded(String),
    /// NAT reachability status change (from `AutoNAT`).
    #[cfg(feature = "nat")]
    NatStatusChanged(String),
    /// A hole-punch attempt (`DCUtR`) finished.
    #[cfg(feature = "nat")]
    HolePunchResult {
        /// Peer the hole-punch was attempted with
        peer_id: String,
        /// Whether a direct connection was established
        success: bool,
    },
    /// Peer discovered (via mDNS, or confirmed as a p2p-chat peer via Identify)
    PeerDiscovered {
        /// Discovered peer's ID
        peer_id: String,
        /// Addresses at which the peer can be reached
        addresses: Vec<Multiaddr>,
    },
    /// Peer expired via mDNS
    PeerExpired {
        /// Expired peer's ID
        peer_id: String,
    },
    /// A peer advertised its device (and optionally its account) via the
    /// device-binding protocol (identity lane §11). Surfaced so the operator
    /// can decide whether to mint a signed claim for that device.
    DeviceBindingIntro {
        /// Peer ID of the advertising device
        peer_id: String,
        /// Pubkey (protobuf) of the advertising device's install keypair
        device_pubkey: Vec<u8>,
    },
    /// A signed device-binding claim for **our** device was accepted by the
    /// account holder (identity lane §11): our install's peer ID is now bound
    /// into that user's device-set.
    DeviceBindingReceived {
        /// The account our device was just bound into
        user_id: String,
    },
    /// An incoming call invite (calls lane). The `call_id` is minted by the
    /// caller and must be echoed back in the accept/reject/end signals.
    CallInvite {
        /// End-to-end session id minted by the caller
        call_id: String,
        /// Peer ID of the caller
        peer_id: String,
    },
    /// Our outgoing invite was accepted: the call is live from our side.
    CallAccepted {
        /// Session id echoed back by the callee
        call_id: String,
        /// Peer ID of the callee
        peer_id: String,
    },
    /// Our outgoing invite was declined.
    CallRejected {
        /// Session id echoed back by the callee
        call_id: String,
        /// Peer ID of the callee
        peer_id: String,
    },
    /// A call was torn down (either side sent "end"). Both sides transition
    /// their session to `Ended`.
    CallEnded {
        /// Session id of the ended call
        call_id: String,
        /// Peer ID the call was with
        peer_id: String,
    },
    /// Decoded PCM from a peer's voice frame, ready for the audio adapter.
    CallMediaFrame {
        /// Session this audio belongs to.
        call_id: String,
        /// Peer whose microphone produced it.
        peer_id: String,
        /// 16 kHz mono PCM samples (i16).
        pcm: Vec<i16>,
    },
    /// An inbound attachment finished downloading (files lane §12). The message
    /// it rode on was already delivered; this fires when the bytes are stored
    /// and verifiable, so frontends can refresh their chip status/open affordance.
    FileReceived {
        /// Peer the file was pulled from
        peer_id: String,
        /// Content address (SHA-256 hex) of the stored file
        file_id: String,
        /// Original filename
        name: String,
        /// Absolute path of the stored blob
        path: String,
    },
    /// A peer advertised a share (share lane). Frontends materialise it with
    /// the canonical `shares::accept_offer` API before requesting a manifest.
    ShareOffered {
        /// Peer that sent the offer
        peer_id: String,
        /// Advertised share
        offer: crate::shares::ShareOffer,
    },
    /// A share manifest was received, all its blobs arrived, and it was applied
    /// to the bound local folder (share lane).
    ShareUpdated {
        /// Peer that served the manifest/blobs
        peer_id: String,
        /// Share that changed
        share_id: String,
        /// Revision now installed locally
        revision: u64,
        /// Files written by the apply
        written: usize,
        /// Files removed by the apply
        removed: usize,
    },
    /// A submitted snapshot was rejected (share lane). Usually a stale revision
    /// — the writer should refresh and retry.
    ShareRejected {
        /// Peer that rejected the submission (the share owner)
        peer_id: String,
        /// Share whose submission failed
        share_id: String,
        /// Human-readable reason from the owner
        reason: String,
    },
    /// Result of an opt-in public-DHT lookup by `PeerId`. Ephemeral: no contact
    /// is persisted and no friend request is sent from this event.
    PeerLookupResult {
        /// The peer the user asked to find.
        peer_id: String,
        /// Canonical dial candidates, first one already dialed.
        addresses: Vec<String>,
        /// Human-readable failure, if the lookup did not yield a usable address.
        error: Option<String>,
    },
    /// A signed friend invite arrived. No contact is persisted until the local
    /// user explicitly accepts it (public-DHT discovery, phase 3).
    FriendRequestIncoming {
        /// Inviter-minted id echoed by the later decision.
        request_id: String,
        /// Install peer id of the inviter (signature verified in Rust).
        peer_id: String,
        /// Inviter's signed display label.
        display_label: Option<String>,
        /// Account hint; the notice marks it verified only when a signed proof checks out.
        user_id: Option<String>,
        /// Rust-rendered prompt notice, shown verbatim by frontends.
        notice: String,
    },
    /// The remote answered our signed friend invite. Contact persistence
    /// already happened in Rust on an accept; this is the UI notification.
    FriendRequestResolved {
        /// Request id this decision answers.
        request_id: String,
        /// Install peer id of the responder.
        peer_id: String,
        /// Responder's signed display label.
        display_label: Option<String>,
        /// Whether the request was accepted.
        accepted: bool,
        /// Rust-rendered result notice, shown verbatim by frontends.
        notice: String,
    },
}

impl SwarmEvent {
    /// True for a broadcast, DM or group event that is a nickname-only name
    /// update (see [`is_nickname_only`]). Such events must never become chat
    /// rows on any frontend.
    #[must_use]
    pub fn is_nickname_only(&self) -> bool {
        match self {
            Self::BroadcastMessage(m) | Self::DirectMessage(m) => m.is_nickname_only(),
            Self::GroupMessage(m) => m.is_nickname_only(),
            _ => false,
        }
    }
}
