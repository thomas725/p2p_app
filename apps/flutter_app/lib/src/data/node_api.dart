// Transport abstraction over the p2p node (docs/web_frontend.md).
//
// Every screen talks to the node through [NodeApi]. Two transports exist:
//  - [FrbNodeApi]: in-process flutter_rust_bridge FFI (Android/mobile), the
//    historical behavior;
//  - [HttpNodeApi]: JSON over WebSocket/HTTP to a `p2p_chat_server` process
//    (web build) — the node stays native on the server; the browser is a
//    pure display client.
//
// The interface mirrors the FRB surface 1:1 and is fully async so both
// transports fit; the pure UI helpers (time format, at-bottom, sorting,
// nickname validation) still execute in Rust on both paths — Dart never
// re-implements them.
library;

import 'dart:typed_data';

// PlatformInt64Util is frb's int<->i64 adapter; same internal import the
// generated bindings and the other transports use.
// ignore_for_file: invalid_use_of_internal_member
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show PlatformInt64;

import 'package:p2p_app_flutter/src/data/frb_node_api.dart';
import 'package:p2p_app_flutter/src/rust/connected.dart' show LastConnection;
import 'package:p2p_app_flutter/src/rust/api.dart'
    show
        BindShareParams,
        CreateShareParams,
        MobileShare,
        MobileShareGrant,
        RenameShareManifestEntryParams,
        ReviseShareManifestForDeletionParams;
import 'package:p2p_app_flutter/src/rust/direct_invite.dart'
    show DirectInviteAcceptResult, DirectInviteSummary;
import 'package:p2p_app_flutter/src/rust/location.dart'
    show LocationRecipient, LocationShareInput;
import 'package:p2p_app_flutter/src/rust/location/track.dart'
    show LocationTrackPoint, LocationTrackPointRow;

import 'package:p2p_app_flutter/src/util/ui_utils.dart' as ui;

import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag.dart';
import 'package:p2p_app_flutter/src/rust/net_diag/quality.dart'
    show PeerQuality;
import 'package:p2p_app_flutter/src/rust/notifications.dart';
import 'package:p2p_app_flutter/src/rust/reactions.dart';
import 'package:p2p_app_flutter/src/rust/network_config.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareManifest, ShareOffer;
import 'package:p2p_app_flutter/src/rust/settings.dart' show LocationDefaults;
import 'package:p2p_app_flutter/src/rust/theme.dart';

/// The active transport. Defaults to the in-process FFI bridge; `main()`
/// swaps in [HttpNodeApi] for the web build. Tests may replace it with a
/// fake implementing this interface.
NodeApi nodeApi = FrbNodeApi();

/// Node access surface shared by every screen (see library doc).
abstract class NodeApi {
  /// Whether calls round-trip to a remote node server (web) or execute
  /// in-process (mobile). Lets platform-specific helpers (attachment
  /// opening, Android services) branch on where the node lives.
  bool get isRemoteTransport;

  // --- Node lifecycle / status ---

  /// Initialize the database at [dbPath] and return peer info. On the remote
  /// transport the server owns the database; this returns the server's current
  /// status and ignores [dbPath].
  Future<MobileInitStatus> initMobileDatabase({required String dbPath});

  Future<MobilePeerStatus> getMobilePeerStatus();

  /// Live network diagnostics: OS interfaces (name/MAC/IPv4/IPv6), AutoNAT/
  /// DCUtR reachability, relay reservations, and DHT connectivity/announcement
  /// state. One polled snapshot shared by the Settings views.
  Future<NetworkDetails> getNetworkDetails();
  Future<int> getDhtRoutingCacheCount();

  /// The last connection to show when no peer is currently connected. Rust
  /// resolves both the peer label and the local timestamp: this session's last
  /// disconnect, or (after a restart) the most recently seen known peer. Null
  /// means there is nothing to report yet.
  Future<LastConnection?> getLastConnection();

  /// Live ping-based connection quality for [peerId] (RTT, ping counts, loss),
  /// with the Rust-formatted display labels. Zeroed/`n/a` when the peer is not
  /// connected or no ping has completed yet.
  Future<PeerQuality> getPeerQuality(String peerId);

  Future<String> startNode({required String dbPath});

  Future<String> startNodeAuto();

  Future<void> stopNode();

  // --- Event pump ---

  /// Deliver every swarm event to [onEvent] until [stopEventPump]. FFI: a
  /// 200 ms poll loop over `pollEvent`; remote: server-pushed frames.
  void startEventPump(void Function(SwarmEventJson event) onEvent);

  void stopEventPump();

  // --- Logs ---

  Future<List<String>> getLogs();

  Future<void> clearLogs();

  // --- Broadcast / DM messages ---

  Future<List<ChatMessage>> loadBroadcastMessages({required int limit});

  /// Broadcasts newer than the persisted viewed marker, for the "N new" badge.
  /// Rust owns the watermark so every transport agrees after a restart.
  Future<int> getBroadcastUnreadCount();

  /// Persist that every broadcast currently in history has been viewed.
  Future<void> markBroadcastViewed();

  Future<List<ChatMessage>> loadDmMessages({
    required String peerId,
    required int limit,
  });

  /// Search this conversation's stored history (scope: [groupId] wins, then
  /// [peerId], both null means the broadcast chat). Results are fully
  /// Rust-formatted display rows; a blank query returns no rows.
  Future<List<ChatSearchResult>> searchChatMessages({
    String? peerId,
    String? groupId,
    required String query,
    int limit = 100,
  });

  /// Export one conversation's stored history as text (same scope rule as
  /// [searchChatMessages]). Every display string is Rust-formatted; the
  /// caller only saves the returned text.
  Future<String> exportChatTranscript({
    String? peerId,
    String? groupId,
    int limit = 1000,
  });

  /// Locally hide one sent message (broadcast/DM when [isGroup] is false,
  /// group message when it is true). This is a tombstone on this device only:
  /// no retraction is sent and other peers keep their copy.
  Future<void> deleteMessage({required int messageId, required bool isGroup});

  /// Locally replace the body of one sent message (US-005). Device-only: no
  /// edit is sent, so peers keep the original body.
  Future<void> editMessage({
    required int messageId,
    required bool isGroup,
    required String content,
  });

  /// Send a transient DM typing state (`true` = started, `false` = stopped)
  /// over the dedicated fire-and-forget lane (US-009).
  Future<void> sendTyping({required String peerId, required bool isTyping});

  /// Toggle this install's reaction on a message and return the fresh
  /// aggregated chips (US-008). The canonical summaries come from Rust on every
  /// transport; Dart never assembles counts or "mine" flags itself.
  Future<List<ReactionSummary>> toggleReaction({
    required String msgId,
    required String emoji,
  });

  /// Load the aggregated reaction chips for one message (US-008).
  Future<List<ReactionSummary>> getReactions({required String msgId});

  /// Validate a custom reaction token against the canonical Rust rule before
  /// sending it through [toggleReaction] (empty/overlong rejected, max 32 chars).
  Future<bool> validateEmoji({required String emoji});

  /// Default quick-reaction tokens, owned by Rust and shared with the TUI.
  Future<List<String>> quickReactions();

  /// Send a broadcast. Attachments arrive either as a server-local path (FFI)
  /// or as raw [attachmentBytes] + [attachmentName] that the remote transport
  /// uploads to the node first (files lane §12). [replyTo] is an immutable
  /// quote snapshot captured when the user picked Reply (US-006).
  Future<ChatMessage> saveOutgoingBroadcast({
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  });

  Future<ChatMessage> saveOutgoingDm({
    required String peerId,
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  });

  Future<ChatMessage> saveIncomingMessage({
    required String content,
    required String peerId,
    required bool isDirect,
    String? nickname,
    String? latency,
    String? msgId,
    ReplyRef? replyTo,
    required bool encrypted,
    MobileAttachment? attachment,
  });

  Future<void> dialPeer({required String address});

  /// Look up a public `PeerId` through Kademlia peer routing. The result arrives
  /// as a `peer_lookup_result` event; no contact is persisted here.
  Future<void> lookupPeer({required String peerId});

  /// Candidate dialable addresses for a direct-address invite.
  Future<List<String>> directInviteCandidates();

  /// Generate a signed, time-limited direct-address invite (no DHT).
  Future<DirectInviteSummary> generateDirectInvite({
    required List<String> addresses,
    required int validitySecs,
  });

  /// Verify a direct-address invite and dial its addresses. No contact is
  /// persisted and no friend request is sent.
  Future<DirectInviteAcceptResult> acceptDirectInvite({required String invite});

  /// Send a signed friend request to a peer found by ID/dial. No contact is
  /// persisted until the remote explicitly accepts.
  Future<void> sendFriendRequest({required String peerId});

  /// Accept or decline a verified incoming friend request. [responder] is the
  /// inviter's install peer id from the incoming event; Rust matches it against
  /// the stored invite sender before signing the decision.
  Future<void> respondFriendRequest({
    required String requestId,
    required String responder,
    required bool accepted,
  });

  // --- Persisted network configuration (bootstrap + relay multiaddrs) ---

  /// Every persisted network peer, oldest first. The node reads this list once
  /// at start, so edits apply on the next start.
  Future<List<NetworkPeer>> listNetworkPeers();

  /// Persist one peer multiaddr (`kind` = `bootstrap` or `relay`). The address
  /// is validated in Rust; relay entries need a `/p2p/<peer-id>` suffix.
  Future<NetworkPeer> addNetworkPeer({
    required String kind,
    required String multiaddr,
  });

  /// Remove the persisted entry with [id]; true when a row was deleted.
  Future<bool> removeNetworkPeer({required int id});

  /// Whether LAN-only mode is enabled (US-051). Disables DHT, relays and
  /// internet bootstrap; mDNS and direct dials still work.
  Future<bool> getLanOnly();

  /// Persist the LAN-only toggle (US-051). Applies on next node start.
  Future<void> setLanOnly({required bool enabled});

  /// Whether read receipts ("seen") are enabled. Off by default; the Settings
  /// privacy toggle. Rust refuses to send receipts while this is false.
  Future<bool> getReadReceipts();

  /// Persist the read-receipts privacy toggle. Applies immediately.
  Future<void> setReadReceipts({required bool enabled});

  /// Send an opt-in read receipt for one DM we received. Rust owns the
  /// policy: returns false (and sends nothing) when the toggle is off.
  Future<bool> markDmSeen({required String peerId, required String msgId});

  /// Which of the given message ids a recipient marked as read (kind-2), in
  /// one batched round trip (DM seen decorations on history load).
  Future<List<String>> dmSeenMessageIds({required List<String> msgIds});

  /// Publish an opt-in read receipt ("seen", kind 4) for one group message we
  /// received. Rust owns the policy: returns false (sends nothing) while the
  /// privacy toggle is off.
  Future<bool> markGroupSeen({required String groupId, required String msgId});

  /// Whether an attachment should render as an image thumbnail (Rust owns the
  /// decision; synchronous like the other label helpers, with a local mirror
  /// as the FRB-less/test fallback in [attachmentIsImageFallback]).
  bool attachmentIsImageSync({String? mime, required String name});

  /// DHT/discovery mode: `off`, `public`, or `private`.
  Future<String> getDhtMode();

  /// Local tox public key hex, when tox interop is enabled and running.
  Future<String?> getToxPublicKey();

  /// Human-readable label for a DHT/discovery mode.
  Future<String> dhtModeLabel({required String mode});

  /// Synchronous variant of [dhtModeLabel]; `null` means a cold remote miss.
  String? dhtModeLabelSync({required String mode});

  /// Human-readable subtitle for a DHT/discovery mode.
  Future<String> dhtModeSubtitle({required String mode});

  /// Synchronous variant of [dhtModeSubtitle]; `null` means a cold remote miss.
  String? dhtModeSubtitleSync({required String mode});

  /// Persist the DHT/discovery mode and apply it live when the node is running.
  Future<void> setDhtMode({required String mode});

  /// Public-DHT choice: `unset`, `enabled`, or `disabled`. Node-start only.
  Future<String> getPublicDhtChoice();

  /// Persist the public-DHT choice. Applies on next node start.
  Future<void> setPublicDhtEnabled({required bool enabled});

  /// IPs allowed in DHT announcements; empty means any available.
  Future<List<String>> getPublicDhtAddresses();

  /// Validate and persist the DHT address allow-list. Node-start only.
  Future<void> setPublicDhtAddresses({required List<String> addresses});

  /// Resolved theme (US-025/US-026), including the available accent swatches.
  Future<AppTheme> getTheme();

  /// Persist the dark/light + accent choice. An unknown accent is rejected in
  /// Rust, so the palette cannot drift between frontends.
  Future<void> setTheme({required bool dark, required String accentName});

  /// Persisted notification delivery channels (US-027/US-028). Text and policy
  /// are Rust-owned; the frontends only deliver the payload on the event.
  Future<NotificationSettings> getNotificationSettings();

  /// Persist both notification channels in one round trip.
  Future<void> setNotificationSettings({
    required bool sound,
    required bool desktop,
  });

  // --- Peer blocklist / mute (US-054) ---

  /// Whether [peerId] is muted. Blocked peers are ignored at the swarm
  /// boundary: their traffic is dropped and they are never dialed.
  Future<bool> isPeerBlocked({required String peerId});

  /// Block one peer; true when it was not already blocked.
  Future<bool> blockPeer({required String peerId});

  /// Unblock one peer; true when a row was removed.
  Future<bool> unblockPeer({required String peerId});

  /// Every blocked peer id, oldest first.
  Future<List<String>> listBlockedPeers();

  // --- Groups ---

  Future<MobileGroup> createGroup({required String name});

  Future<List<MobileGroup>> listGroups();

  Future<List<MobileGroupMessage>> loadGroupMessages({
    required String groupId,
    required int limit,
  });

  Future<MobileGroupMessage> saveOutgoingGroup({
    required String groupId,
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  });

  Future<MobileGroup> acceptGroupInvite({required String groupId});

  /// Leave a group: delete its local rows and unsubscribe from its topic.
  /// Local-only — other members keep their copy of the history.
  Future<void> deleteGroup({required String groupId});

  // --- Nicknames / labels ---

  Future<void> setSelfNickname({required String nickname});

  /// Set the local nickname shown for a peer (this install only).
  Future<void> setPeerLocalNickname({
    required String peerId,
    required String nickname,
  });

  /// Set (or clear with `null`) the owner-side display-name override for a
  /// bound user contact. Rust derives the owner and validates the nickname, so
  /// callers pass only the contact id and the desired override.
  Future<void> setContactNickname({
    required String contactUserId,
    String? nickname,
  });

  Future<bool> validateNickname({required String nickname});

  Future<String> networkSizeLabel({required int peerCount});

  /// Canonical error text shown when creating a group fails.
  Future<String> groupCreateFailedNotice({required String error});

  /// Canonical confirmation text shown after a group invite is accepted.
  Future<String> groupJoinedNotice({required String displayName});

  /// Canonical error text shown when a group invite cannot be accepted.
  Future<String> groupInviteFailedNotice({required String error});

  /// Canonical error text shown when a direct invite cannot be generated.
  Future<String> directInviteGenerateFailedNotice({required String error});

  /// Canonical notice shown after a direct invite is copied.
  Future<String> directInviteCopiedNotice();

  /// Canonical error text shown when a pasted direct invite is rejected.
  Future<String> directInviteNotAcceptedNotice({required String error});

  /// Canonical error text shown when a location track cannot be loaded.
  Future<String> locationTrackLoadFailedNotice({
    required String peerId,
    required String error,
  });

  /// Canonical error text shown when a location track cannot be exported.
  Future<String> locationTrackExportFailedNotice({required String error});

  /// Canonical error text shown when notification settings cannot be saved.
  Future<String> settingsNotificationNotSavedNotice({required String error});

  /// Canonical error text shown when the DHT mode cannot be saved.
  Future<String> settingsDhtModeNotSavedNotice({required String error});

  /// Canonical error text shown when public DHT addresses cannot be saved.
  Future<String> settingsDhtAddressesNotSavedNotice({required String error});

  /// Canonical error text shown when the theme cannot be saved.
  Future<String> settingsThemeNotSavedNotice({required String error});

  /// Canonical notice shown after a network peer was saved.
  Future<String> networkPeerSavedNotice();

  /// Canonical error text shown when a network peer cannot be saved.
  Future<String> networkPeerNotSavedNotice({required String error});

  /// Canonical error text shown when a network peer cannot be removed.
  Future<String> networkPeerNotRemovedNotice({required String error});

  /// Canonical notice shown while a manual dial starts.
  Future<String> dialingPeerNotice({required String address});

  /// Canonical error text shown when a manual dial fails.
  Future<String> dialPeerFailedNotice({
    required String address,
    required String error,
  });

  /// Canonical notice shown when a peer ID lookup starts.
  Future<String> peerLookupStartedNotice({required String peerId});

  /// Canonical error text shown when a peer ID lookup fails.
  Future<String> peerLookupFailedNotice({required String error});

  /// Canonical notice shown when a peer lookup has no peer ID.
  Future<String> enterPeerIdToLookupNotice();

  /// Canonical error text shown when location settings cannot be loaded.
  Future<String> locationSettingsLoadFailedNotice({required String error});

  /// Canonical error text shown when location sharing cannot be started.
  Future<String> locationShareFailedNotice({required String error});

  /// Canonical error text shown when location sharing cannot be stopped.
  Future<String> locationShareStopFailedNotice({required String error});

  /// Canonical notice shown after a friend request was sent.
  Future<String> friendRequestSentNotice({required String peerId});

  /// Canonical error text shown when sending a friend request fails.
  Future<String> friendRequestSendFailedNotice({required String error});

  /// Canonical confirmation text shown after leaving a group locally.
  Future<String> groupLeftNotice({required String displayName});

  /// Canonical error text shown when leaving a group fails.
  Future<String> groupLeaveFailedNotice({required String error});

  /// Canonical validation notice shown when a message body is empty.
  Future<String> messageBodyEmptyNotice();

  /// Canonical notice shown when logs were copied to the clipboard.
  Future<String> noMessagesYetPlaceholder();

  /// Synchronous variant of [noMessagesYetPlaceholder]; `null` means a cold remote miss.
  String? noMessagesYetPlaceholderSync();
  Future<String> serviceNotRunningPlaceholder();

  /// Synchronous variant of [serviceNotRunningPlaceholder]; `null` means a cold remote miss.
  String? serviceNotRunningPlaceholderSync();
  Future<String> offlineLabel();

  /// Synchronous variant of [offlineLabel]; `null` means a cold remote miss.
  String? offlineLabelSync();
  Future<String> noSharesYetPlaceholder();

  /// Synchronous variant of [noSharesYetPlaceholder]; `null` means a cold remote miss.
  String? noSharesYetPlaceholderSync();
  Future<String> emptyGroupListPlaceholder();

  /// Synchronous variant of [emptyGroupListPlaceholder]; `null` means a cold remote miss.
  String? emptyGroupListPlaceholderSync();
  Future<String> noContactsYetPlaceholder();

  /// Synchronous variant of [noContactsYetPlaceholder]; `null` means a cold remote miss.
  String? noContactsYetPlaceholderSync();
  Future<String> noContactsMatchPlaceholder();

  /// Synchronous variant of [noContactsMatchPlaceholder]; `null` means a cold remote miss.
  String? noContactsMatchPlaceholderSync();
  Future<String> noFriendsYetPlaceholder();

  /// Synchronous variant of [noFriendsYetPlaceholder]; `null` means a cold remote miss.
  String? noFriendsYetPlaceholderSync();
  Future<String> noPendingFriendRequestsPlaceholder();

  /// Synchronous variant of [noPendingFriendRequestsPlaceholder]; `null` means a cold remote miss.
  String? noPendingFriendRequestsPlaceholderSync();
  Future<String> noDiscoveredPeersPlaceholder();

  /// Synchronous variant of [noDiscoveredPeersPlaceholder]; `null` means a cold remote miss.
  String? noDiscoveredPeersPlaceholderSync();
  Future<String> contactsEmptyPlaceholder({required bool searchActive});

  /// Synchronous variant of [contactsEmptyPlaceholder]; `null` means a cold remote miss.
  String? contactsEmptyPlaceholderSync({required bool searchActive});
  Future<String> noShareManifestPlaceholder();

  /// Synchronous variant of [noShareManifestPlaceholder]; `null` means a cold remote miss.
  String? noShareManifestPlaceholderSync();
  Future<String> shareManifestEmptyPlaceholder();

  /// Synchronous variant of [shareManifestEmptyPlaceholder]; `null` means a cold remote miss.
  String? shareManifestEmptyPlaceholderSync();
  Future<String> noShareGrantsPlaceholder();

  /// Synchronous variant of [noShareGrantsPlaceholder]; `null` means a cold remote miss.
  String? noShareGrantsPlaceholderSync();
  Future<String> shareNetworkNoPeersPlaceholder();
  Future<String> shareDiscoveryNoPeersPlaceholder();
  Future<String> shareDiscoveryNoOffersPlaceholder();
  Future<String> shareLocalRootNotBound();
  Future<String> emptySharesHintNeutral({required bool hasDiscoveredOffers});

  /// Synchronous variant of [emptySharesHintNeutral]; `null` means a cold remote miss.
  String? emptySharesHintNeutralSync({required bool hasDiscoveredOffers});
  Future<String> shareLastEventLabel({required String notice});

  /// Synchronous variant of [shareLastEventLabel]; `null` means a cold remote miss.
  String? shareLastEventLabelSync({required String notice});
  Future<String> noDmMessagesPlaceholder();

  /// Synchronous variant of [noDmMessagesPlaceholder]; `null` means a cold remote miss.
  String? noDmMessagesPlaceholderSync();
  Future<String> noGroupMessagesPlaceholder();

  /// Synchronous variant of [noGroupMessagesPlaceholder]; `null` means a cold remote miss.
  String? noGroupMessagesPlaceholderSync();
  Future<String?> unreadCountLabel({required int count});
  Future<String> messagesCopiedNotice({required int count});
  Future<String> logsEmptyNotice();
  Future<String> logsNothingToCopyNotice();
  Future<String> logsCopiedNotice();

  /// Canonical error shown when copying logs fails.
  Future<String> logsCopyFailedNotice();

  /// Canonical error shown when clearing logs fails.
  Future<String> logsClearFailedNotice();

  /// Canonical error shown when copying selected messages fails.
  Future<String> messagesCopyFailedNotice();

  /// Canonical error text shown when sending a direct message fails.
  Future<String> dmSendFailedNotice({required String error});

  /// Canonical error text shown when sending a group message fails.
  Future<String> groupSendFailedNotice({required String error});

  /// Canonical error text shown when sending a group attachment fails.
  Future<String> groupAttachmentSendFailedNotice({required String error});

  /// Canonical error text shown when sending a direct-message attachment fails.
  Future<String> dmAttachmentSendFailedNotice({required String error});

  /// Canonical error text shown when sending a broadcast fails.
  Future<String> broadcastSendFailedNotice({required String error});

  /// Canonical error text shown when sending a broadcast attachment fails.
  Future<String> broadcastAttachmentSendFailedNotice({required String error});

  /// Canonical error text shown when starting a call fails.
  Future<String> callStartFailedNotice({required String error});

  /// Canonical error text shown when sending a device-binding intro fails.
  Future<String> deviceIntroSendFailedNotice({required String error});

  /// Canonical notice shown when a device-binding intro was sent.
  Future<String> deviceIntroSentNotice({required String label});

  /// Canonical error text shown when editing a message fails.
  Future<String> messageEditFailedNotice({required String error});

  /// Canonical error text shown when deleting a message fails.
  Future<String> messageDeleteFailedNotice({required String error});

  /// Canonical summary shown after deleting selected sent messages locally.
  Future<String> messageDeleteSummaryNotice({
    required int deleted,
    required int failed,
  });

  Future<String> deleteMessageConfirmTitle({required int count});
  Future<String> deleteMessageConfirmBody();
  Future<String> deleteMessageConfirmButton();
  Future<String> deleteMessageCancelButton();
  Future<String> shareDeleteConfirmTitle({required String name});
  Future<String> shareDeleteConfirmBody();
  Future<String> groupLeaveConfirmTitle({required String displayName});
  Future<String> groupLeaveConfirmBody();
  Future<String> groupLeaveConfirmButton();
  Future<String> groupLeaveMenuLabel();
  Future<String> friendRequestsSectionLabel({required int count});

  /// Synchronous variant of [friendRequestsSectionLabel]; `null` means a cold remote miss.
  String? friendRequestsSectionLabelSync({required int count});
  Future<String> friendsSectionLabel({required int count});

  /// Synchronous variant of [friendsSectionLabel]; `null` means a cold remote miss.
  String? friendsSectionLabelSync({required int count});
  Future<String> discoveredPeersSectionLabel({required int count});

  /// Synchronous variant of [discoveredPeersSectionLabel]; `null` means a cold remote miss.
  String? discoveredPeersSectionLabelSync({required int count});

  /// Canonical error text shown when deleting a local share fails.
  Future<String> shareDeleteFailedNotice({required String error});

  /// Canonical notice shown after a local share was deleted.
  Future<String> shareDeletedNotice({required String name});

  /// Canonical error text shown when creating a local share fails.
  Future<String> shareCreateFailedNotice({required String error});

  /// Canonical notice shown after a local share was created.
  Future<String> shareCreatedNotice({required String name});

  /// Canonical error text shown when binding a share folder fails.
  Future<String> shareBindFolderFailedNotice({required String error});

  /// Canonical error text shown when clearing a share folder binding fails.
  Future<String> shareClearFolderFailedNotice({required String error});

  /// Canonical error text shown when snapshotting a share folder fails.
  Future<String> shareSnapshotFailedNotice({required String error});

  /// Canonical error text shown when adding files to a share fails.
  Future<String> shareAddFilesFailedNotice({required String error});

  /// Canonical notice shown when a share snapshot is requested before a folder is bound.
  Future<String> shareBindFolderRequiredNotice();

  /// Canonical notice shown when a web upload has no bytes.
  Future<String> shareUploadNoBytesNotice();

  /// Canonical error text shown when picking a folder for a share fails.
  Future<String> sharePickFolderFailedNotice({required String error});

  /// Canonical error text shown when picking files for a share fails.
  Future<String> sharePickFilesFailedNotice({required String error});

  /// Canonical error text shown when uploading a file to a share fails.
  Future<String> shareUploadFileFailedNotice({required String error});

  /// Canonical error text shown when publishing a share revision fails.
  Future<String> sharePublishFailedNotice({required String error});

  /// Canonical notice shown when publishing the initial share revision is requested.
  Future<String> shareInitialRevisionNoPreviousNotice();

  /// Canonical notice shown when a share publish needs a manifest to be refreshed.
  Future<String> shareManifestRefreshRequiredNotice();

  /// Canonical notice shown when a share publish needs a connected peer.
  Future<String> sharePublishPeerRequiredNotice();

  /// Canonical notice shown when a share rename needs a connected peer.
  Future<String> shareRenamePeerRequiredNotice();

  /// Canonical notice shown when a cached share manifest is stale for publishing.
  Future<String> shareManifestStaleForPublishNotice({required String shareId});

  /// Canonical notice shown when a share manifest has no entries to remove.
  Future<String> shareManifestEmptyNotice();

  /// Canonical notice shown after a share revision was submitted for owner review.
  Future<String> shareRevisionSubmittedNotice({required int revision});

  /// Canonical hint shown when selecting manifest files to remove before publishing.
  Future<String> sharePublishSelectFilesHint();

  /// Canonical notice shown after share visibility changes.
  Future<String> shareVisibilityNotice({
    required String kind,
    required bool publicWrite,
  });

  /// Canonical notice shown after a share rename was submitted.
  Future<String> shareRenameSubmittedNotice({
    required String oldPath,
    required String newPath,
    required String peerId,
  });

  /// Canonical notice shown after a share snapshot revision was submitted.
  Future<String> shareSnapshotSubmittedNotice({
    required int revision,
    required String peerId,
  });

  /// Canonical notice shown after a share deletion revision was submitted.
  Future<String> shareDeletionSubmittedNotice({
    required int count,
    required String peerId,
  });

  /// Canonical notice shown after requesting a share manifest.
  Future<String> shareManifestRequestedNotice({required String peerId});

  /// Canonical notice shown when requesting a share manifest fails.
  Future<String> shareManifestRequestFailedNotice({required String error});

  /// Canonical notice shown after re-advertising a share.
  Future<String> shareReadvertisedNotice({required String peerId});

  /// Canonical notice shown when re-advertising a share fails.
  Future<String> shareReadvertiseFailedNotice({required String error});

  /// Canonical notice shown when building a share offer fails.
  Future<String> shareOfferBuildFailedNotice({required String error});

  /// Canonical notice shown after share discovery was requested from a peer.
  Future<String> shareDiscoveryRequestedNotice({required String peerId});

  /// Canonical notice shown when requesting a share list fails.
  Future<String> shareDiscoveryRequestFailedNotice({required String error});

  /// Canonical notice shown after accepting a discovered share offer.
  Future<String> shareDiscoveredAddedNotice({
    required String name,
    required String peerId,
  });

  /// Canonical notice shown when accepting a discovered share offer fails.
  Future<String> shareDiscoveredAddFailedNotice({required String error});

  /// Canonical error shown when changing share visibility fails.
  Future<String> shareVisibilityChangeFailedNotice({required String error});

  /// Canonical error shown when adding or updating a share grant fails.
  Future<String> shareGrantSetFailedNotice({required String error});

  /// Canonical error shown when revoking a share grant fails.
  Future<String> shareGrantRevokeFailedNotice({
    required String userId,
    required String error,
  });

  // --- Location sharing ---

  /// Validate a location share and build the canonical DM body. Rust owns all
  /// coordinate/frequency/duration validation; never send a location that this
  /// call rejected.
  Future<String> buildLocationMessage({required LocationShareInput input});

  /// Whether a continued sharing session is still active at `now` (epoch
  /// seconds). Rust owns the mode/expiry rule; Dart only supplies the clock.
  Future<bool> locationSessionActive({
    required double startedAt,
    required String mode,
    int? durationSecs,
    required double now,
  });

  /// Whether the next sample is due at `now` (epoch seconds).
  Future<bool> locationSendDue({
    double? lastSentAt,
    required double now,
    required int intervalSecs,
  });

  /// Extract the canonical map URL from a location message body, or `null` for
  /// ordinary chat text.
  Future<String?> locationMessageUrl({required String content});

  /// Whether the sensor should be queried again at `now` (epoch seconds).
  Future<bool> locationQueryDue({
    double? lastQueryAt,
    required double now,
    required int intervalSecs,
  });

  /// Defaults for the location-sharing dialog, validated and stored in Rust.
  Future<LocationDefaults> getLocationDefaults();

  /// Persist validated location-sharing defaults.
  Future<void> setLocationDefaults({required LocationDefaults input});

  /// Load one sending device's received location track, optionally filtered by
  /// Rust-parsed `fromText`/`toText`.
  Future<List<LocationTrackPoint>> loadLocationTrack({
    required String peerId,
    String? fromText,
    String? toText,
  });

  /// Render one device's points as a GPX 1.1 document.
  Future<String> locationGpx({
    required List<LocationTrackPoint> points,
    required String deviceLabel,
  });

  /// Build the capped directions URL for the newest points of a track.
  Future<String?> locationTrackUrl({required List<LocationTrackPoint> points});

  /// Canonical display rows for a received track.
  ///
  /// Rust owns coordinate precision and the sequence/final markers; the screen
  /// renders these strings instead of formatting numbers itself.
  Future<List<LocationTrackPointRow>> locationTrackPointRows({
    required List<LocationTrackPoint> points,
  });

  /// Other devices bound into this install's user, as share destinations.
  Future<List<LocationRecipient>> listLocationRecipients();

  /// Send one canonical location body to selected or all same-user devices;
  /// returns the peer ids the message was queued for.
  Future<List<String>> sendLocationToDevices({
    required List<String> selectedPeerIds,
    required bool allDevices,
    required String body,
  });

  // --- Identity / device binding ---

  Future<String?> getMyUserId();

  Future<List<MobileDeviceInfo>> getUserDevices({required String userId});

  Future<void> sendDeviceBindingIntro({required String peerId});

  Future<void> acceptDeviceBinding({
    required String peerId,
    required Uint8List devicePubkey,
  });

  // --- Peers + contacts ---

  /// Peers table rows with message counts in one round trip (replaces the
  /// former per-peer stat N+1).
  Future<List<PeerWithStats>> getPeersWithStats();

  Future<List<MobileContactRow>> getContactsWithStats();

  Future<List<ContactSortInput>> sortContacts({
    required List<ContactSortInput> contacts,
    required int sortColumn,
    required bool ascending,
  });

  Future<List<String>> canonicalPeerIds({required List<String> peerIds});

  Future<String?> selectConnectedPeer({
    required List<String> peerIds,
    String? preferred,
  });

  Future<List<ContactFilterInput>> filterContacts({
    required List<ContactFilterInput> contacts,
    required String query,
  });

  /// Synchronous variant of [filterContacts] for render paths. The
  /// in-process transport answers from Rust sync; the remote transport
  /// returns a memoized Rust answer, or `null` on a cold miss.
  List<ContactFilterInput>? filterContactsSync({
    required List<ContactFilterInput> contacts,
    required String query,
  });

  /// Relay-circuit subset of a listen-address list, computed by Rust.
  /// Synchronous variant for render paths; `null` means a cold remote miss.
  List<String>? circuitListenAddrsSync({required List<String> listenAddrs});

  // --- Calls (signaling + Rust-owned media transport) ---

  Future<String> startCall({required String peerId});

  Future<void> sendCallSignal({
    required String peerId,
    required String callId,
    required String kind,
  });

  /// Open the media session for an accepted call; peer audio then arrives as a
  /// `call_media` event with decoded PCM in `audio` (calls lane, US-044).
  Future<void> startCallMedia({required String callId, required String peerId});

  Future<void> stopCallMedia();

  /// Encode and send one 16 kHz mono PCM block (i16 samples) on the session.
  Future<void> sendCallMedia({required String callId, required List<int> pcm});

  /// Mute or unmute outgoing audio; inbound audio keeps playing.
  Future<void> setCallMediaMute({required bool muted});

  // --- Versioned file shares / folder sync ---

  /// Whether [ownUserId] owns a share owned by [ownerUserId]. Synchronous
  /// variant for render paths; `null` means a cold remote miss.
  bool? isShareOwnerSync({required String ownerUserId, String? ownUserId});

  /// Canonical public-write label (`yes`/`no`). Synchronous variant for
  /// render paths; `null` means a cold remote miss.
  String? sharePublicWriteLabelSync({required bool publicWrite});

  /// Canonical share-kind label. Synchronous variant for render paths;
  /// `null` means a cold remote miss.
  String? shareKindLabelSync({required String kind});

  /// Canonical grant-mode label. Synchronous variant for render paths;
  /// `null` means a cold remote miss.
  String? shareModeLabelSync({required String mode});

  /// Canonical local-root label. Synchronous variant for render paths;
  /// `null` means a cold remote miss.
  String? shareLocalRootLabelSync({String? localRoot});

  /// Canonical share-list meta line. Synchronous variant for render paths;
  /// `null` means a cold remote miss.
  String? shareListMetaSync({
    required String kind,
    required PlatformInt64 revision,
    required bool hasLocalRoot,
  });

  Future<List<MobileShare>> listShares();

  Future<MobileShare?> getShare(String shareId);

  Future<MobileShare> createShare({required CreateShareParams params});

  Future<void> bindShare({required BindShareParams params});

  Future<void> deleteShare(String shareId);

  /// Change visibility/public-write on a share owned by the local user.
  /// Rust resolves the caller and refuses peer-owned shares.
  Future<MobileShare> setShareVisibility({
    required String shareId,
    required String kind,
    required bool publicWrite,
  });

  Future<List<MobileShareGrant>> listShareGrants(String shareId);

  Future<void> setShareGrant({
    required String shareId,
    required String userId,
    required String mode,
  });

  Future<void> removeShareGrant({
    required String shareId,
    required String userId,
  });

  Future<ShareManifest?> loadShareManifest(String shareId);

  /// Build the next manifest revision from Rust's canonical stored snapshot.
  Future<ShareManifest> reviseShareManifestForDeletion({
    required ReviseShareManifestForDeletionParams params,
  });

  /// Build the next manifest revision after renaming one stored entry.
  Future<ShareManifest> reviseShareManifestForRename({
    required RenameShareManifestEntryParams params,
  });

  /// Native-only raw store write. Web clients must use
  /// [publishShareSnapshot], which enforces ACLs and `base_revision`; the web
  /// transport rejects this method.
  Future<void> saveShareManifest({
    required String shareId,
    required ShareManifest manifest,
  });

  Future<MobileShare> acceptShareOffer({required ShareOffer offer});

  /// Merge a discovered share offer into rows (canonical Rust policy).
  Future<List<({String peerId, ShareOffer offer})>> mergeDiscoveredShareRows({
    required List<({String peerId, ShareOffer offer})> rows,
    required String peerId,
    required ShareOffer offer,
  });

  /// Native-only: the web transport rejects a server-local [root].
  Future<ShareManifest> snapshotShare({
    required String shareId,
    required String root,
  });

  /// Native-only: the web transport rejects server-local [paths].
  Future<ShareManifest> addFilesToShare({
    required String shareId,
    required List<String> paths,
    bool allowSymlinks = false,
  });

  /// Web-only: attach an already-uploaded (content-addressed) blob to a share.
  /// Native clients use [addFilesToShare] with local paths instead.
  Future<ShareManifest> addUploadedFileToShare({
    required String shareId,
    required String fileId,
    required String path,
    String? mime,
  });

  /// Web-only: upload raw bytes to the node and return the content-addressed
  /// descriptor. Native clients never call this (they hand Rust a local path).
  Future<MobileAttachment> uploadBytes(Uint8List bytes, String name);

  Future<void> requestPeerShares(String peerId);

  Future<void> requestShareManifest({
    required String peerId,
    required String shareId,
  });

  /// Re-advertise a locally known share using Rust's canonical offer builder.
  /// Rust rebuilds the offer, so callers pass only ids and cannot leak the
  /// local unknown-owner marker onto the wire.
  Future<void> readvertiseShare({
    required String shareId,
    required String peerId,
  });

  Future<void> publishShareSnapshot({
    required String peerId,
    required PlatformInt64 baseRevision,
    required ShareManifest manifest,
  });

  // --- Pure UI helpers (executed in Rust on every transport) ---

  Future<String> formatTimeHhmm({required String dt});

  /// Web-only: read the persisted DB encryption mode.
  Future<String> getDbEncryptionMode();

  /// Web-only: persist a new DB encryption mode (applies on restart).
  Future<void> setDbEncryptionMode({required String mode, String? passphrase});

  /// Synchronous variant of [formatTimeHhmm] for hot render paths. The
  /// in-process transport always answers (its Rust call is sync); the remote
  /// transport returns its memoized Rust answer, or `null` on a cold miss —
  /// callers must then fall back to [formatTimeHhmm] (results are pure, so a
  /// memo hit can never diverge from Rust).
  String? formatTimeHhmmSync({required String dt});

  /// The gossipsub network topic shared by all frontends.
  Future<String> chatTopic();

  Future<String> peerDisplayNameOrShort(String peerId);

  /// Canonical name-origin classification (local > received > generated).
  Future<ui.NameOrigin> nameOrigin({
    String? localNickname,
    String? receivedNickname,
  });

  /// Synchronous variant of [nameOrigin] for render paths. The in-process
  /// transport answers from Rust sync; the remote transport returns a memoized
  /// Rust answer, or `null` on a cold miss. Callers must fall back to a local
  /// rule (or await [nameOrigin]) on `null`.
  ui.NameOrigin? nameOriginSync({
    String? localNickname,
    String? receivedNickname,
  });

  /// Canonical sender label for a message row or reply snapshot.
  Future<String> messageSenderLabel({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  });

  /// Synchronous variant of [messageSenderLabel] for render paths.
  String? messageSenderLabelSync({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  });

  /// Canonical quoted header for a reply snapshot (single-line, bounded).
  Future<String> quotedHeader({required ReplyRef reply});

  /// Synchronous variant of [quotedHeader] for render paths.
  String? quotedHeaderSync({required ReplyRef reply});

  /// Canonical local-edit marker label.
  Future<String> editedMarker();
  String? editedMarkerSync();

  /// Join log lines for clipboard/export. Returns null for an empty buffer.
  Future<String?> formatLogsForCopy({required List<String> logs});
  String? formatLogsForCopySync({required List<String> logs});

  /// Format one copied message block for the clipboard.
  Future<String> formatClipboardMessage({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
    required String content,
    required bool edited,
    required String timestamp,
    ReplyRef? reply,
    String? attachmentName,
    int? attachmentSize,
  });

  /// Synchronous variant of [formatClipboardMessage] for render paths.
  String? formatClipboardMessageSync({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
    required String content,
    required bool edited,
    required String timestamp,
    ReplyRef? reply,
    String? attachmentName,
    int? attachmentSize,
  });

  /// Freeze a chat row into the immutable reply snapshot sent on the wire.
  ///
  /// Rust owns the sender-label, attachment-chip and bounded-preview rules, so
  /// both transports call the same helper and a quote captured in the browser
  /// matches one captured in process.
  Future<ReplyRef?> replyDraft({
    String? msgId,
    String? senderNickname,
    String? peerId,
    required String content,
    MobileAttachment? attachment,
  });

  Future<bool> isAtBottom({
    required int scrollOffset,
    required int total,
    required int visible,
  });

  // --- Attachments ---

  /// Resolve an attachment blob for opening. The FFI transport returns the
  /// node's on-disk path (open with the system opener); the remote transport
  /// returns a download URL served by the node.
  Future<String> resolveAttachmentLocation(String fileId);
}

/// Fallback mirror of `src/fmt.rs::dht_mode_subtitle` for FRB-less/test use.
String dhtModeSubtitleFallback(String mode) {
  switch (mode.trim().toLowerCase()) {
    case 'off':
      return 'Off: disable DHT, relays and internet bootstrap. mDNS and direct dials still work. Applies immediately when the node is running.';
    case 'private':
      return 'Private: reserved for a private DHT swarm (custom announcements). Public IPFS bootstrap is not used. Applies immediately when the node is running.';
    case 'public':
    default:
      return 'Public: join the public IPFS DHT for peer routing so friends can find this peer by ID. Applies immediately when the node is running.';
  }
}

/// Fallback mirror of `src/fmt.rs::no_shares_yet_placeholder` for FRB-less/test use.
String noSharesYetFallback() => 'No shares yet.';

/// Fallback mirror of `src/fmt.rs::empty_shares_hint_neutral` for FRB-less/test use.
String emptySharesHintNeutralFallback({required bool hasDiscoveredOffers}) {
  if (hasDiscoveredOffers) {
    return 'Create a private share or accept a discovered offer.';
  }
  return 'Create a private share or wait for a peer to offer one.';
}

/// Fallback mirror of `src/fmt.rs::no_messages_yet_placeholder` for FRB-less/test use.
String noMessagesYetFallback() => 'No messages yet. Send one!';

/// Fallback mirror of `src/fmt.rs::service_not_running_placeholder` for FRB-less/test use.
String serviceNotRunningFallback() => 'Start the service to chat.';

/// Fallback mirror of `src/fmt.rs::offline_label` for FRB-less/test use.
String offlineFallback() => 'Offline';

/// Fallback mirror of `src/fmt.rs::no_dm_messages_placeholder` for FRB-less/test use.
String noDmMessagesFallback() => 'No messages with this peer.';

/// Fallback mirror of `src/fmt.rs::no_group_messages_placeholder` for FRB-less/test use.
String noGroupMessagesFallback() => 'No messages in this group yet.';

/// Fallback mirror of `src/fmt.rs::share_last_event_label` for FRB-less/test use.
String shareLastEventLabelFallback(String notice) => 'Last event: $notice';

/// Fallback mirror of `src/fmt.rs::no_share_manifest_placeholder` for FRB-less/test use.
String noShareManifestPlaceholderFallback() => 'No manifest yet.';

/// Fallback mirror of `src/fmt.rs::share_manifest_empty_placeholder` for FRB-less/test use.
String shareManifestEmptyPlaceholderFallback() => 'The manifest is empty.';

/// Fallback mirror of `src/fmt.rs::share_local_root_not_bound` for FRB-less/test use.
String shareLocalRootNotBoundFallback() => 'Not bound on this device';

/// Fallback mirror of `src/fmt.rs::share_local_root_label` for FRB-less/test use.
String shareLocalRootLabelFallback(String? localRoot) {
  if (localRoot == null) return shareLocalRootNotBoundFallback();
  return localRoot;
}

/// Fallback mirror of `src/fmt.rs::no_share_grants_placeholder` for FRB-less/test use.
String noShareGrantsPlaceholderFallback() => 'No explicit grants.';

/// Fallback mirror of `src/fmt.rs::share_public_write_label` for FRB-less/test use.
String sharePublicWriteLabelFallback({required bool publicWrite}) =>
    publicWrite ? 'yes' : 'no';

/// Fallback mirror of `src/shares.rs::kind_label` for FRB-less/test use.
String shareKindLabelFallback(String kind) {
  switch (kind.trim().toLowerCase()) {
    case 'public':
      return 'public';
    case 'private':
    default:
      return 'private';
  }
}

/// Fallback mirror of `src/shares.rs::mode_label` for FRB-less/test use.
String shareModeLabelFallback(String mode) {
  switch (mode.trim().toLowerCase()) {
    case 'readwrite':
      return 'readwrite';
    case 'readonly':
    default:
      return 'readonly';
  }
}

/// Fallback mirror of `src/shares.rs::is_share_owner` for FRB-less/test use.
bool isShareOwnerFallback({
  required String ownerUserId,
  required String? ownUserId,
}) {
  return ownUserId != null && ownUserId == ownerUserId;
}

/// Fallback mirror of `src/fmt.rs::share_list_meta` for FRB-less/test use.
String shareListMetaFallback({
  required String kind,
  required int revision,
  required bool hasLocalRoot,
}) {
  final meta = '${shareKindLabelFallback(kind)} · rev $revision';
  if (hasLocalRoot) return '$meta · bound';
  return meta;
}

/// Fallback mirror of `src/fmt.rs::empty_group_list_placeholder` for FRB-less/test use.
String emptyGroupListPlaceholderFallback() =>
    'No groups yet. Create or join one!';

/// Fallback mirror of `src/fmt.rs::no_friends_yet_placeholder` for FRB-less/test use.
String noFriendsYetFallback() => 'No friends yet.';

/// Fallback mirror of `src/fmt.rs::no_pending_friend_requests_placeholder` for FRB-less/test use.
String noPendingFriendRequestsFallback() => 'No pending friend requests.';

/// Fallback mirror of `src/fmt.rs::no_discovered_peers_placeholder` for FRB-less/test use.
String noDiscoveredPeersFallback() => 'No discovered peers.';

/// Fallback mirror of `files::is_image_attachment` for FRB-less/test use.
bool attachmentIsImageFallback({String? mime, required String name}) {
  if (mime != null) {
    final m = mime.trim().toLowerCase();
    return m.startsWith('image/') && m != 'image/svg+xml';
  }
  final ext = name.contains('.') ? name.split('.').last.toLowerCase() : '';
  return const {
    'png',
    'jpg',
    'jpeg',
    'gif',
    'webp',
    'bmp',
    'avif',
  }.contains(ext);
}

/// Fallback mirror of `src/fmt.rs::no_contacts_yet_placeholder` for FRB-less/test use.
String noContactsYetFallback() => 'No contacts yet.';

/// Fallback mirror of `src/fmt.rs::no_contacts_match_placeholder` for FRB-less/test use.
String noContactsMatchFallback() => 'No contacts match.';

/// Fallback mirror of `src/fmt.rs::friend_requests_section_label` for FRB-less/test use.
String friendRequestsSectionLabelFallback(int count) =>
    'Friend requests ($count)';

/// Fallback mirror of `src/fmt.rs::friends_section_label` for FRB-less/test use.
String friendsSectionLabelFallback(int count) => 'Friends ($count)';

/// Fallback mirror of `src/fmt.rs::discovered_peers_section_label` for FRB-less/test use.
String discoveredPeersSectionLabelFallback(int count) =>
    'Discovered peers ($count)';
