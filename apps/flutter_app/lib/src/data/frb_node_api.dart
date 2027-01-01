import 'dart:async';
import 'dart:typed_data';

// PlatformInt64Util is frb's int<->i64 adapter (int on IO, BigInt on web);
// it is internal-to-frb but the only portable converter the generated code
// exposes, hence the same ignore the generated files carry.
// ignore_for_file: invalid_use_of_internal_member

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show PlatformInt64, PlatformInt64Util;

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/connected.dart' show LastConnection;
import 'package:p2p_app_flutter/src/rust/api.dart' as bridge;
import 'package:p2p_app_flutter/src/rust/api/notices/friend.dart'
    as notices_friend;
import 'package:p2p_app_flutter/src/rust/api/notices/message.dart'
    as notices_message;
import 'package:p2p_app_flutter/src/rust/api/notices/share.dart'
    as notices_share;
import 'package:p2p_app_flutter/src/rust/api/node.dart' as api_node;
import 'package:p2p_app_flutter/src/rust/api/interop.dart' as api_interop;
import 'package:p2p_app_flutter/src/rust/direct_invite.dart'
    show DirectInviteAcceptResult, DirectInviteSummary;
import 'package:p2p_app_flutter/src/rust/location.dart' as location;
import 'package:p2p_app_flutter/src/rust/location.dart' show LocationRecipient;
import 'package:p2p_app_flutter/src/rust/location/track.dart'
    show LocationTrackPoint, LocationTrackPointRow;
import 'package:p2p_app_flutter/src/rust/frb_generated.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart' as ui;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' as mobile;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart' as node;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag.dart';
import 'package:p2p_app_flutter/src/rust/net_diag/quality.dart'
    show PeerQuality;
import 'package:p2p_app_flutter/src/rust/notifications.dart';
import 'package:p2p_app_flutter/src/rust/reactions.dart';
import 'package:p2p_app_flutter/src/rust/network_config.dart';
import 'package:p2p_app_flutter/src/rust/theme.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/rust/settings.dart' show LocationDefaults;
import 'package:p2p_app_flutter/src/rust/shares.dart' as shares;

/// In-process [NodeApi]: delegates to the generated flutter_rust_bridge
/// bindings (the historical mobile behavior). This is the default transport
/// on non-web builds; the web build swaps in `HttpNodeApi` in `main()`.
class FrbNodeApi implements NodeApi {
  Timer? _pollTimer;

  @override
  bool get isRemoteTransport => false;

  // ── Node lifecycle ────────────────────────────────────────────────────────

  @override
  Future<MobileInitStatus> initMobileDatabase({required String dbPath}) =>
      bridge.initMobileDatabase(dbPath: dbPath);

  @override
  Future<MobilePeerStatus> getMobilePeerStatus() =>
      bridge.getMobilePeerStatus();

  @override
  Future<NetworkDetails> getNetworkDetails() => bridge.getNetworkDetails();

  @override
  Future<int> getDhtRoutingCacheCount() => bridge.getDhtRoutingCacheCount();

  @override
  Future<LastConnection?> getLastConnection() => bridge.getLastConnection();

  @override
  Future<PeerQuality> getPeerQuality(String peerId) =>
      bridge.getPeerQuality(peerId: peerId);

  @override
  Future<String> startNode({required String dbPath}) =>
      bridge.startNode(dbPath: dbPath);

  @override
  Future<String> startNodeAuto() => bridge.startNodeAuto();

  @override
  Future<void> stopNode() => bridge.stopNode();

  // ── Event pump ────────────────────────────────────────────────────────────

  @override
  void startEventPump(void Function(SwarmEventJson event) onEvent) {
    stopEventPump();
    _pollTimer = Timer.periodic(const Duration(milliseconds: 200), (_) async {
      try {
        // Drain the queue each tick: same batch bound as the web server's
        // poller so a busy node cannot starve the UI loop.
        for (var i = 0; i < 100; i++) {
          final event = await bridge.pollEvent();
          if (event == null) break;
          onEvent(event);
        }
      } catch (_) {
        // Rust call failure mid-tick: keep the timer alive for the next one.
      }
    });
  }

  @override
  void stopEventPump() {
    _pollTimer?.cancel();
    _pollTimer = null;
  }

  // ── Logs ──────────────────────────────────────────────────────────────────

  @override
  Future<List<String>> getLogs() => bridge.getLogs();

  @override
  Future<void> clearLogs() => bridge.clearLogs();

  // ── Messages ──────────────────────────────────────────────────────────────

  @override
  Future<List<ChatMessage>> loadBroadcastMessages({required int limit}) =>
      bridge.loadBroadcastMessages(limit: PlatformInt64Util.from(limit));

  @override
  Future<int> getBroadcastUnreadCount() => bridge.getBroadcastUnreadCount();

  @override
  Future<void> markBroadcastViewed() => bridge.markBroadcastViewed();

  @override
  Future<List<ChatMessage>> loadDmMessages({
    required String peerId,
    required int limit,
  }) => bridge.loadDmMessages(
    peerId: peerId,
    limit: PlatformInt64Util.from(limit),
  );

  @override
  Future<List<ChatSearchResult>> searchChatMessages({
    String? peerId,
    String? groupId,
    required String query,
    int limit = 100,
  }) => bridge.searchChatMessages(
    peerId: peerId,
    groupId: groupId,
    query: query,
    limit: PlatformInt64Util.from(limit),
  );

  @override
  Future<String> exportChatTranscript({
    String? peerId,
    String? groupId,
    int limit = 1000,
  }) => Future.value(
    bridge.exportChatTranscript(
      peerId: peerId,
      groupId: groupId,
      limit: PlatformInt64Util.from(limit),
    ),
  );

  @override
  Future<void> deleteMessage({required int messageId, required bool isGroup}) =>
      bridge.deleteMessage(messageId: messageId, isGroup: isGroup);

  @override
  Future<void> editMessage({
    required int messageId,
    required bool isGroup,
    required String content,
  }) => bridge.editMessage(
    messageId: messageId,
    isGroup: isGroup,
    content: content,
  );

  @override
  Future<void> sendTyping({required String peerId, required bool isTyping}) =>
      bridge.sendTyping(peerId: peerId, isTyping: isTyping);

  @override
  Future<List<ReactionSummary>> toggleReaction({
    required String msgId,
    required String emoji,
  }) => bridge.toggleReaction(msgId: msgId, emoji: emoji);

  @override
  Future<List<ReactionSummary>> getReactions({required String msgId}) =>
      bridge.getReactions(msgId: msgId);

  @override
  Future<bool> validateEmoji({required String emoji}) =>
      bridge.validateEmoji(emoji: emoji);

  @override
  Future<List<String>> quickReactions() => bridge.quickReactions();

  @override
  Future<ChatMessage> saveOutgoingBroadcast({
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) {
    _rejectBytesOnlyAttachments(attachmentBytes);
    return bridge.saveOutgoingBroadcast(
      content: content,
      attachmentPath: attachmentPath,
      replyTo: replyTo,
    );
  }

  @override
  Future<ChatMessage> saveOutgoingDm({
    required String peerId,
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) {
    _rejectBytesOnlyAttachments(attachmentBytes);
    return bridge.saveOutgoingDm(
      peerId: peerId,
      content: content,
      attachmentPath: attachmentPath,
      replyTo: replyTo,
    );
  }

  @override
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
  }) => bridge.saveIncomingMessage(
    params: bridge.SaveIncomingMessageParams(
      content: content,
      peerId: peerId,
      isDirect: isDirect,
      nickname: nickname,
      latency: latency,
      msgId: msgId,
      replyTo: replyTo,
      attachment: attachment,
      encrypted: encrypted,
    ),
  );

  @override
  Future<void> dialPeer({required String address}) =>
      bridge.dialPeer(address: address);

  @override
  Future<void> lookupPeer({required String peerId}) =>
      bridge.lookupPeer(peerId: peerId);

  @override
  Future<List<String>> directInviteCandidates() =>
      bridge.directInviteCandidates();

  @override
  Future<DirectInviteSummary> generateDirectInvite({
    required List<String> addresses,
    required int validitySecs,
  }) => bridge.generateDirectInvite(
    addresses: addresses,
    validitySecs: BigInt.from(validitySecs),
  );

  @override
  Future<DirectInviteAcceptResult> acceptDirectInvite({
    required String invite,
  }) => bridge.acceptDirectInvite(invite: invite);

  @override
  Future<void> sendFriendRequest({required String peerId}) =>
      bridge.sendFriendRequest(peerId: peerId);

  @override
  Future<void> respondFriendRequest({
    required String requestId,
    required String responder,
    required bool accepted,
  }) => bridge.respondFriendRequest(
    requestId: requestId,
    responder: responder,
    accepted: accepted,
  );

  // ── Persisted network configuration ──────────────────────────────────────

  @override
  Future<List<NetworkPeer>> listNetworkPeers() => bridge.listNetworkPeers();

  @override
  Future<NetworkPeer> addNetworkPeer({
    required String kind,
    required String multiaddr,
  }) => bridge.addNetworkPeer(kind: kind, multiaddr: multiaddr);

  @override
  Future<bool> removeNetworkPeer({required int id}) =>
      bridge.removeNetworkPeer(id: id);

  @override
  Future<bool> getLanOnly() => bridge.getLanOnly();

  @override
  Future<void> setLanOnly({required bool enabled}) =>
      bridge.setLanOnly(enabled: enabled);
  @override
  Future<bool> getReadReceipts() => bridge.getReadReceipts();

  @override
  Future<void> setReadReceipts({required bool enabled}) =>
      bridge.setReadReceipts(enabled: enabled);

  @override
  Future<bool> markDmSeen({required String peerId, required String msgId}) =>
      bridge.markDmSeen(peerId: peerId, msgId: msgId);

  @override
  Future<List<String>> dmSeenMessageIds({required List<String> msgIds}) =>
      Future.value(bridge.dmSeenMessageIds(msgIds: msgIds));

  @override
  Future<bool> markGroupSeen({
    required String groupId,
    required String msgId,
  }) => bridge.markGroupSeen(groupId: groupId, msgId: msgId);

  @override
  bool attachmentIsImageSync({String? mime, required String name}) =>
      bridge.attachmentIsImage(mime: mime, name: name);

  @override
  Future<String> dhtModeLabel({required String mode}) async =>
      api_node.dhtModeLabel(mode: mode);

  @override
  String? dhtModeLabelSync({required String mode}) =>
      api_node.dhtModeLabel(mode: mode);

  @override
  Future<String> dhtModeSubtitle({required String mode}) async =>
      api_node.dhtModeSubtitle(mode: mode);

  @override
  String? dhtModeSubtitleSync({required String mode}) =>
      api_node.dhtModeSubtitle(mode: mode);

  @override
  Future<String> getDhtMode() => bridge.getDhtMode();

  @override
  Future<String?> getToxPublicKey() => api_interop.getToxPublicKey();

  @override
  Future<void> setDhtMode({required String mode}) =>
      bridge.setDhtMode(mode: mode);

  @override
  Future<String> getPublicDhtChoice() => bridge.getPublicDhtChoice();

  @override
  Future<void> setPublicDhtEnabled({required bool enabled}) =>
      bridge.setPublicDhtEnabled(enabled: enabled);

  @override
  Future<List<String>> getPublicDhtAddresses() =>
      bridge.getPublicDhtAddresses();

  @override
  Future<void> setPublicDhtAddresses({required List<String> addresses}) =>
      bridge.setPublicDhtAddresses(addresses: addresses);

  @override
  Future<AppTheme> getTheme() => bridge.getTheme();

  @override
  Future<void> setTheme({required bool dark, required String accentName}) =>
      bridge.setTheme(dark: dark, accentName: accentName);

  @override
  Future<NotificationSettings> getNotificationSettings() =>
      bridge.getNotificationSettings();

  @override
  Future<void> setNotificationSettings({
    required bool sound,
    required bool desktop,
  }) => bridge.setNotificationSettings(sound: sound, desktop: desktop);

  // ── Peer blocklist / mute (US-054) ───────────────────────────────────────

  @override
  Future<bool> isPeerBlocked({required String peerId}) =>
      bridge.isPeerBlocked(peerId: peerId);

  @override
  Future<bool> blockPeer({required String peerId}) =>
      bridge.blockPeer(peerId: peerId);

  @override
  Future<bool> unblockPeer({required String peerId}) =>
      bridge.unblockPeer(peerId: peerId);

  @override
  Future<List<String>> listBlockedPeers() => bridge.listBlockedPeers();

  // ── Groups ────────────────────────────────────────────────────────────────

  @override
  Future<MobileGroup> createGroup({required String name}) =>
      bridge.createGroup(name: name);

  @override
  Future<List<MobileGroup>> listGroups() => bridge.listGroups();

  @override
  Future<List<MobileGroupMessage>> loadGroupMessages({
    required String groupId,
    required int limit,
  }) => bridge.loadGroupMessages(
    groupId: groupId,
    limit: PlatformInt64Util.from(limit),
  );

  @override
  Future<MobileGroupMessage> saveOutgoingGroup({
    required String groupId,
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) {
    _rejectBytesOnlyAttachments(attachmentBytes);
    return bridge.saveOutgoingGroup(
      groupId: groupId,
      content: content,
      attachmentPath: attachmentPath,
      replyTo: replyTo,
    );
  }

  @override
  Future<MobileGroup> acceptGroupInvite({required String groupId}) =>
      bridge.acceptGroupInvite(groupId: groupId);

  @override
  Future<void> deleteGroup({required String groupId}) =>
      bridge.deleteGroup(groupId: groupId);

  // ── Nickname / self ───────────────────────────────────────────────────────

  @override
  Future<void> setSelfNickname({required String nickname}) =>
      bridge.setSelfNickname(nickname: nickname);

  @override
  Future<void> setPeerLocalNickname({
    required String peerId,
    required String nickname,
  }) => bridge.setPeerLocalNickname(peerId: peerId, nickname: nickname);

  @override
  Future<void> setContactNickname({
    required String contactUserId,
    String? nickname,
  }) => bridge.setContactNickname(
    contactUserId: contactUserId,
    nickname: nickname,
  );

  @override
  Future<bool> validateNickname({required String nickname}) =>
      bridge.validateNickname(nickname: nickname);

  @override
  Future<String> networkSizeLabel({required int peerCount}) =>
      bridge.networkSizeLabel(peerCount: PlatformInt64Util.from(peerCount));

  @override
  Future<String> groupCreateFailedNotice({required String error}) =>
      bridge.groupCreateFailedNotice(err: error);

  @override
  Future<String> groupJoinedNotice({required String displayName}) =>
      bridge.groupJoinedNotice(displayName: displayName);

  @override
  Future<String> groupInviteFailedNotice({required String error}) =>
      bridge.groupInviteFailedNotice(err: error);

  @override
  Future<String> directInviteGenerateFailedNotice({required String error}) =>
      notices_friend.directInviteGenerateFailedNotice(error: error);

  @override
  Future<String> directInviteCopiedNotice() =>
      notices_friend.directInviteCopiedNotice();

  @override
  Future<String> directInviteNotAcceptedNotice({required String error}) =>
      notices_friend.directInviteNotAcceptedNotice(error: error);

  @override
  Future<String> locationTrackLoadFailedNotice({
    required String peerId,
    required String error,
  }) => bridge.locationTrackLoadFailedNotice(peerId: peerId, error: error);

  @override
  Future<String> locationTrackExportFailedNotice({required String error}) =>
      bridge.locationTrackExportFailedNotice(error: error);

  @override
  Future<String> settingsNotificationNotSavedNotice({required String error}) =>
      bridge.settingsNotificationNotSavedNotice(error: error);

  @override
  Future<String> settingsDhtModeNotSavedNotice({required String error}) =>
      bridge.settingsDhtModeNotSavedNotice(error: error);

  @override
  Future<String> settingsDhtAddressesNotSavedNotice({required String error}) =>
      bridge.settingsDhtAddressesNotSavedNotice(error: error);

  @override
  Future<String> settingsThemeNotSavedNotice({required String error}) =>
      bridge.settingsThemeNotSavedNotice(error: error);

  @override
  Future<String> networkPeerSavedNotice() => bridge.networkPeerSavedNotice();

  @override
  Future<String> networkPeerNotSavedNotice({required String error}) =>
      bridge.networkPeerNotSavedNotice(error: error);

  @override
  Future<String> networkPeerNotRemovedNotice({required String error}) =>
      bridge.networkPeerNotRemovedNotice(error: error);

  @override
  Future<String> dialingPeerNotice({required String address}) =>
      bridge.dialingPeerNotice(address: address);

  @override
  Future<String> dialPeerFailedNotice({
    required String address,
    required String error,
  }) => bridge.dialPeerFailedNotice(address: address, error: error);

  @override
  Future<String> peerLookupStartedNotice({required String peerId}) =>
      notices_friend.peerLookupStartedNotice(peerId: peerId);

  @override
  Future<String> peerLookupFailedNotice({required String error}) =>
      notices_friend.peerLookupFailedNotice(error: error);

  @override
  Future<String> enterPeerIdToLookupNotice() =>
      notices_friend.enterPeerIdToLookupNotice();

  @override
  Future<String> locationSettingsLoadFailedNotice({required String error}) =>
      bridge.locationSettingsLoadFailedNotice(error: error);

  @override
  Future<String> locationShareFailedNotice({required String error}) =>
      bridge.locationShareFailedNotice(error: error);

  @override
  Future<String> locationShareStopFailedNotice({required String error}) =>
      bridge.locationShareStopFailedNotice(error: error);

  @override
  Future<String> friendRequestSentNotice({required String peerId}) =>
      notices_friend.friendRequestSentNotice(peerId: peerId);

  @override
  Future<String> friendRequestSendFailedNotice({required String error}) =>
      notices_friend.friendRequestSendFailedNotice(error: error);

  @override
  Future<String> groupLeftNotice({required String displayName}) =>
      bridge.groupLeftNotice(displayName: displayName);

  @override
  Future<String> groupLeaveFailedNotice({required String error}) =>
      bridge.groupLeaveFailedNotice(err: error);

  @override
  Future<String> messageBodyEmptyNotice() =>
      notices_message.messageBodyEmptyNotice();

  @override
  Future<String> noMessagesYetPlaceholder() async =>
      notices_message.noMessagesYetPlaceholder();

  @override
  String? noMessagesYetPlaceholderSync() =>
      notices_message.noMessagesYetPlaceholder();

  @override
  Future<String> serviceNotRunningPlaceholder() async =>
      bridge.serviceNotRunningPlaceholder();

  @override
  String? serviceNotRunningPlaceholderSync() =>
      bridge.serviceNotRunningPlaceholder();

  @override
  Future<String> offlineLabel() async => bridge.offlineLabel();

  @override
  String? offlineLabelSync() => bridge.offlineLabel();

  @override
  Future<String> noSharesYetPlaceholder() async =>
      bridge.noSharesYetPlaceholder();

  @override
  String? noSharesYetPlaceholderSync() => bridge.noSharesYetPlaceholder();

  @override
  Future<String> emptyGroupListPlaceholder() async =>
      bridge.emptyGroupListPlaceholder();

  @override
  String? emptyGroupListPlaceholderSync() => bridge.emptyGroupListPlaceholder();

  @override
  Future<String> noContactsYetPlaceholder() async =>
      bridge.noContactsYetPlaceholder();

  @override
  String? noContactsYetPlaceholderSync() => bridge.noContactsYetPlaceholder();

  @override
  Future<String> noContactsMatchPlaceholder() async =>
      bridge.noContactsMatchPlaceholder();

  @override
  String? noContactsMatchPlaceholderSync() =>
      bridge.noContactsMatchPlaceholder();

  @override
  Future<String> noFriendsYetPlaceholder() async =>
      notices_friend.noFriendsYetPlaceholder();

  @override
  String? noFriendsYetPlaceholderSync() =>
      notices_friend.noFriendsYetPlaceholder();

  @override
  Future<String> noPendingFriendRequestsPlaceholder() async =>
      notices_friend.noPendingFriendRequestsPlaceholder();

  @override
  String? noPendingFriendRequestsPlaceholderSync() =>
      notices_friend.noPendingFriendRequestsPlaceholder();

  @override
  Future<String> noDiscoveredPeersPlaceholder() async =>
      notices_friend.noDiscoveredPeersPlaceholder();

  @override
  String? noDiscoveredPeersPlaceholderSync() =>
      notices_friend.noDiscoveredPeersPlaceholder();

  @override
  Future<String> contactsEmptyPlaceholder({required bool searchActive}) async =>
      notices_friend.contactsEmptyPlaceholder(searchActive: searchActive);

  @override
  String? contactsEmptyPlaceholderSync({required bool searchActive}) =>
      notices_friend.contactsEmptyPlaceholder(searchActive: searchActive);

  @override
  Future<String> noShareManifestPlaceholder() async =>
      bridge.noShareManifestPlaceholder();

  @override
  String? noShareManifestPlaceholderSync() =>
      bridge.noShareManifestPlaceholder();

  @override
  Future<String> shareManifestEmptyPlaceholder() async =>
      notices_share.shareManifestEmptyPlaceholder();

  @override
  String? shareManifestEmptyPlaceholderSync() =>
      notices_share.shareManifestEmptyPlaceholder();

  @override
  Future<String> noShareGrantsPlaceholder() async =>
      bridge.noShareGrantsPlaceholder();

  @override
  String? noShareGrantsPlaceholderSync() => bridge.noShareGrantsPlaceholder();

  @override
  Future<String> shareNetworkNoPeersPlaceholder() =>
      notices_share.shareNetworkNoPeersPlaceholder();

  @override
  Future<String> shareDiscoveryNoPeersPlaceholder() =>
      notices_share.shareDiscoveryNoPeersPlaceholder();

  @override
  Future<String> shareDiscoveryNoOffersPlaceholder() =>
      notices_share.shareDiscoveryNoOffersPlaceholder();

  @override
  Future<String> shareLocalRootNotBound() =>
      notices_share.shareLocalRootNotBound();

  @override
  Future<String> emptySharesHintNeutral({
    required bool hasDiscoveredOffers,
  }) async =>
      bridge.emptySharesHintNeutral(hasDiscoveredOffers: hasDiscoveredOffers);

  @override
  String? emptySharesHintNeutralSync({required bool hasDiscoveredOffers}) =>
      bridge.emptySharesHintNeutral(hasDiscoveredOffers: hasDiscoveredOffers);

  @override
  Future<String> shareLastEventLabel({required String notice}) async =>
      notices_share.shareLastEventLabel(notice: notice);

  @override
  String? shareLastEventLabelSync({required String notice}) =>
      notices_share.shareLastEventLabel(notice: notice);

  @override
  Future<String> noDmMessagesPlaceholder() async =>
      bridge.noDmMessagesPlaceholder();

  @override
  String? noDmMessagesPlaceholderSync() => bridge.noDmMessagesPlaceholder();

  @override
  Future<String> noGroupMessagesPlaceholder() async =>
      bridge.noGroupMessagesPlaceholder();

  @override
  String? noGroupMessagesPlaceholderSync() =>
      bridge.noGroupMessagesPlaceholder();

  @override
  Future<String?> unreadCountLabel({required int count}) =>
      bridge.unreadCountLabel(count: count);

  @override
  Future<String> messagesCopiedNotice({required int count}) =>
      bridge.messagesCopiedNotice(count: count);

  @override
  Future<String> logsEmptyNotice() => bridge.logsEmptyNotice();

  @override
  Future<String> logsNothingToCopyNotice() => bridge.logsNothingToCopyNotice();

  @override
  Future<String> logsCopiedNotice() => bridge.logsCopiedNotice();

  @override
  Future<String> logsCopyFailedNotice() => bridge.logsCopyFailedNotice();

  @override
  Future<String> logsClearFailedNotice() => bridge.logsClearFailedNotice();

  @override
  Future<String> messagesCopyFailedNotice() =>
      bridge.messagesCopyFailedNotice();

  @override
  Future<String> dmSendFailedNotice({required String error}) =>
      notices_message.dmSendFailedNotice(err: error);

  @override
  Future<String> groupSendFailedNotice({required String error}) =>
      bridge.groupSendFailedNotice(err: error);

  @override
  Future<String> groupAttachmentSendFailedNotice({required String error}) =>
      bridge.groupAttachmentSendFailedNotice(err: error);

  @override
  Future<String> dmAttachmentSendFailedNotice({required String error}) =>
      notices_message.dmAttachmentSendFailedNotice(err: error);

  @override
  Future<String> broadcastSendFailedNotice({required String error}) =>
      notices_message.broadcastSendFailedNotice(err: error);

  @override
  Future<String> broadcastAttachmentSendFailedNotice({required String error}) =>
      notices_message.broadcastAttachmentSendFailedNotice(err: error);

  @override
  Future<String> callStartFailedNotice({required String error}) =>
      bridge.callStartFailedNotice(err: error);

  @override
  Future<String> deviceIntroSendFailedNotice({required String error}) =>
      notices_friend.deviceIntroSendFailedNotice(err: error);

  @override
  Future<String> deviceIntroSentNotice({required String label}) =>
      notices_friend.deviceIntroSentNotice(label: label);

  @override
  Future<String> messageEditFailedNotice({required String error}) =>
      notices_message.messageEditFailedNotice(err: error);

  @override
  Future<String> messageDeleteFailedNotice({required String error}) =>
      notices_message.messageDeleteFailedNotice(err: error);

  @override
  Future<String> messageDeleteSummaryNotice({
    required int deleted,
    required int failed,
  }) => notices_message.messageDeleteSummaryNotice(
    deleted: deleted,
    failed: failed,
  );

  @override
  Future<String> deleteMessageConfirmTitle({required int count}) async =>
      notices_message.deleteMessageConfirmTitle(count: count);

  @override
  Future<String> deleteMessageConfirmBody() async =>
      notices_message.deleteMessageConfirmBody();

  @override
  Future<String> deleteMessageConfirmButton() async =>
      notices_message.deleteMessageConfirmButton();

  @override
  Future<String> deleteMessageCancelButton() async =>
      notices_message.deleteMessageCancelButton();

  @override
  Future<String> shareDeleteConfirmTitle({required String name}) async =>
      notices_share.shareDeleteConfirmTitle(name: name);

  @override
  Future<String> shareDeleteConfirmBody() async =>
      notices_share.shareDeleteConfirmBody();

  @override
  Future<String> groupLeaveConfirmTitle({required String displayName}) async =>
      bridge.groupLeaveConfirmTitle(displayName: displayName);

  @override
  Future<String> groupLeaveConfirmBody() async =>
      bridge.groupLeaveConfirmBody();

  @override
  Future<String> groupLeaveConfirmButton() async =>
      bridge.groupLeaveConfirmButton();

  @override
  Future<String> groupLeaveMenuLabel() async => bridge.groupLeaveMenuLabel();

  @override
  Future<String> friendRequestsSectionLabel({required int count}) async =>
      notices_friend.friendRequestsSectionLabel(count: count);

  @override
  String? friendRequestsSectionLabelSync({required int count}) =>
      notices_friend.friendRequestsSectionLabel(count: count);

  @override
  Future<String> friendsSectionLabel({required int count}) async =>
      notices_friend.friendsSectionLabel(count: count);

  @override
  String? friendsSectionLabelSync({required int count}) =>
      notices_friend.friendsSectionLabel(count: count);

  @override
  Future<String> discoveredPeersSectionLabel({required int count}) async =>
      notices_friend.discoveredPeersSectionLabel(count: count);

  @override
  String? discoveredPeersSectionLabelSync({required int count}) =>
      notices_friend.discoveredPeersSectionLabel(count: count);

  @override
  Future<String> shareDeleteFailedNotice({required String error}) =>
      notices_share.shareDeleteFailedNotice(err: error);

  @override
  Future<String> shareDeletedNotice({required String name}) =>
      notices_share.shareDeletedNotice(name: name);

  @override
  Future<String> shareCreateFailedNotice({required String error}) =>
      notices_share.shareCreateFailedNotice(err: error);

  @override
  Future<String> shareCreatedNotice({required String name}) =>
      notices_share.shareCreatedNotice(name: name);

  @override
  Future<String> shareBindFolderFailedNotice({required String error}) =>
      notices_share.shareBindFolderFailedNotice(err: error);

  @override
  Future<String> shareClearFolderFailedNotice({required String error}) =>
      notices_share.shareClearFolderFailedNotice(err: error);

  @override
  Future<String> shareSnapshotFailedNotice({required String error}) =>
      notices_share.shareSnapshotFailedNotice(err: error);

  @override
  Future<String> shareAddFilesFailedNotice({required String error}) =>
      notices_share.shareAddFilesFailedNotice(err: error);

  @override
  Future<String> shareBindFolderRequiredNotice() =>
      notices_share.shareBindFolderRequiredNotice();

  @override
  Future<String> shareUploadNoBytesNotice() =>
      notices_share.shareUploadNoBytesNotice();

  @override
  Future<String> sharePickFolderFailedNotice({required String error}) =>
      notices_share.sharePickFolderFailedNotice(err: error);

  @override
  Future<String> sharePickFilesFailedNotice({required String error}) =>
      notices_share.sharePickFilesFailedNotice(err: error);

  @override
  Future<String> shareUploadFileFailedNotice({required String error}) =>
      notices_share.shareUploadFileFailedNotice(err: error);

  @override
  Future<String> sharePublishFailedNotice({required String error}) =>
      notices_share.sharePublishFailedNotice(err: error);

  @override
  Future<String> shareInitialRevisionNoPreviousNotice() =>
      notices_share.shareInitialRevisionNoPreviousNotice();

  @override
  Future<String> shareManifestRefreshRequiredNotice() =>
      notices_share.shareManifestRefreshRequiredNotice();

  @override
  Future<String> sharePublishPeerRequiredNotice() =>
      notices_share.sharePublishPeerRequiredNotice();

  @override
  Future<String> shareRenamePeerRequiredNotice() =>
      notices_share.shareRenamePeerRequiredNotice();

  @override
  Future<String> shareManifestStaleForPublishNotice({
    required String shareId,
  }) => notices_share.shareManifestStaleForPublishNotice(shareId: shareId);

  @override
  Future<String> shareManifestEmptyNotice() =>
      notices_share.shareManifestEmptyNotice();

  @override
  Future<String> shareRevisionSubmittedNotice({required int revision}) =>
      notices_share.shareRevisionSubmittedNotice(
        revision: BigInt.from(revision),
      );

  @override
  Future<String> sharePublishSelectFilesHint() =>
      notices_share.sharePublishSelectFilesHint();

  @override
  Future<String> shareVisibilityNotice({
    required String kind,
    required bool publicWrite,
  }) =>
      notices_share.shareVisibilityNotice(kind: kind, publicWrite: publicWrite);

  @override
  Future<String> shareRenameSubmittedNotice({
    required String oldPath,
    required String newPath,
    required String peerId,
  }) => notices_share.shareRenameSubmittedNotice(
    oldPath: oldPath,
    newPath: newPath,
    peerId: peerId,
  );

  @override
  Future<String> shareSnapshotSubmittedNotice({
    required int revision,
    required String peerId,
  }) => notices_share.shareSnapshotSubmittedNotice(
    revision: BigInt.from(revision),
    peerId: peerId,
  );

  @override
  Future<String> shareDeletionSubmittedNotice({
    required int count,
    required String peerId,
  }) => notices_share.shareDeletionSubmittedNotice(
    count: BigInt.from(count),
    peerId: peerId,
  );

  @override
  Future<String> shareManifestRequestedNotice({required String peerId}) =>
      notices_share.shareManifestRequestedNotice(peerId: peerId);

  @override
  Future<String> shareManifestRequestFailedNotice({required String error}) =>
      notices_share.shareManifestRequestFailedNotice(error: error);

  @override
  Future<String> shareReadvertisedNotice({required String peerId}) =>
      notices_share.shareReadvertisedNotice(peerId: peerId);

  @override
  Future<String> shareReadvertiseFailedNotice({required String error}) =>
      notices_share.shareReadvertiseFailedNotice(error: error);

  @override
  Future<String> shareOfferBuildFailedNotice({required String error}) =>
      notices_share.shareOfferBuildFailedNotice(error: error);

  @override
  Future<String> shareDiscoveryRequestedNotice({required String peerId}) =>
      notices_share.shareDiscoveryRequestedNotice(peerId: peerId);

  @override
  Future<String> shareDiscoveryRequestFailedNotice({required String error}) =>
      notices_share.shareDiscoveryRequestFailedNotice(error: error);

  @override
  Future<String> shareDiscoveredAddedNotice({
    required String name,
    required String peerId,
  }) => notices_share.shareDiscoveredAddedNotice(name: name, peerId: peerId);

  @override
  Future<String> shareDiscoveredAddFailedNotice({required String error}) =>
      notices_share.shareDiscoveredAddFailedNotice(error: error);

  @override
  Future<String> shareVisibilityChangeFailedNotice({required String error}) =>
      notices_share.shareVisibilityChangeFailedNotice(error: error);

  @override
  Future<String> shareGrantSetFailedNotice({required String error}) =>
      notices_share.shareGrantSetFailedNotice(error: error);

  @override
  Future<String> shareGrantRevokeFailedNotice({
    required String userId,
    required String error,
  }) =>
      notices_share.shareGrantRevokeFailedNotice(userId: userId, error: error);

  @override
  Future<String> buildLocationMessage({
    required location.LocationShareInput input,
  }) => RustLib.instance.api.crateApiLocationBuildLocationMessage(input: input);

  @override
  Future<bool> locationSessionActive({
    required double startedAt,
    required String mode,
    int? durationSecs,
    required double now,
  }) => RustLib.instance.api.crateApiLocationLocationSessionActive(
    startedAt: startedAt,
    mode: mode,
    durationSecs: durationSecs,
    now: now,
  );

  @override
  Future<bool> locationSendDue({
    double? lastSentAt,
    required double now,
    required int intervalSecs,
  }) => RustLib.instance.api.crateApiLocationLocationSendDue(
    lastSentAt: lastSentAt,
    now: now,
    intervalSecs: intervalSecs,
  );

  @override
  Future<String?> locationMessageUrl({required String content}) =>
      RustLib.instance.api.crateApiLocationLocationMessageUrl(content: content);

  @override
  Future<bool> locationQueryDue({
    double? lastQueryAt,
    required double now,
    required int intervalSecs,
  }) => RustLib.instance.api.crateApiLocationLocationQueryDue(
    lastQueryAt: lastQueryAt,
    now: now,
    intervalSecs: intervalSecs,
  );

  @override
  Future<LocationDefaults> getLocationDefaults() =>
      RustLib.instance.api.crateApiLocationGetLocationDefaults();

  @override
  Future<void> setLocationDefaults({required LocationDefaults input}) =>
      RustLib.instance.api.crateApiLocationSetLocationDefaults(input: input);

  @override
  Future<List<LocationTrackPoint>> loadLocationTrack({
    required String peerId,
    String? fromText,
    String? toText,
  }) => RustLib.instance.api.crateApiLocationLoadLocationTrack(
    peerId: peerId,
    fromText: fromText,
    toText: toText,
  );

  @override
  Future<String> locationGpx({
    required List<LocationTrackPoint> points,
    required String deviceLabel,
  }) => RustLib.instance.api.crateApiLocationLocationGpx(
    points: points,
    deviceLabel: deviceLabel,
  );

  @override
  Future<String?> locationTrackUrl({
    required List<LocationTrackPoint> points,
  }) => RustLib.instance.api.crateApiLocationLocationTrackUrl(points: points);

  @override
  Future<List<LocationTrackPointRow>> locationTrackPointRows({
    required List<LocationTrackPoint> points,
  }) => RustLib.instance.api.crateApiLocationLocationTrackPointRows(
    points: points,
  );

  @override
  Future<List<LocationRecipient>> listLocationRecipients() =>
      RustLib.instance.api.crateApiLocationListLocationRecipients();

  @override
  Future<List<String>> sendLocationToDevices({
    required List<String> selectedPeerIds,
    required bool allDevices,
    required String body,
  }) => RustLib.instance.api.crateApiLocationSendLocationToDevices(
    selectedPeerIds: selectedPeerIds,
    allDevices: allDevices,
    body: body,
  );

  // ── Identity / device binding ─────────────────────────────────────────────

  @override
  Future<String?> getMyUserId() => bridge.getMyUserId();

  @override
  Future<List<MobileDeviceInfo>> getUserDevices({required String userId}) =>
      bridge.getUserDevices(userId: userId);

  @override
  Future<void> sendDeviceBindingIntro({required String peerId}) =>
      bridge.sendDeviceBindingIntro(peerId: peerId);

  @override
  Future<void> acceptDeviceBinding({
    required String peerId,
    required Uint8List devicePubkey,
  }) => bridge.acceptDeviceBinding(peerId: peerId, devicePubkey: devicePubkey);

  // ── Peers + contacts ──────────────────────────────────────────────────────

  @override
  Future<List<PeerWithStats>> getPeersWithStats() async =>
      mobile.getPeersWithStats();

  @override
  Future<List<MobileContactRow>> getContactsWithStats() =>
      bridge.getContactsWithStats();

  @override
  Future<List<ContactSortInput>> sortContacts({
    required List<ContactSortInput> contacts,
    required int sortColumn,
    required bool ascending,
  }) async => mobile.sortContacts(
    contacts: contacts,
    sortColumn: sortColumn,
    ascending: ascending,
  );

  @override
  Future<List<String>> canonicalPeerIds({
    required List<String> peerIds,
  }) async => mobile.canonicalPeerIds(peerIds: peerIds);

  @override
  Future<String?> selectConnectedPeer({
    required List<String> peerIds,
    String? preferred,
  }) async =>
      mobile.selectConnectedPeer(peerIds: peerIds, preferred: preferred);

  @override
  Future<List<ContactFilterInput>> filterContacts({
    required List<ContactFilterInput> contacts,
    required String query,
  }) async => mobile.filterContacts(contacts: contacts, query: query);

  @override
  List<ContactFilterInput>? filterContactsSync({
    required List<ContactFilterInput> contacts,
    required String query,
  }) => mobile.filterContacts(contacts: contacts, query: query);

  @override
  List<String>? circuitListenAddrsSync({required List<String> listenAddrs}) =>
      mobile.circuitListenAddrs(listenAddrs: listenAddrs);

  // ── Calls ─────────────────────────────────────────────────────────────────

  @override
  Future<String> startCall({required String peerId}) =>
      bridge.startCall(peerId: peerId);

  @override
  Future<void> sendCallSignal({
    required String peerId,
    required String callId,
    required String kind,
  }) => bridge.sendCallSignal(peerId: peerId, callId: callId, kind: kind);

  @override
  Future<void> startCallMedia({
    required String callId,
    required String peerId,
  }) => bridge.startCallMedia(callId: callId, peerId: peerId);

  @override
  Future<void> stopCallMedia() => bridge.stopCallMedia();

  @override
  Future<void> sendCallMedia({
    required String callId,
    required List<int> pcm,
  }) => bridge.sendCallMedia(callId: callId, pcm: pcm);

  @override
  Future<void> setCallMediaMute({required bool muted}) =>
      bridge.setCallMediaMute(muted: muted);

  // ── Versioned file shares ────────────────────────────────────────────────

  @override
  bool? isShareOwnerSync({required String ownerUserId, String? ownUserId}) =>
      bridge.isShareOwner(ownerUserId: ownerUserId, ownUserId: ownUserId);

  @override
  String? sharePublicWriteLabelSync({required bool publicWrite}) =>
      bridge.sharePublicWriteLabel(publicWrite: publicWrite);

  @override
  String? shareKindLabelSync({required String kind}) =>
      bridge.shareKindLabel(kind: kind);

  @override
  String? shareModeLabelSync({required String mode}) =>
      bridge.shareModeLabel(mode: mode);

  @override
  String? shareLocalRootLabelSync({String? localRoot}) =>
      bridge.shareLocalRootLabel(localRoot: localRoot);

  @override
  String? shareListMetaSync({
    required String kind,
    required PlatformInt64 revision,
    required bool hasLocalRoot,
  }) => bridge.shareListMeta(
    kind: kind,
    revision: BigInt.from(revision.toInt()),
    hasLocalRoot: hasLocalRoot,
  );

  @override
  Future<List<bridge.MobileShare>> listShares() => bridge.listShares();

  @override
  Future<bridge.MobileShare?> getShare(String shareId) =>
      bridge.getShare(shareId: shareId);

  @override
  Future<bridge.MobileShare> createShare({
    required bridge.CreateShareParams params,
  }) => bridge.createShare(params: params);

  @override
  Future<void> bindShare({required bridge.BindShareParams params}) =>
      bridge.bindShare(params: params);

  @override
  Future<void> deleteShare(String shareId) =>
      bridge.deleteShare(shareId: shareId);

  @override
  Future<bridge.MobileShare> setShareVisibility({
    required String shareId,
    required String kind,
    required bool publicWrite,
  }) => bridge.setShareVisibility(
    shareId: shareId,
    kind: kind,
    publicWrite: publicWrite,
  );

  @override
  Future<List<bridge.MobileShareGrant>> listShareGrants(String shareId) =>
      bridge.listShareGrants(shareId: shareId);

  @override
  Future<void> setShareGrant({
    required String shareId,
    required String userId,
    required String mode,
  }) => bridge.setShareGrant(shareId: shareId, userId: userId, mode: mode);

  @override
  Future<void> removeShareGrant({
    required String shareId,
    required String userId,
  }) => bridge.removeShareGrant(shareId: shareId, userId: userId);

  @override
  Future<shares.ShareManifest?> loadShareManifest(String shareId) =>
      bridge.loadShareManifest(shareId: shareId);

  @override
  Future<shares.ShareManifest> reviseShareManifestForDeletion({
    required bridge.ReviseShareManifestForDeletionParams params,
  }) => bridge.reviseShareManifestForDeletion(params: params);

  @override
  Future<shares.ShareManifest> reviseShareManifestForRename({
    required bridge.RenameShareManifestEntryParams params,
  }) => bridge.reviseShareManifestForRename(params: params);

  @override
  Future<void> saveShareManifest({
    required String shareId,
    required shares.ShareManifest manifest,
  }) => bridge.saveShareManifest(shareId: shareId, manifest: manifest);

  @override
  Future<bridge.MobileShare> acceptShareOffer({
    required shares.ShareOffer offer,
  }) => bridge.acceptShareOffer(offer: offer);

  @override
  Future<List<({String peerId, shares.ShareOffer offer})>>
  mergeDiscoveredShareRows({
    required List<({String peerId, shares.ShareOffer offer})> rows,
    required String peerId,
    required shares.ShareOffer offer,
  }) async {
    final merged = await bridge.mergeDiscoveredShareRows(
      rows: [
        for (final row in rows)
          bridge.MobileDiscoveredShare(peerId: row.peerId, offer: row.offer),
      ],
      peerId: peerId,
      offer: offer,
    );
    return [for (final row in merged) (peerId: row.peerId, offer: row.offer)];
  }

  @override
  Future<shares.ShareManifest> snapshotShare({
    required String shareId,
    required String root,
  }) => bridge.snapshotShare(shareId: shareId, root: root);

  @override
  Future<shares.ShareManifest> addFilesToShare({
    required String shareId,
    required List<String> paths,
    bool allowSymlinks = false,
  }) => bridge.addFilesToShare(
    shareId: shareId,
    paths: paths,
    allowSymlinks: allowSymlinks,
  );

  @override
  Future<shares.ShareManifest> addUploadedFileToShare({
    required String shareId,
    required String fileId,
    required String path,
    String? mime,
  }) => throw UnsupportedError('addUploadedFileToShare is web-only');

  @override
  Future<MobileAttachment> uploadBytes(Uint8List bytes, String name) =>
      throw UnsupportedError('uploadBytes is web-only');

  @override
  Future<void> requestPeerShares(String peerId) =>
      bridge.requestPeerShares(peerId: peerId);

  @override
  Future<void> requestShareManifest({
    required String peerId,
    required String shareId,
  }) => bridge.requestShareManifest(peerId: peerId, shareId: shareId);

  @override
  Future<void> readvertiseShare({
    required String shareId,
    required String peerId,
  }) => bridge.readvertiseShare(shareId: shareId, peerId: peerId);

  @override
  Future<void> publishShareSnapshot({
    required String peerId,
    required PlatformInt64 baseRevision,
    required shares.ShareManifest manifest,
  }) => bridge.publishShareSnapshot(
    peerId: peerId,
    baseRevision: baseRevision,
    manifest: manifest,
  );

  // ── Pure UI helpers (Rust is the single source) ───────────────────────────

  @override
  String? formatTimeHhmmSync({required String dt}) =>
      mobile.formatTimeHhmm(dt: dt);

  @override
  Future<String> formatTimeHhmm({required String dt}) async =>
      mobile.formatTimeHhmm(dt: dt);

  @override
  Future<String> getDbEncryptionMode() =>
      throw UnsupportedError('getDbEncryptionMode is web-only');

  @override
  Future<void> setDbEncryptionMode({
    required String mode,
    String? passphrase,
  }) => throw UnsupportedError('setDbEncryptionMode is web-only');

  @override
  Future<String> chatTopic() async => mobile.chatTopic();

  @override
  Future<String> peerDisplayNameOrShort(String peerId) async =>
      bridge.peerDisplayNameOrShort(peerId: peerId);

  @override
  Future<ui.NameOrigin> nameOrigin({
    String? localNickname,
    String? receivedNickname,
  }) async => nameOriginSync(
    localNickname: localNickname,
    receivedNickname: receivedNickname,
  )!;

  @override
  ui.NameOrigin? nameOriginSync({
    String? localNickname,
    String? receivedNickname,
  }) {
    final origin = mobile.nameOrigin(
      localNickname: localNickname,
      receivedNickname: receivedNickname,
    );
    return ui.NameOrigin(label: origin.label, detail: origin.detail);
  }

  @override
  Future<String> messageSenderLabel({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  }) async => messageSenderLabelSync(
    senderNickname: senderNickname,
    peerId: peerId,
    isOwn: isOwn,
  )!;

  @override
  String? messageSenderLabelSync({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  }) => mobile.messageSenderLabel(
    senderNickname: senderNickname,
    peerId: peerId,
    isOwn: isOwn,
  );

  @override
  Future<String> quotedHeader({required ReplyRef reply}) async =>
      quotedHeaderSync(reply: reply)!;

  @override
  String? quotedHeaderSync({required ReplyRef reply}) =>
      mobile.quotedHeader(reply: reply);

  @override
  Future<String> editedMarker() async => editedMarkerSync()!;

  @override
  String? editedMarkerSync() => mobile.editedMarker();

  @override
  Future<String?> formatLogsForCopy({required List<String> logs}) async =>
      formatLogsForCopySync(logs: logs);

  @override
  String? formatLogsForCopySync({required List<String> logs}) =>
      mobile.formatLogsForCopy(logs: logs);

  @override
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
  }) async => formatClipboardMessageSync(
    senderNickname: senderNickname,
    peerId: peerId,
    isOwn: isOwn,
    content: content,
    edited: edited,
    timestamp: timestamp,
    reply: reply,
    attachmentName: attachmentName,
    attachmentSize: attachmentSize,
  )!;

  @override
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
  }) => mobile.formatClipboardMessage(
    params: mobile.FormatClipboardMessageParams(
      senderNickname: senderNickname,
      peerId: peerId,
      isOwn: isOwn,
      content: content,
      edited: edited,
      timestamp: timestamp,
      reply: reply,
      attachmentName: attachmentName,
      attachmentSize: attachmentSize == null
          ? null
          : BigInt.from(attachmentSize),
    ),
  );

  @override
  Future<ReplyRef?> replyDraft({
    String? msgId,
    String? senderNickname,
    String? peerId,
    required String content,
    MobileAttachment? attachment,
  }) async => mobile.replyDraft(
    msgId: msgId,
    senderNickname: senderNickname,
    peerId: peerId,
    content: content,
    attachment: attachment,
  );

  @override
  Future<bool> isAtBottom({
    required int scrollOffset,
    required int total,
    required int visible,
  }) async => mobile.isAtBottom(
    scrollOffset: scrollOffset,
    total: total,
    visible: visible,
  );

  // ── Attachments ───────────────────────────────────────────────────────────

  @override
  Future<String> resolveAttachmentLocation(String fileId) =>
      node.attachmentFilePath(fileId: fileId);

  /// The in-process transport sends attachments by filesystem path (pickers
  /// hand us one there); raw bytes are the remote/web path only.
  static void _rejectBytesOnlyAttachments(Uint8List? attachmentBytes) {
    if (attachmentBytes != null) {
      throw UnsupportedError(
        'byte-array attachments are only supported by the remote transport; '
        'the in-process transport sends by file path',
      );
    }
  }
}
