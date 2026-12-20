//! P2P network behavior and protocol definitions

// Stable clippy flags an `unreachable call` inside the NetworkBehaviour derive
// expansion; it is macro-generated, not a hand-written unreachable branch.
#![allow(unreachable_code)]

use crate::network::NetworkSize;
use crate::p2plog_debug;
use libp2p::gossipsub;
use libp2p::ping;
use libp2p::request_response;
use libp2p::swarm::NetworkBehaviour;

mod wire;

pub use wire::*;

/// Chat protocol name for direct messages
pub const DM_PROTOCOL_NAME: &str = "/p2p-chat/dm/1.0.0";

/// Device-binding protocol name (identity lane §11).
///
/// One-shot signed claims that bind a device (install keypair) into a remote
/// account's device-set. `intro` requests advertise a device+account; `claim`
/// requests carry the account-key-signed claim that the receiver verifies
/// before binding.
pub const DEVICE_BINDING_PROTOCOL_NAME: &str = "/p2p-chat/device-binding/1.0.0";

/// Call-signaling protocol name (calls lane).
///
/// One-shot JSON signals over a dedicated `request_response` lane, mirroring the
/// device-binding pattern. Kinds: `"invite"` (the callee is asked to ring),
/// `"accept"`/`"reject"` (the callee's answer to an invite), and `"end"`
/// (either side tears the call down). The signaling slice carries no media:
/// `CallSignal::descriptor` is reserved for the later offer/answer payload.
pub const CALL_PROTOCOL_NAME: &str = "/p2p-chat/call/1.0.0";

/// Voice media protocol name (calls lane; US-044).
///
/// One CBOR-encoded μ-law frame per request, with a lightweight ack. A separate
/// lane keeps 50 frames/second from occupying signaling, DM or typing slots.
pub const CALL_MEDIA_PROTOCOL_NAME: &str = "/p2p-chat/call-media/1.0.0";

/// Typing-indicator protocol name (US-009).
///
/// A dedicated `request_response` lane keeps fire-and-forget typing updates out
/// of the DM request slots: each signal occupies its own short-lived stream and
/// is acknowledged immediately. Nothing is persisted — both frontends apply a
/// short TTL to the received signal.
pub const TYPING_PROTOCOL_NAME: &str = "/p2p-chat/typing/1.0.0";

/// Message-reaction protocol name (US-008).
///
/// Reactions are persistent social data, so unlike typing they receive a real
/// ack: the sender applies its change locally and the ack only confirms the peer
/// accepted the signal. A dedicated lane keeps a burst of reacts out of the DM
/// and typing slots.
pub const REACTION_PROTOCOL_NAME: &str = "/p2p-chat/reactions/1.0.0";

/// File-transfer protocol name (files lane §12).
///
/// A dedicated `request_response` lane for content-addressed attachments. The
/// receiver drives every transfer: it requests the metadata (`"meta"`), then
/// pulls fixed-size chunks (`"chunk"`) sequentially until the file is complete.
/// The sender serves purely from its content-addressed store (prepared by
/// `files::store_outgoing_file` before the message is sent, so the blob is
/// already on disk when the receiver asks).
pub const FILE_TRANSFER_PROTOCOL_NAME: &str = "/p2p-chat/files/1.0.0";

/// File-share / folder-sync protocol name (share lane).
///
/// A dedicated `request_response` lane for versioned share manifests and ACL
/// checks. Bytes still move over the attachment file lane; this lane only
/// carries offers, manifest requests, manifests and write submissions.
pub const SHARE_PROTOCOL_NAME: &str = "/p2p-chat/shares/1.0.0";

/// Default chat topic
pub const CHAT_TOPIC: &str = "test-net";

/// Combined network behavior for p2p chat
#[derive(NetworkBehaviour)]
pub struct AppBehaviour {
    /// Gossipsub protocol handler for broadcast messages
    pub gossipsub: gossipsub::Behaviour,
    /// Request-response protocol handler for direct messages
    pub request_response: request_response::Behaviour<ChatCodec>,
    /// Request-response protocol handler for signed device-binding exchanges
    /// (identity lane §11: intro + account-signed claims)
    pub device_binding: request_response::Behaviour<DeviceBindingCodec>,
    /// Request-response protocol handler for signed friend requests
    /// (public-DHT discovery phase 3: invite + explicit accept/decline)
    pub friend_request: request_response::Behaviour<FriendRequestCodec>,
    /// Request-response protocol handler for call signaling (calls lane:
    /// invite/accept/reject/end).
    pub call_signaling: request_response::Behaviour<CallSignalCodec>,
    /// Request-response protocol handler for voice frames (calls lane, US-044).
    pub call_media: request_response::Behaviour<crate::call_media::MediaCodec>,
    /// Request-response protocol handler for transient DM typing indicators
    /// (US-009): a separate lane so signals never consume a DM request slot.
    pub typing: request_response::Behaviour<TypingCodec>,
    /// Request-response protocol handler for persistent message reactions
    /// (US-008): a separate lane so a burst of reacts cannot starve DMs.
    pub reactions: request_response::Behaviour<ReactionCodec>,
    /// Request-response protocol handler for content-addressed file transfers
    /// (files lane §12): the receiver pulls metadata and chunks, the sender
    /// serves them from its on-disk store.
    pub file_transfer: request_response::Behaviour<FileTransferCodec>,
    /// Request-response protocol handler for versioned file shares / folder
    /// sync (share lane): offers, manifests and revision-checked writes.
    pub shares: request_response::Behaviour<ShareCodec>,
    /// mDNS protocol handler for peer discovery (when mdns feature is enabled)
    #[cfg(feature = "mdns")]
    pub mdns: libp2p::mdns::tokio::Behaviour,
    /// Kademlia DHT for internet-wide peer discovery (when kad feature is enabled)
    #[cfg(feature = "kad")]
    pub kad: libp2p::kad::Behaviour<libp2p::kad::store::MemoryStore>,
    /// Identify protocol: exchanges peer info + listen addresses (needed by kad)
    #[cfg(feature = "kad")]
    pub identify: libp2p::identify::Behaviour,
    /// Circuit-relay server (when relay feature is enabled): lets this node
    /// relay connections for peers behind NAT.
    #[cfg(feature = "relay")]
    pub relay_server: libp2p::relay::Behaviour,
    /// Circuit-relay client (when relay feature is enabled): lets this node
    /// use relay servers to become reachable from behind NAT.
    #[cfg(feature = "relay")]
    pub relay_client: libp2p::relay::client::Behaviour,
    /// `AutoNAT` (when nat feature is enabled): detects whether this node is
    /// publicly reachable.
    #[cfg(feature = "nat")]
    pub autonat: libp2p::autonat::Behaviour,
    /// `DCUtR` (when nat feature is enabled): hole punching through relays.
    #[cfg(feature = "nat")]
    pub dcutr: libp2p::dcutr::Behaviour,
    /// `UPnP` port mapping (when upnp feature is enabled): requests router port
    /// mappings for listen addresses. Disabled (`Toggle` off) in LAN-only
    /// mode (US-051): like bootstrap/relays, LAN-only nodes must not reach
    /// for the router WAN side.
    #[cfg(feature = "upnp")]
    pub upnp: libp2p::swarm::behaviour::toggle::Toggle<libp2p::upnp::tokio::Behaviour>,
    /// Ping protocol for connection liveness: detects dead peers (e.g. a node
    /// that was killed without closing the connection) and closes the
    /// connection so `ConnectionClosed` fires and the peer is marked offline.
    pub ping: ping::Behaviour,
    /// Hard caps on concurrent connections to prevent resource exhaustion when
    /// public DHT discovery connects to many unrelated peers.
    pub connection_limits: libp2p::connection_limits::Behaviour,
}

// AppBehaviourEvent is auto-generated by the NetworkBehaviour derive macro

/// Build the gossipsub behaviour, tuning history/heartbeat to network size.
fn build_gossipsub(
    key: &libp2p_identity::Keypair,
    network_size: NetworkSize,
) -> Result<gossipsub::Behaviour, String> {
    // Larger networks need a longer history and a slower heartbeat to avoid
    // redundant re-broadcasts.
    let (history_gossip, history_length, heartbeat_secs) = match network_size {
        NetworkSize::Small => (3, 20, 1),
        NetworkSize::Medium => (6, 30, 2),
        NetworkSize::Large => (12, 50, 5),
    };
    let config = gossipsub::ConfigBuilder::default()
        .max_transmit_size(262_144)
        .history_gossip(history_gossip)
        .history_length(history_length)
        .heartbeat_interval(std::time::Duration::from_secs(heartbeat_secs))
        .build()
        .map_err(|e| format!("invalid gossipsub config: {e}"))?;
    gossipsub::Behaviour::new(gossipsub::MessageAuthenticity::Signed(key.clone()), config)
        .map_err(|e| format!("Failed to create gossipsub behavior: {e}"))
}

/// The nine `request_response` behaviours, one per protocol lane.
type RequestResponseLanes = (
    request_response::Behaviour<ChatCodec>,
    request_response::Behaviour<DeviceBindingCodec>,
    request_response::Behaviour<FriendRequestCodec>,
    request_response::Behaviour<CallSignalCodec>,
    request_response::Behaviour<crate::call_media::MediaCodec>,
    request_response::Behaviour<TypingCodec>,
    request_response::Behaviour<ReactionCodec>,
    request_response::Behaviour<FileTransferCodec>,
    request_response::Behaviour<ShareCodec>,
);

/// Build the nine `request_response` lanes.
///
/// Each lane has its own protocol name so a burst of transient traffic (typing,
/// reactions, calls, device binding, file chunks) can never occupy a DM request
/// slot.
fn build_request_response_lanes() -> RequestResponseLanes {
    fn lane<C>(protocol: &'static str) -> request_response::Behaviour<C>
    where
        C: libp2p::request_response::Codec<Protocol = libp2p::StreamProtocol>
            + Default
            + Clone
            + Send
            + 'static,
    {
        request_response::Behaviour::new(
            [(
                libp2p::StreamProtocol::new(protocol),
                request_response::ProtocolSupport::Full,
            )],
            request_response::Config::default(),
        )
    }

    (
        lane(DM_PROTOCOL_NAME),
        lane(DEVICE_BINDING_PROTOCOL_NAME),
        lane(FRIEND_REQUEST_PROTOCOL_NAME),
        lane(CALL_PROTOCOL_NAME),
        lane(CALL_MEDIA_PROTOCOL_NAME),
        lane(TYPING_PROTOCOL_NAME),
        lane(REACTION_PROTOCOL_NAME),
        lane(FILE_TRANSFER_PROTOCOL_NAME),
        lane(SHARE_PROTOCOL_NAME),
    )
}

/// Build the app behavior with appropriate protocols and configurations
///
/// # Arguments
/// * `key` - libp2p identity keypair
/// * `network_size` - Network size enum for tuning behavior parameters
///
/// # Errors
/// Returns an error if any underlying libp2p protocol behavior fails to build
/// (e.g. an invalid gossipsub configuration or mDNS setup).
pub fn build_behaviour(
    key: &libp2p_identity::Keypair,
    network_size: NetworkSize,
    #[cfg(feature = "relay")] relay_client: libp2p::relay::client::Behaviour,
) -> Result<AppBehaviour, String> {
    p2plog_debug(format!(
        "Building behavior for network size: {network_size:?}"
    ));
    // Configure Gossipsub based on network size: larger networks need a longer
    // history and a slower heartbeat to avoid redundant re-broadcasts.
    let gossipsub = build_gossipsub(key, network_size)?;

    let (
        request_response,
        device_binding,
        friend_request,
        call_signaling,
        call_media,
        typing,
        reactions,
        file_transfer,
        shares,
    ) = build_request_response_lanes();

    // Liveness checks: ping every 10s, treat a missing pong within 10s as a
    // dead connection. This surfaces killed/disconnected peers within ~10-20s
    // instead of waiting on the (often never-elapsed) idle connection timeout.
    let ping = ping::Behaviour::new(
        ping::Config::new()
            .with_interval(std::time::Duration::from_secs(10))
            .with_timeout(std::time::Duration::from_secs(10)),
    );

    #[cfg(feature = "mdns")]
    let mdns = libp2p::mdns::tokio::Behaviour::new(
        libp2p::mdns::Config::default(),
        libp2p::PeerId::from_public_key(&key.public()),
    )
    .map_err(|e| format!("invalid mdns: {e}"))?;

    #[cfg(feature = "kad")]
    let kad = {
        let store = libp2p::kad::store::MemoryStore::new(key.public().to_peer_id());
        // Join the public (IPFS) Kademlia DHT for peer discovery, but stay in
        // client mode so we never store/serve records for other networks' peers
        // (avoids holding the global DHT's record set in memory).
        let mut kad = libp2p::kad::Behaviour::new(key.public().to_peer_id(), store);
        kad.set_mode(Some(libp2p::kad::Mode::Client));
        crate::net_diag::record_dht_mode("Client");
        kad
    };
    #[cfg(feature = "kad")]
    let identify =
        libp2p::identify::Behaviour::new(libp2p::identify::Config::new_with_signed_peer_record(
            // Use the IPFS identify protocol name so public bootstrap nodes can
            // exchange addresses with us; our own nodes still identify fine.
            "/ipfs/id/1.0.0".to_string(),
            key,
        ));

    #[cfg(feature = "relay")]
    let relay_server = {
        // Do not act as an open relay for the public internet by default: only
        // accept reservations when explicitly opted in via P2P_RELAY_SERVER=1.
        // LAN-only mode (US-051) always disables the server, whatever the env.
        let mut cfg = libp2p::relay::Config::default();
        if std::env::var("P2P_RELAY_SERVER").is_err() || crate::settings::lan_only() {
            cfg.max_reservations = 0;
            cfg.max_reservations_per_peer = 0;
            cfg.max_circuits = 0;
            cfg.max_circuits_per_peer = 0;
        }
        libp2p::relay::Behaviour::new(key.public().to_peer_id(), cfg)
    };

    #[cfg(feature = "nat")]
    let autonat = libp2p::autonat::Behaviour::new(
        key.public().to_peer_id(),
        libp2p::autonat::Config::default(),
    );

    #[cfg(feature = "nat")]
    let dcutr = libp2p::dcutr::Behaviour::new(key.public().to_peer_id());

    #[cfg(feature = "upnp")]
    let upnp = build_upnp();

    // Per-peer limit must exceed 1: AutoNAT dial-backs and DCUtR hole
    // punches open a second connection to a peer we are already connected
    // to, which a limit of 1 would refuse (surfacing as `DialError`).
    let connection_limits = libp2p::connection_limits::Behaviour::new(
        libp2p::connection_limits::ConnectionLimits::default()
            .with_max_established(Some(24))
            .with_max_established_incoming(Some(12))
            .with_max_established_outgoing(Some(16))
            .with_max_pending_incoming(Some(16))
            .with_max_pending_outgoing(Some(16))
            .with_max_established_per_peer(Some(4)),
    );

    Ok(AppBehaviour {
        gossipsub,
        request_response,
        device_binding,
        friend_request,
        call_signaling,
        call_media,
        typing,
        reactions,
        file_transfer,
        shares,
        #[cfg(feature = "mdns")]
        mdns,
        #[cfg(feature = "kad")]
        kad,
        #[cfg(feature = "kad")]
        identify,
        #[cfg(feature = "relay")]
        relay_server,
        #[cfg(feature = "relay")]
        relay_client,
        #[cfg(feature = "nat")]
        autonat,
        #[cfg(feature = "nat")]
        dcutr,
        #[cfg(feature = "upnp")]
        upnp,
        ping,
        connection_limits,
    })
}

/// `UPnP` port-mapping behaviour, toggled off in LAN-only mode (US-051) —
/// like bootstrap/relays, LAN-only nodes must not reach for the router WAN.
#[cfg(feature = "upnp")]
fn build_upnp() -> libp2p::swarm::behaviour::toggle::Toggle<libp2p::upnp::tokio::Behaviour> {
    libp2p::swarm::behaviour::toggle::Toggle::from(if crate::settings::lan_only() {
        crate::net_diag::record_upnp_status("Disabled (LAN-only mode)");
        None
    } else {
        Some(libp2p::upnp::tokio::Behaviour::default())
    })
}

/// Build a fully configured libp2p swarm for chat.
///
/// Sets up TCP (with nodelay), optional QUIC transport, the app behaviour
/// with adaptive network size, and a 60-second idle connection timeout.
///
/// # Errors
/// Returns an error if the libp2p identity cannot be loaded or if the swarm
/// (transport + behaviour) fails to build.
pub fn build_swarm(
    network_size: NetworkSize,
) -> color_eyre::Result<libp2p::swarm::Swarm<AppBehaviour>> {
    use std::time::Duration;

    let key = crate::get_libp2p_identity()?;

    let base = libp2p::SwarmBuilder::with_existing_identity(key)
        .with_tokio()
        .with_tcp(
            libp2p::tcp::Config::default().nodelay(true),
            libp2p::noise::Config::new,
            libp2p::yamux::Config::default,
        )?;

    #[cfg(feature = "quic")]
    let base = base.with_quic();

    #[cfg(feature = "dns")]
    let base = {
        #[cfg(target_os = "android")]
        {
            // hickory-resolver's system DNS reads Android config via ndk-context,
            // which is not initialized in this Flutter embedding and panics.
            // Use a fixed public resolver instead of the system resolver.
            let config = hickory_resolver::config::ResolverConfig::udp_and_tcp(
                &hickory_resolver::config::CLOUDFLARE,
            );
            base.with_dns_config(config, hickory_resolver::config::ResolverOpts::default())
        }
        #[cfg(not(target_os = "android"))]
        {
            base.with_dns()?
        }
    };

    #[cfg(feature = "relay")]
    let swarm = base
        .with_relay_client(libp2p::noise::Config::new, libp2p::yamux::Config::default)?
        .with_behaviour(
            |key, relay_client| -> Result<AppBehaviour, Box<dyn std::error::Error + Send + Sync>> {
                build_behaviour(key, network_size, relay_client).map_err(
                    |e| -> Box<dyn std::error::Error + Send + Sync> {
                        Box::new(std::io::Error::other(e))
                    },
                )
            },
        )?
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_mins(1)))
        .build();

    #[cfg(not(feature = "relay"))]
    let swarm = base
        .with_behaviour(
            |key| -> Result<AppBehaviour, Box<dyn std::error::Error + Send + Sync>> {
                build_behaviour(key, network_size).map_err(
                    |e| -> Box<dyn std::error::Error + Send + Sync> {
                        Box::new(std::io::Error::other(e))
                    },
                )
            },
        )?
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_mins(1)))
        .build();

    Ok(swarm)
}

#[cfg(test)]
#[path = "../tests/unit/unit_behavior.rs"]
mod tests;
