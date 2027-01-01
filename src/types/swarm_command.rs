//! Frontend-to-swarm commands (`types::SwarmCommand`).

use crate::reply::ReplyRef;

/// Commands sent to the swarm task
#[derive(Debug, Clone)]
pub enum SwarmCommand {
    /// Publish a message to the broadcast topic
    Publish {
        /// The message text to broadcast
        content: String,
        /// Optional sender nickname to include in the message
        nickname: Option<String>,
        /// Optional unique message ID
        msg_id: Option<String>,
        /// Optional attachment descriptor (files lane §12); the sender already
        /// staged the bytes with `files::store_outgoing_file`.
        attachment: Option<crate::files::MessageAttachment>,
        /// Immutable reply snapshot (US-006); `None` for an ordinary message.
        reply_to: Option<ReplyRef>,
    },
    /// Send a direct message to a peer
    SendDm {
        /// Recipient's peer ID
        peer_id: String,
        /// The message text
        content: String,
        /// Optional sender nickname
        nickname: Option<String>,
        /// Optional unique message ID
        msg_id: Option<String>,
        /// Optional ID of the message this is acknowledging (receipts only)
        ack_for: Option<String>,
        /// Optional attachment descriptor (files lane §12)
        attachment: Option<crate::files::MessageAttachment>,
        /// Immutable reply snapshot (US-006); `None` for an ordinary message.
        reply_to: Option<ReplyRef>,
    },
    /// Retry pending sealed DMs for a peer after an outbound failure (backoff).
    RetryOutbox {
        /// Recipient's peer ID
        peer_id: String,
    },
    /// Publish a message to a group's per-group gossipsub topic
    PublishGroup {
        /// The group to send to
        group_id: String,
        /// The message text
        content: String,
        /// Optional sender nickname
        nickname: Option<String>,
        /// Optional unique message ID
        msg_id: Option<String>,
        /// Optional attachment descriptor (files lane §12)
        attachment: Option<crate::files::MessageAttachment>,
        /// Immutable reply snapshot (US-006); `None` for an ordinary message.
        reply_to: Option<ReplyRef>,
    },
    /// Subscribe to a group's per-group gossipsub topic
    SubscribeGroup {
        /// The group to join
        group_id: String,
    },
    /// Unsubscribe from a group's per-group gossipsub topic
    UnsubscribeGroup {
        /// The group to leave
        group_id: String,
    },
    /// Dial a peer by multiaddr (manual peer address entry, US-053).
    Dial {
        /// The multiaddr to dial (e.g. /ip4/1.2.3.4/tcp/4001)
        address: String,
    },
    /// Look up a peer through Kademlia peer routing and dial its first usable
    /// address (public-DHT discovery, phase 2).
    LookupPeer {
        /// Canonical `PeerId` string supplied by the user.
        peer_id: String,
    },
    /// Send a device-binding request (intro or signed claim) to a peer over the
    /// dedicated request-response protocol (identity lane §11).
    SendDeviceBinding {
        /// The peer to send the request to
        peer_id: String,
        /// The device-binding payload to transmit (boxed: keeps this variant
        /// near the others so the command channel stays small)
        request: Box<crate::behavior::DeviceBindingRequest>,
    },
    /// Send a signed friend invite over the friend-request lane (phase 3).
    /// The request is already signed and tracked by Rust before it reaches the
    /// swarm; no contact is written by the sender.
    SendFriendRequest {
        /// Peer the invite is addressed to
        peer_id: String,
        /// Signed invite payload (boxed for the command channel)
        request: Box<crate::behavior::FriendRequest>,
    },
    /// Send a signed accept/decline for a stored incoming friend invite.
    RespondFriendRequest {
        /// Id of the stored invite this decision answers
        request_id: String,
        /// Inviter peer id carried by the incoming event; Rust matches it against
        /// the stored invite sender before signing the decision
        responder: String,
        /// Whether the local user accepted (Rust persists on `true` only)
        accepted: bool,
    },
    /// Send a call-signaling request to a peer over the dedicated
    /// request-response lane (calls lane: invite/accept/reject/end).
    SendCallSignal {
        /// The peer to send the signal to
        peer_id: String,
        /// The call-signaling payload (boxed: keeps the command channel small)
        signal: Box<crate::behavior::CallSignal>,
    },
    /// Open the media session of an accepted call (calls lane, US-044).
    StartCallMedia {
        /// Session id minted by the caller.
        call_id: String,
        /// Peer whose audio is exchanged in this session.
        peer_id: String,
    },
    /// Tear down the active media session (hang-up, reject or tab change).
    StopCallMedia,
    /// Encode and send one PCM block on the active media session.
    SendCallMedia {
        /// Session id the audio belongs to; mismatches are ignored.
        call_id: String,
        /// 16 kHz mono PCM samples (i16) from the local audio adapter.
        pcm: Vec<i16>,
    },
    /// Mute or unmute outgoing audio without tearing the session down.
    SetCallMediaMute {
        /// `true` stops sending frames; inbound audio keeps playing.
        muted: bool,
    },
    /// Send a transient typing state to a peer over the dedicated typing lane
    /// (US-009). Fire-and-forget from the UI's perspective: no message row,
    /// receipt, or persisted state is created.
    SendTyping {
        /// Recipient's peer ID
        peer_id: String,
        /// Whether the local user started or stopped composing.
        is_typing: bool,
    },
    /// Send an opt-in read receipt ("seen") for one message over the DM lane.
    /// Fire-and-forget like the typing lane: if the peer is offline the
    /// receipt is lost (control DMs never enter the outbox). Policy — whether
    /// read receipts are sent at all — is enforced by the API layer that
    /// queues this, not by the swarm.
    SendSeenReceipt {
        /// Peer that sent the original message (the receipt's destination)
        peer_id: String,
        /// The original message's `msg_id` the reader has viewed
        msg_id: String,
    },
    /// Publish an opt-in group read receipt ("seen", kind 4) on a group topic.
    /// Same policy rule as [`Self::SendSeenReceipt`]: gated by the API layer.
    SendGroupSeenReceipt {
        /// Group whose topic carries the receipt
        group_id: String,
        /// The original group message's id the reader has viewed
        msg_id: String,
    },
    /// Send a reaction change to a peer over the dedicated reaction lane
    /// (US-008). The command carries full peer lists because a DM reaction goes
    /// only to the partner while a broadcast/group reaction fans out to every
    /// peer that may hold the message.
    SendReaction {
        /// Peers that should receive the reaction change
        peer_ids: Vec<String>,
        /// The reaction change (boxed: keeps the command channel small)
        signal: Box<crate::behavior::ReactionSignal>,
    },
    /// Drop the live connection to a peer (blocklist toggle, US-054). New
    /// connections from a blocked peer are refused by the swarm handler anyway;
    /// this closes the one that existed before the block.
    DisconnectPeer {
        /// The peer whose connection should be closed
        peer_id: String,
    },
    /// Apply the persisted DHT/discovery mode to the running swarm (best-effort).
    /// Used when the Settings switch changes while the node is already running.
    ApplyDhtMode,
    /// Ask a peer for every share we are allowed to read (share lane).
    ListShares {
        /// Peer to query
        peer_id: String,
    },
    /// Ask a peer for one share's current manifest (share lane).
    RequestShareManifest {
        /// Peer to query (the share owner)
        peer_id: String,
        /// Share whose manifest is wanted
        share_id: String,
    },
    /// Advertise a share to a set of peers (share lane).
    SendShareOffer {
        /// Peers that should receive the offer
        peer_ids: Vec<String>,
        /// Offer payload (boxed: keeps the command channel small)
        offer: Box<crate::shares::ShareOffer>,
    },
    /// Submit a new snapshot based on `base_revision` (share lane). The owner
    /// rejects it if a newer revision landed in the meantime.
    PublishShareSnapshot {
        /// Share owner to submit to
        peer_id: String,
        /// Revision this snapshot was built from
        base_revision: u64,
        /// New snapshot (boxed: keeps the command channel small)
        manifest: Box<crate::shares::ShareManifest>,
    },
}
