// Shared test double for the global `nodeApi` (see
// lib/src/data/node_api.dart). Only the members a given test needs are
// configurable; everything else throws so an unexpected node call fails loudly
// instead of silently returning empty data.

import 'dart:async' show FutureOr;
import 'dart:typed_data';

// ignore_for_file: invalid_use_of_internal_member
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show PlatformInt64;

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/util/share_peers.dart';
import 'package:p2p_app_flutter/src/rust/connected.dart' show LastConnection;
import 'package:p2p_app_flutter/src/rust/api.dart'
    show
        BindShareParams,
        CreateShareParams,
        MobileShare,
        MobileShareGrant,
        RenameShareManifestEntryParams,
        ReviseShareManifestForDeletionParams;
import 'package:p2p_app_flutter/src/rust/direct_invite.dart';
import 'package:p2p_app_flutter/src/rust/location.dart'
    show LocationRecipient, LocationShareInput;
import 'package:p2p_app_flutter/src/rust/location/track.dart'
    show LocationTrackPoint, LocationTrackPointRow;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/util/contact_filter.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag.dart';
import 'package:p2p_app_flutter/src/rust/net_diag/quality.dart'
    show PeerQuality;
import 'package:p2p_app_flutter/src/rust/notifications.dart';
import 'package:p2p_app_flutter/src/rust/reactions.dart';
import 'package:p2p_app_flutter/src/rust/network_config.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/rust/settings.dart' show LocationDefaults;
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareManifest, ShareOffer;
import 'package:p2p_app_flutter/src/rust/theme.dart';
import 'package:p2p_app_flutter/src/util/reply.dart' as reply_util;
import 'package:p2p_app_flutter/src/util/ui_utils.dart' as ui;

class FakeNodeApi implements NodeApi {
  FakeNodeApi({this.isRemoteTransport = false});

  @override
  bool isRemoteTransport;

  // --- configurable behavior ---

  /// Returned by [resolveAttachmentLocation] verbatim.
  String Function(String fileId)? resolveAttachmentLocationOverride;

  /// Returned by [formatTimeHhmm] (and its sync variant when set).
  String Function(String dt)? formatTimeHhmmOverride;
  Future<String> Function()? getDbEncryptionModeOverride;

  /// When set, [isAtBottom] returns this instead of the default `false`.
  bool Function(int scrollOffset, int total, int visible)? isAtBottomOverride;

  /// Mirrors the Rust-owned draft rule for tests that exercise reply wiring.
  ReplyRef? Function(
    String? msgId,
    String? senderNickname,
    String? peerId,
    String content,
    MobileAttachment? attachment,
  )?
  replyDraftOverride;

  /// Future that holds [replyDraft] open after the call is recorded, so tests
  /// can race two draft builds and assert the newer one wins.
  Future<void>? replyDraftGate;

  /// Recorded calls (method name + arguments), for assertions.
  final List<({String method, Object? argument})> calls = [];

  void _record(String method, [Object? argument]) =>
      calls.add((method: method, argument: argument));

  // --- event pump ---

  void Function(SwarmEventJson event)? onEvent;

  @override
  void startEventPump(void Function(SwarmEventJson event) onEvent) {
    _record('startEventPump');
    this.onEvent = onEvent;
  }

  @override
  void stopEventPump() {
    _record('stopEventPump');
    onEvent = null;
  }

  /// Deliver an event to whatever sink the pump was started with (mimics both
  /// transports' delivery into the shared event bus).
  void deliverEvent(SwarmEventJson event) => onEvent?.call(event);

  // --- pure UI helpers ---

  @override
  String? formatTimeHhmmSync({required String dt}) =>
      formatTimeHhmmOverride?.call(dt);

  @override
  Future<String> formatTimeHhmm({required String dt}) async {
    _record('formatTimeHhmm', dt);
    final override = formatTimeHhmmOverride;
    if (override == null) {
      throw UnimplementedError('set formatTimeHhmmOverride in this test');
    }
    return override(dt);
  }

  @override
  Future<String> getDbEncryptionMode() async {
    _record('getDbEncryptionMode');
    final override = getDbEncryptionModeOverride;
    if (override != null) return override();
    return 'identityDerived';
  }

  @override
  Future<void> setDbEncryptionMode({
    required String mode,
    String? passphrase,
  }) async {
    _record('setDbEncryptionMode', (mode: mode, passphrase: passphrase));
  }

  @override
  Future<String> chatTopic() async => 'test-net';

  final Map<String, String> peerDisplayNames = <String, String>{};

  @override
  Future<String> peerDisplayNameOrShort(String peerId) async {
    final mapped = peerDisplayNames[peerId];
    if (mapped != null) return mapped;
    if (peerId.length <= 8) return peerId;
    return peerId.substring(peerId.length - 8);
  }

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
  }) => ui.nameOrigin(
    localNickname: localNickname,
    receivedNickname: receivedNickname,
  );

  @override
  Future<String> messageSenderLabel({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  }) async {
    _record('messageSenderLabel', senderNickname ?? peerId);
    return messageSenderLabelSync(
      senderNickname: senderNickname,
      peerId: peerId,
      isOwn: isOwn,
    )!;
  }

  @override
  String? messageSenderLabelSync({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  }) => reply_util.messageSenderLabelFromParts(
    senderNickname: senderNickname,
    peerId: peerId,
    isOwn: isOwn,
  );

  @override
  Future<String> quotedHeader({required ReplyRef reply}) async {
    _record('quotedHeader', reply.msgId);
    return quotedHeaderSync(reply: reply)!;
  }

  @override
  String? quotedHeaderSync({required ReplyRef reply}) =>
      reply_util.quotedHeader(reply);

  @override
  Future<String> editedMarker() async => editedMarkerSync()!;

  @override
  String? editedMarkerSync() => '(edited)';

  Future<String> Function({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
    required String content,
    required bool edited,
    required String timestamp,
    ReplyRef? reply,
    String? attachmentName,
    int? attachmentSize,
  })?
  formatClipboardMessageOverride;

  Future<String?> Function({required List<String> logs})?
  formatLogsForCopyOverride;

  @override
  Future<String?> formatLogsForCopy({required List<String> logs}) async {
    final override = formatLogsForCopyOverride;
    if (override != null) return override(logs: logs);
    return formatLogsForCopySync(logs: logs);
  }

  @override
  String? formatLogsForCopySync({required List<String> logs}) =>
      logs.isEmpty ? null : logs.join('\n');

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
  }) async {
    final override = formatClipboardMessageOverride;
    if (override != null) {
      return override(
        senderNickname: senderNickname,
        peerId: peerId,
        isOwn: isOwn,
        content: content,
        edited: edited,
        timestamp: timestamp,
        reply: reply,
        attachmentName: attachmentName,
        attachmentSize: attachmentSize,
      );
    }
    return formatClipboardMessageSync(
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
  }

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
  }) {
    final sender = messageSenderLabelSync(
      senderNickname: senderNickname,
      peerId: peerId,
      isOwn: isOwn,
    )!;
    var body = content;
    if (attachmentName != null) {
      final chip =
          '[file] $attachmentName (${_fakeSizeLabel(attachmentSize ?? 0)})';
      body = content.trim().isEmpty ? chip : '$content $chip';
    }
    if (edited) body = '$body ${editedMarkerSync()!}';
    final out = StringBuffer()..writeln(sender);
    if (reply != null) {
      out.writeln(quotedHeaderSync(reply: reply)!);
    }
    out
      ..writeln(body)
      ..write(timestamp);
    return out.toString();
  }

  static String _fakeSizeLabel(int bytes) {
    const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
    if (bytes < 1024) return '$bytes B';
    var unit = 1;
    var divisor = 1024;
    while (true) {
      final tenths = ((bytes * 10) + (divisor ~/ 2)) ~/ divisor;
      final next = unit + 1;
      if (tenths >= 10240 && next < units.length) {
        unit = next;
        divisor *= 1024;
        continue;
      }
      final whole = tenths ~/ 10;
      final frac = tenths % 10;
      final suffix = units[unit];
      return frac == 0 ? '$whole $suffix' : '$whole.$frac $suffix';
    }
  }

  @override
  Future<ReplyRef?> replyDraft({
    String? msgId,
    String? senderNickname,
    String? peerId,
    required String content,
    MobileAttachment? attachment,
  }) async {
    _record('replyDraft', msgId);
    final gate = replyDraftGate;
    if (gate != null) await gate;
    final override = replyDraftOverride;
    if (override == null) {
      throw UnimplementedError('set replyDraftOverride in this test');
    }
    return override(msgId, senderNickname, peerId, content, attachment);
  }

  @override
  Future<bool> isAtBottom({
    required int scrollOffset,
    required int total,
    required int visible,
  }) async => isAtBottomOverride?.call(scrollOffset, total, visible) ?? false;

  // --- attachments ---

  @override
  Future<String> resolveAttachmentLocation(String fileId) async {
    _record('resolveAttachmentLocation', fileId);
    final override = resolveAttachmentLocationOverride;
    if (override != null) return override(fileId);
    return isRemoteTransport
        ? 'http://node.test/api/files/$fileId'
        : '/tmp/p2p-files/$fileId';
  }

  // --- everything else: not implemented (fail loudly) ---

  @override
  Future<MobileInitStatus> initMobileDatabase({required String dbPath}) =>
      throw UnimplementedError();

  @override
  Future<MobilePeerStatus> getMobilePeerStatus() async {
    _record('getMobilePeerStatus');
    final status = mobilePeerStatus;
    if (status == null) {
      throw UnimplementedError('set mobilePeerStatus in this test');
    }
    return status;
  }

  /// Returned by [getMobilePeerStatus] when set; otherwise the call throws.
  MobilePeerStatus? mobilePeerStatus;

  @override
  Future<NetworkDetails> getNetworkDetails() async {
    _record('getNetworkDetails');
    final details = networkDetails;
    if (details == null) {
      throw UnimplementedError('set networkDetails in this test');
    }
    return details;
  }

  /// Returned by [getNetworkDetails] when set; otherwise the call throws.
  NetworkDetails? networkDetails;

  @override
  Future<int> getDhtRoutingCacheCount() async {
    _record('getDhtRoutingCacheCount');
    return dhtRoutingCacheCount;
  }

  /// Returned by [getDhtRoutingCacheCount].
  int dhtRoutingCacheCount = 0;

  @override
  Future<LastConnection?> getLastConnection() async {
    _record('getLastConnection');
    return lastConnection;
  }

  /// Returned by [getLastConnection]. Defaults to null (nothing to report).
  LastConnection? lastConnection;

  @override
  Future<PeerQuality> getPeerQuality(String peerId) async {
    _record('getPeerQuality', peerId);
    final quality = peerQuality;
    if (quality == null) {
      throw UnimplementedError('set peerQuality in this test');
    }
    return quality;
  }

  /// Returned by [getPeerQuality] when set; otherwise the call throws.
  PeerQuality? peerQuality;

  /// Returned by [getLogs] when set; otherwise an empty list.
  List<String> Function()? getLogsOverride;

  /// Optional clear-logs hook for tests.
  Future<void> Function()? clearLogsOverride;

  @override
  Future<String> startNode({required String dbPath}) =>
      throw UnimplementedError();

  @override
  Future<String> startNodeAuto() => throw UnimplementedError();

  @override
  Future<void> stopNode() => throw UnimplementedError();

  @override
  Future<List<String>> getLogs() async => getLogsOverride?.call() ?? const [];

  @override
  Future<void> clearLogs() async {
    await clearLogsOverride?.call();
  }

  @override
  Future<List<ChatMessage>> loadBroadcastMessages({required int limit}) async {
    _record('loadBroadcastMessages', limit);
    final gate = loadBroadcastMessagesGate;
    if (gate != null) await gate;
    // Every DM screen loads this feed for its broadcast-context pane, so an
    // empty default is the sensible baseline; tests that need rows override it.
    return loadBroadcastMessagesOverride?.call(limit) ?? const [];
  }

  /// Optional gate held before [loadBroadcastMessages] returns its rows, so a
  /// test can append a live message while the DB snapshot is still in flight.
  Future<void>? loadBroadcastMessagesGate;

  /// Returned by [loadBroadcastMessages] when set; otherwise it yields [].
  List<ChatMessage> Function(int limit)? loadBroadcastMessagesOverride;

  /// In-memory broadcast unread watermark. Tests can seed it before pumping
  /// `HomeScreen`; [markBroadcastViewed] clears it just like the Rust marker.
  int broadcastUnreadCount = 0;

  @override
  Future<int> getBroadcastUnreadCount() async {
    _record('getBroadcastUnreadCount');
    return broadcastUnreadCount;
  }

  @override
  Future<void> markBroadcastViewed() async {
    _record('markBroadcastViewed');
    broadcastUnreadCount = 0;
  }

  @override
  Future<List<ChatMessage>> loadDmMessages({
    required String peerId,
    required int limit,
  }) async {
    _record('loadDmMessages', peerId);
    final override = loadDmMessagesOverride;
    if (override == null) {
      throw UnimplementedError('set loadDmMessagesOverride in this test');
    }
    return override(peerId, limit);
  }

  /// Returned by [loadDmMessages] when set; otherwise the call throws.
  List<ChatMessage> Function(String peerId, int limit)? loadDmMessagesOverride;

  @override
  Future<List<ChatSearchResult>> searchChatMessages({
    String? peerId,
    String? groupId,
    required String query,
    int limit = 100,
  }) async {
    _record('searchChatMessages', query);
    final override = searchChatMessagesOverride;
    if (override == null) {
      throw UnimplementedError('set searchChatMessagesOverride in this test');
    }
    return override(query);
  }

  /// Returned by [searchChatMessages] when set; otherwise the call throws.
  List<ChatSearchResult> Function(String query)? searchChatMessagesOverride;

  @override
  Future<String> exportChatTranscript({
    String? peerId,
    String? groupId,
    int limit = 1000,
  }) async {
    _record('exportChatTranscript', peerId ?? groupId ?? 'broadcast');
    return 'exported transcript';
  }

  /// Called by [deleteMessage]. Tests may leave it unset and assert via [calls]
  /// instead; an override is useful for injecting a failure.
  Future<void> Function(int messageId, bool isGroup)? deleteMessageOverride;

  @override
  Future<void> deleteMessage({
    required int messageId,
    required bool isGroup,
  }) async {
    _record('deleteMessage', (messageId: messageId, isGroup: isGroup));
    final override = deleteMessageOverride;
    if (override != null) return override(messageId, isGroup);
  }

  /// Called by [editMessage]; an override can inject a failure.
  Future<void> Function(int messageId, bool isGroup, String content)?
  editMessageOverride;

  @override
  Future<void> editMessage({
    required int messageId,
    required bool isGroup,
    required String content,
  }) async {
    _record('editMessage', (
      messageId: messageId,
      isGroup: isGroup,
      content: content,
    ));
    final override = editMessageOverride;
    if (override != null) return override(messageId, isGroup, content);
  }

  /// Every typing signal emitted by the UI, in call order.
  final List<({String peerId, bool isTyping})> typingSends = [];

  @override
  Future<void> sendTyping({
    required String peerId,
    required bool isTyping,
  }) async {
    _record('sendTyping', (peerId: peerId, isTyping: isTyping));
    typingSends.add((peerId: peerId, isTyping: isTyping));
  }

  /// Overrides reaction toggle/get; when unset, toggles are recorded and return
  /// an empty summary list, and gets return the last stored summaries.
  Future<List<ReactionSummary>> Function(String msgId, String emoji)?
  toggleReactionOverride;
  Future<List<ReactionSummary>> Function(String msgId)? getReactionsOverride;

  /// Every reaction toggle emitted by the UI, in call order.
  final List<({String msgId, String emoji})> reactionToggles = [];

  @override
  Future<List<ReactionSummary>> toggleReaction({
    required String msgId,
    required String emoji,
  }) async {
    _record('toggleReaction', (msgId: msgId, emoji: emoji));
    reactionToggles.add((msgId: msgId, emoji: emoji));
    final override = toggleReactionOverride;
    if (override != null) return override(msgId, emoji);
    return const [];
  }

  @override
  Future<List<ReactionSummary>> getReactions({required String msgId}) async {
    _record('getReactions', msgId);
    final override = getReactionsOverride;
    if (override != null) return override(msgId);
    return const [];
  }

  /// Futures that hold an outgoing save open *after* the call is recorded, so
  /// tests can exercise the UI's in-flight guards deterministically.
  Future<void>? saveOutgoingBroadcastGate;
  Future<void>? saveOutgoingDmGate;
  Future<void>? saveOutgoingGroupGate;

  /// Recorded outgoing sends, in call order. Each includes the frozen reply
  /// draft (when one was active) so a test can assert the quote was threaded
  /// through to the transport.
  final List<({String content, ReplyRef? replyTo})> broadcastSends = [];
  final List<({String peerId, String content, ReplyRef? replyTo})> dmSends = [];
  final List<({String groupId, String content, ReplyRef? replyTo})> groupSends =
      [];

  /// Returned by the outgoing save methods when set; otherwise they throw.
  ChatMessage Function(String content, ReplyRef? replyTo)?
  saveOutgoingBroadcastOverride;
  ChatMessage Function(String peerId, String content, ReplyRef? replyTo)?
  saveOutgoingDmOverride;
  MobileGroupMessage Function(
    String groupId,
    String content,
    ReplyRef? replyTo,
  )?
  saveOutgoingGroupOverride;

  @override
  Future<ChatMessage> saveOutgoingBroadcast({
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) async {
    broadcastSends.add((content: content, replyTo: replyTo));
    _record('saveOutgoingBroadcast', (content: content, replyTo: replyTo));
    final gate = saveOutgoingBroadcastGate;
    if (gate != null) await gate;
    final override = saveOutgoingBroadcastOverride;
    if (override == null) {
      throw UnimplementedError(
        'set saveOutgoingBroadcastOverride in this test',
      );
    }
    return override(content, replyTo);
  }

  @override
  Future<ChatMessage> saveOutgoingDm({
    required String peerId,
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) async {
    dmSends.add((peerId: peerId, content: content, replyTo: replyTo));
    _record('saveOutgoingDm', (content: content, replyTo: replyTo));
    final gate = saveOutgoingDmGate;
    if (gate != null) await gate;
    final override = saveOutgoingDmOverride;
    if (override == null) {
      throw UnimplementedError('set saveOutgoingDmOverride in this test');
    }
    return override(peerId, content, replyTo);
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
  }) async {
    _record('saveIncomingMessage', content);
    final override = saveIncomingMessageOverride;
    if (override == null) {
      throw UnimplementedError('set saveIncomingMessageOverride in this test');
    }
    return override(
      content,
      peerId,
      isDirect,
      nickname,
      latency,
      msgId,
      replyTo,
      encrypted,
      attachment,
    );
  }

  /// Builds the persisted incoming message for [saveIncomingMessage] when set;
  /// otherwise the call throws. The callback receives the raw arguments so a
  /// test can assert how the live event's `latency`, `msgId`, `replyTo`,
  /// `attachment` and `encrypted` flag were threaded through.
  ChatMessage Function(
    String content,
    String peerId,
    bool isDirect,
    String? nickname,
    String? latency,
    String? msgId,
    ReplyRef? replyTo,
    bool encrypted,
    MobileAttachment? attachment,
  )?
  saveIncomingMessageOverride;

  /// Overrides the manual dial (e.g. to simulate a rejected multiaddr).
  Future<void> Function(String address)? dialPeerOverride;

  @override
  Future<void> dialPeer({required String address}) async {
    _record('dialPeer', address);
    await dialPeerOverride?.call(address);
  }

  /// Overrides the lookup submission (e.g. to simulate a validation error).
  Future<void> Function(String peerId)? lookupPeerOverride;

  @override
  Future<void> lookupPeer({required String peerId}) async {
    _record('lookupPeer', peerId);
    await lookupPeerOverride?.call(peerId);
  }

  List<String> directInviteCandidatesValue = const [];
  DirectInviteSummary Function(List<String> addresses, int validitySecs)?
  generateDirectInviteOverride;
  DirectInviteAcceptResult Function(String invite)? acceptDirectInviteOverride;

  @override
  Future<List<String>> directInviteCandidates() async =>
      directInviteCandidatesValue;

  @override
  Future<DirectInviteSummary> generateDirectInvite({
    required List<String> addresses,
    required int validitySecs,
  }) async {
    _record('generateDirectInvite', '$validitySecs:${addresses.join(',')}');
    final override = generateDirectInviteOverride;
    if (override != null) return override(addresses, validitySecs);
    return DirectInviteSummary(
      invite: '{"invite":"test"}',
      peerId: '12D3KooWpeer',
      addresses: addresses,
      issuedAt: BigInt.zero,
      expiresAt: BigInt.from(3600),
    );
  }

  @override
  Future<DirectInviteAcceptResult> acceptDirectInvite({
    required String invite,
  }) async {
    _record('acceptDirectInvite', invite);
    final override = acceptDirectInviteOverride;
    if (override != null) return override(invite);
    return DirectInviteAcceptResult(
      peerId: '12D3KooWpeer',
      addresses: const ['/ip4/203.0.113.9/tcp/4001/p2p/12D3KooWpeer'],
      notice: 'Verified invite',
    );
  }

  /// Overrides the signed friend-request submission.
  Future<void> Function(String peerId)? sendFriendRequestOverride;

  @override
  Future<void> sendFriendRequest({required String peerId}) async {
    _record('sendFriendRequest', peerId);
    await sendFriendRequestOverride?.call(peerId);
  }

  /// Overrides the accept/decline submission; the recorded value is
  /// `"<accepted>:<requestId>@<responder>"`.
  Future<void> Function(String requestId, String responder, bool accepted)?
  respondFriendRequestOverride;

  @override
  Future<void> respondFriendRequest({
    required String requestId,
    required String responder,
    required bool accepted,
  }) async {
    _record(
      'respondFriendRequest',
      '${accepted ? 'accepted' : 'declined'}:$requestId@$responder',
    );
    await respondFriendRequestOverride?.call(requestId, responder, accepted);
  }

  // --- persisted network configuration ---

  /// Persisted network peers returned by [listNetworkPeers]; [addNetworkPeer]
  /// appends to it so a test can add + list without stubbing.
  List<NetworkPeer> networkPeers = [];

  /// Overrides the value [addNetworkPeer] returns (e.g. to simulate Rust-side
  /// validation/normalisation of the address).
  NetworkPeer Function(String kind, String multiaddr)? addNetworkPeerOverride;

  /// Error thrown by [addNetworkPeer] when set (validation failures).
  String? addNetworkPeerError;

  @override
  Future<List<NetworkPeer>> listNetworkPeers() async {
    _record('listNetworkPeers');
    return List.of(networkPeers);
  }

  @override
  Future<NetworkPeer> addNetworkPeer({
    required String kind,
    required String multiaddr,
  }) async {
    _record('addNetworkPeer', '$kind $multiaddr');
    final error = addNetworkPeerError;
    if (error != null) {
      throw error;
    }
    final override = addNetworkPeerOverride;
    if (override != null) {
      final row = override(kind, multiaddr);
      networkPeers.add(row);
      return row;
    }
    final row = NetworkPeer(
      id: networkPeers.length + 1,
      kind: kind,
      multiaddr: multiaddr,
      createdAt: '2026-11-08 12:00:00',
    );
    networkPeers.add(row);
    return row;
  }

  String? removeNetworkPeerError;

  @override
  Future<bool> removeNetworkPeer({required int id}) async {
    _record('removeNetworkPeer', id);
    final removeError = removeNetworkPeerError;
    if (removeError != null) throw Exception(removeError);
    final before = networkPeers.length;
    networkPeers.removeWhere((peer) => peer.id == id);
    return networkPeers.length != before;
  }

  /// In-memory LAN-only flag; [setLanOnly] updates it so a test can toggle and
  /// read back without stubbing.
  bool lanOnly = false;

  /// In-memory read-receipts toggle; [setReadReceipts] updates it, and
  /// [markDmSeen] records the call so a test can assert the policy.
  bool readReceipts = false;

  /// PeerId/msgId pairs [markDmSeen] was called with, in call order.
  final List<(String, String)> markDmSeenCalls = [];

  @override
  Future<bool> getReadReceipts() async {
    _record('getReadReceipts');
    return readReceipts;
  }

  @override
  Future<void> setReadReceipts({required bool enabled}) async {
    _record('setReadReceipts', enabled);
    readReceipts = enabled;
  }

  @override
  Future<bool> markDmSeen({
    required String peerId,
    required String msgId,
  }) async {
    _record('markDmSeen', msgId);
    markDmSeenCalls.add((peerId, msgId));
    return readReceipts;
  }

  /// Wire ids the fake reports as seen by [dmSeenMessageIds]; tests seed it.
  Set<String> seenMessageIds = {};

  @override
  Future<List<String>> dmSeenMessageIds({required List<String> msgIds}) async {
    _record('dmSeenMessageIds', msgIds.length);
    return msgIds.where(seenMessageIds.contains).toList();
  }

  /// (groupId, msgId) pairs [markGroupSeen] was called with, in order.
  final List<(String, String)> markGroupSeenCalls = [];

  @override
  Future<bool> markGroupSeen({
    required String groupId,
    required String msgId,
  }) async {
    _record('markGroupSeen', msgId);
    markGroupSeenCalls.add((groupId, msgId));
    return readReceipts;
  }

  @override
  bool attachmentIsImageSync({String? mime, required String name}) =>
      attachmentIsImageFallback(mime: mime, name: name);

  @override
  Future<bool> getLanOnly() async {
    _record('getLanOnly');
    return lanOnly;
  }

  @override
  Future<void> setLanOnly({required bool enabled}) async {
    _record('setLanOnly', enabled);
    lanOnly = enabled;
    dhtMode = enabled ? 'off' : 'public';
  }

  /// In-memory DHT mode (`off`, `public`, `private`).
  String dhtMode = 'public';

  @override
  Future<String> dhtModeLabel({required String mode}) async =>
      switch (mode.trim().toLowerCase()) {
        'off' => 'Off',
        'private' => 'Private',
        _ => 'Public',
      };

  @override
  String? dhtModeLabelSync({required String mode}) =>
      switch (mode.trim().toLowerCase()) {
        'off' => 'Off',
        'private' => 'Private',
        _ => 'Public',
      };

  @override
  Future<String> dhtModeSubtitle({required String mode}) async =>
      dhtModeSubtitleFallback(mode);

  @override
  String? dhtModeSubtitleSync({required String mode}) =>
      dhtModeSubtitleFallback(mode);

  @override
  Future<String> getDhtMode() async {
    _record('getDhtMode');
    return dhtMode;
  }

  @override
  Future<String?> getToxPublicKey() async {
    _record('getToxPublicKey');
    return null;
  }

  Future<void> Function(String mode)? setDhtModeOverride;

  @override
  Future<void> setDhtMode({required String mode}) async {
    _record('setDhtMode', mode);
    final override = setDhtModeOverride;
    if (override != null) return override(mode);
    dhtMode = mode;
    lanOnly = mode == 'off';
    publicDhtChoice = mode == 'public' ? 'enabled' : 'disabled';
  }

  /// In-memory public-DHT state; setters update it so tests can toggle and read
  /// back without FFI. Tests that exercise the first-run prompt set this to
  /// `unset` explicitly; existing screens behave like an answered install.
  String publicDhtChoice = 'disabled';
  List<String> publicDhtAddresses = const [];

  @override
  Future<String> getPublicDhtChoice() async {
    _record('getPublicDhtChoice');
    return publicDhtChoice;
  }

  @override
  Future<void> setPublicDhtEnabled({required bool enabled}) async {
    _record('setPublicDhtEnabled', enabled);
    publicDhtChoice = enabled ? 'enabled' : 'disabled';
  }

  @override
  Future<List<String>> getPublicDhtAddresses() async {
    _record('getPublicDhtAddresses');
    return List<String>.from(publicDhtAddresses);
  }

  @override
  Future<void> setPublicDhtAddresses({required List<String> addresses}) async {
    _record('setPublicDhtAddresses', addresses);
    publicDhtAddresses = List<String>.from(addresses);
  }

  /// In-memory theme snapshot; [setTheme] updates it so widget tests can
  /// toggle dark/accent and read the result back without FFI.
  AppTheme theme = const AppTheme(
    dark: true,
    accentName: 'teal',
    accentArgb: 0xff2f5d50,
    accents: [
      AccentOption(name: 'teal', argb: 0xff2f5d50),
      AccentOption(name: 'blue', argb: 0xff2f5d9e),
    ],
  );

  @override
  Future<AppTheme> getTheme() async {
    _record('getTheme');
    return theme;
  }

  @override
  Future<void> setTheme({
    required bool dark,
    required String accentName,
  }) async {
    _record('setTheme', {'dark': dark, 'accentName': accentName});
    final swatch = theme.accents
        .where((a) => a.name == accentName)
        .cast<AccentOption>()
        .toList();
    theme = AppTheme(
      dark: dark,
      accentName: accentName,
      accentArgb: swatch.isNotEmpty ? swatch.first.argb : theme.accentArgb,
      accents: theme.accents,
    );
  }

  /// In-memory notification settings; [setNotificationSettings] updates them
  /// so widget tests can toggle both channels without FFI.
  NotificationSettings notificationSettings = const NotificationSettings(
    sound: true,
    desktop: false,
  );

  @override
  Future<NotificationSettings> getNotificationSettings() async {
    _record('getNotificationSettings');
    return notificationSettings;
  }

  @override
  Future<void> setNotificationSettings({
    required bool sound,
    required bool desktop,
  }) async {
    _record('setNotificationSettings', {'sound': sound, 'desktop': desktop});
    notificationSettings = NotificationSettings(sound: sound, desktop: desktop);
  }

  // --- peer blocklist / mute ---

  /// The persisted blocklist the fake serves; edits apply to it, so a test can
  /// block then read back without stubbing.
  final Set<String> blockedPeers = {};

  /// Error thrown by [blockPeer] when set (an invalid peer id).
  String? blockPeerError;

  @override
  Future<bool> isPeerBlocked({required String peerId}) async {
    _record('isPeerBlocked', peerId);
    return blockedPeers.contains(peerId);
  }

  @override
  Future<bool> blockPeer({required String peerId}) async {
    _record('blockPeer', peerId);
    final error = blockPeerError;
    if (error != null) throw error;
    return blockedPeers.add(peerId);
  }

  @override
  Future<bool> unblockPeer({required String peerId}) async {
    _record('unblockPeer', peerId);
    return blockedPeers.remove(peerId);
  }

  @override
  Future<List<String>> listBlockedPeers() async {
    _record('listBlockedPeers');
    return List.of(blockedPeers);
  }

  @override
  Future<MobileGroup> createGroup({required String name}) =>
      throw UnimplementedError();

  /// Returned by [listGroups] when set; otherwise the call throws. A future
  /// lets a test hold a group load open while another group write happens.
  FutureOr<List<MobileGroup>> Function()? listGroupsOverride;

  @override
  Future<List<MobileGroup>> listGroups() async {
    _record('listGroups');
    final override = listGroupsOverride;
    if (override == null) {
      throw UnimplementedError('set listGroupsOverride in this test');
    }
    return override();
  }

  /// Returned by [loadGroupMessages] when set; otherwise the call throws.
  /// May be a future so tests can hold a reload open while another action runs.
  FutureOr<List<MobileGroupMessage>> Function(String groupId, int limit)?
  loadGroupMessagesOverride;

  @override
  Future<List<MobileGroupMessage>> loadGroupMessages({
    required String groupId,
    required int limit,
  }) async {
    _record('loadGroupMessages', groupId);
    final override = loadGroupMessagesOverride;
    if (override == null) {
      throw UnimplementedError('set loadGroupMessagesOverride in this test');
    }
    return override(groupId, limit);
  }

  @override
  Future<MobileGroupMessage> saveOutgoingGroup({
    required String groupId,
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) async {
    groupSends.add((groupId: groupId, content: content, replyTo: replyTo));
    _record('saveOutgoingGroup', (content: content, replyTo: replyTo));
    final gate = saveOutgoingGroupGate;
    if (gate != null) await gate;
    final override = saveOutgoingGroupOverride;
    if (override == null) {
      throw UnimplementedError('set saveOutgoingGroupOverride in this test');
    }
    return override(groupId, content, replyTo);
  }

  /// Returned by [acceptGroupInvite] when set; otherwise the call throws.
  FutureOr<MobileGroup> Function(String groupId)? acceptGroupInviteOverride;

  @override
  Future<MobileGroup> acceptGroupInvite({required String groupId}) async {
    _record('acceptGroupInvite', groupId);
    final override = acceptGroupInviteOverride;
    if (override == null) {
      throw UnimplementedError('set acceptGroupInviteOverride in this test');
    }
    return override(groupId);
  }

  /// Group ids passed to [deleteGroup] (records each call).
  final List<String> deletedGroups = [];

  @override
  Future<void> deleteGroup({required String groupId}) async {
    _record('deleteGroup', groupId);
    deletedGroups.add(groupId);
  }

  @override
  Future<void> setSelfNickname({required String nickname}) =>
      throw UnimplementedError();

  /// `(peerId, nickname)` pairs passed to [setPeerLocalNickname].
  final List<(String, String)> peerLocalNicknames = [];

  @override
  Future<void> setPeerLocalNickname({
    required String peerId,
    required String nickname,
  }) async {
    _record('setPeerLocalNickname', peerId);
    peerLocalNicknames.add((peerId, nickname));
  }

  /// `(contactUserId, nickname)` pairs passed to [setContactNickname]; a null
  /// nickname is a clear request. Recorded without throwing so widget tests can
  /// assert the exact writes a dialog produced.
  final List<(String, String?)> contactNicknames = [];

  @override
  Future<void> setContactNickname({
    required String contactUserId,
    String? nickname,
  }) async {
    _record('setContactNickname', (
      contactUserId: contactUserId,
      nickname: nickname,
    ));
    contactNicknames.add((contactUserId, nickname));
  }

  @override
  Future<bool> validateNickname({required String nickname}) =>
      throw UnimplementedError();

  /// Override the custom-reaction validation result. Defaults to accepting
  /// any non-empty token; tests can force a rejection to exercise the dialog.
  Future<bool> Function(String emoji)? validateEmojiOverride;

  @override
  Future<bool> validateEmoji({required String emoji}) {
    _record('validateEmoji', emoji);
    final override = validateEmojiOverride;
    if (override != null) return override(emoji);
    return Future.value(emoji.trim().isNotEmpty && emoji.trim().length <= 32);
  }

  /// Override the Rust-owned palette so a widget test can prove the menu reads
  /// it from the API rather than a Dart constant.
  Future<List<String>> Function()? quickReactionsOverride;

  @override
  Future<List<String>> quickReactions() {
    _record('quickReactions');
    final override = quickReactionsOverride;
    if (override != null) return override();
    return Future.value(const ['👍', '❤️', '😂', '🎉', '😮', '😢']);
  }

  /// Override the network-size label returned by the Rust boundary helper.
  /// Defaults to the same Small/Medium/Large thresholds as Rust.
  Future<String> Function(int peerCount)? networkSizeLabelOverride;

  @override
  Future<String> networkSizeLabel({required int peerCount}) {
    _record('networkSizeLabel', peerCount);
    final override = networkSizeLabelOverride;
    if (override != null) return override(peerCount);
    if (peerCount <= 3) return Future.value('Small');
    if (peerCount <= 15) return Future.value('Medium');
    return Future.value('Large');
  }

  Future<String> Function(String error)? groupCreateFailedNoticeOverride;

  @override
  Future<String> groupCreateFailedNotice({required String error}) {
    _record('groupCreateFailedNotice', error);
    final override = groupCreateFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not create/join group: $error');
  }

  Future<String> Function(String displayName)? groupJoinedNoticeOverride;

  @override
  Future<String> groupJoinedNotice({required String displayName}) {
    _record('groupJoinedNotice', displayName);
    final override = groupJoinedNoticeOverride;
    if (override != null) return override(displayName);
    return Future.value('Joined group: $displayName');
  }

  Future<String> Function(String error)? groupInviteFailedNoticeOverride;

  @override
  Future<String> groupInviteFailedNotice({required String error}) {
    _record('groupInviteFailedNotice', error);
    final override = groupInviteFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to accept group invite: $error');
  }

  Future<String> Function(String error)?
  directInviteGenerateFailedNoticeOverride;

  @override
  Future<String> directInviteGenerateFailedNotice({required String error}) {
    _record('directInviteGenerateFailedNotice', error);
    final override = directInviteGenerateFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not generate invite: $error');
  }

  Future<String> Function()? directInviteCopiedNoticeOverride;

  @override
  Future<String> directInviteCopiedNotice() {
    _record('directInviteCopiedNotice', null);
    final override = directInviteCopiedNoticeOverride;
    if (override != null) return override();
    return Future.value('Direct invite copied to clipboard');
  }

  Future<String> Function(String error)? directInviteNotAcceptedNoticeOverride;

  @override
  Future<String> directInviteNotAcceptedNotice({required String error}) {
    _record('directInviteNotAcceptedNotice', error);
    final override = directInviteNotAcceptedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Invite not accepted: $error');
  }

  Future<String> Function({required String peerId, required String error})?
  locationTrackLoadFailedNoticeOverride;

  @override
  Future<String> locationTrackLoadFailedNotice({
    required String peerId,
    required String error,
  }) {
    _record('locationTrackLoadFailedNotice', {
      'peerId': peerId,
      'error': error,
    });
    final override = locationTrackLoadFailedNoticeOverride;
    if (override != null) return override(peerId: peerId, error: error);
    return Future.value('Could not load location track for $peerId: $error');
  }

  Future<String> Function(String error)?
  locationTrackExportFailedNoticeOverride;

  @override
  Future<String> locationTrackExportFailedNotice({required String error}) {
    _record('locationTrackExportFailedNotice', error);
    final override = locationTrackExportFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not export location track: $error');
  }

  Future<String> Function(String error)?
  settingsNotificationNotSavedNoticeOverride;

  @override
  Future<String> settingsNotificationNotSavedNotice({required String error}) {
    _record('settingsNotificationNotSavedNotice', error);
    final override = settingsNotificationNotSavedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Notification setting not saved: $error');
  }

  Future<String> Function(String error)? settingsDhtModeNotSavedNoticeOverride;

  @override
  Future<String> settingsDhtModeNotSavedNotice({required String error}) {
    _record('settingsDhtModeNotSavedNotice', error);
    final override = settingsDhtModeNotSavedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('DHT mode not saved: $error');
  }

  Future<String> Function(String error)?
  settingsDhtAddressesNotSavedNoticeOverride;

  @override
  Future<String> settingsDhtAddressesNotSavedNotice({required String error}) {
    _record('settingsDhtAddressesNotSavedNotice', error);
    final override = settingsDhtAddressesNotSavedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('DHT addresses not saved: $error');
  }

  Future<String> Function(String error)? settingsThemeNotSavedNoticeOverride;

  @override
  Future<String> settingsThemeNotSavedNotice({required String error}) {
    _record('settingsThemeNotSavedNotice', error);
    final override = settingsThemeNotSavedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Theme not saved: $error');
  }

  Future<String> Function()? networkPeerSavedNoticeOverride;

  @override
  Future<String> networkPeerSavedNotice() {
    _record('networkPeerSavedNotice');
    final override = networkPeerSavedNoticeOverride;
    if (override != null) return override();
    return Future.value(
      'Network peer saved \u{2014} applies on the next node start',
    );
  }

  Future<String> Function(String error)? networkPeerNotSavedNoticeOverride;

  @override
  Future<String> networkPeerNotSavedNotice({required String error}) {
    _record('networkPeerNotSavedNotice', error);
    final override = networkPeerNotSavedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Network peer not saved: $error');
  }

  Future<String> Function(String error)? networkPeerNotRemovedNoticeOverride;

  @override
  Future<String> networkPeerNotRemovedNotice({required String error}) {
    _record('networkPeerNotRemovedNotice', error);
    final override = networkPeerNotRemovedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Network peer not removed: $error');
  }

  Future<String> Function({required String address})? dialingPeerNoticeOverride;

  @override
  Future<String> dialingPeerNotice({required String address}) {
    _record('dialingPeerNotice', {'address': address});
    final override = dialingPeerNoticeOverride;
    if (override != null) return override(address: address);
    return Future.value('Dialing $address\u{2026}');
  }

  Future<String> Function({required String address, required String error})?
  dialPeerFailedNoticeOverride;

  @override
  Future<String> dialPeerFailedNotice({
    required String address,
    required String error,
  }) {
    _record('dialPeerFailedNotice', {'address': address, 'error': error});
    final override = dialPeerFailedNoticeOverride;
    if (override != null) return override(address: address, error: error);
    return Future.value('Could not dial $address: $error');
  }

  Future<String> Function({required String peerId})?
  peerLookupStartedNoticeOverride;

  @override
  Future<String> peerLookupStartedNotice({required String peerId}) {
    _record('peerLookupStartedNotice', {'peerId': peerId});
    final override = peerLookupStartedNoticeOverride;
    if (override != null) return override(peerId: peerId);
    return Future.value('Looking up $peerId\u{2026}');
  }

  Future<String> Function(String error)? peerLookupFailedNoticeOverride;

  @override
  Future<String> peerLookupFailedNotice({required String error}) {
    _record('peerLookupFailedNotice', error);
    final override = peerLookupFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Peer lookup failed: $error');
  }

  Future<String> Function()? enterPeerIdToLookupNoticeOverride;

  @override
  Future<String> enterPeerIdToLookupNotice() {
    _record('enterPeerIdToLookupNotice');
    final override = enterPeerIdToLookupNoticeOverride;
    if (override != null) return override();
    return Future.value('Enter a peer ID to look up');
  }

  Future<String> Function(String error)?
  locationSettingsLoadFailedNoticeOverride;

  @override
  Future<String> locationSettingsLoadFailedNotice({required String error}) {
    _record('locationSettingsLoadFailedNotice', error);
    final override = locationSettingsLoadFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not load location settings: $error');
  }

  Future<String> Function(String error)? locationShareFailedNoticeOverride;

  @override
  Future<String> locationShareFailedNotice({required String error}) {
    _record('locationShareFailedNotice', error);
    final override = locationShareFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not share location: $error');
  }

  Future<String> Function(String error)? locationShareStopFailedNoticeOverride;

  @override
  Future<String> locationShareStopFailedNotice({required String error}) {
    _record('locationShareStopFailedNotice', error);
    final override = locationShareStopFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not stop sharing: $error');
  }

  Future<String> Function({required String peerId})?
  friendRequestSentNoticeOverride;

  @override
  Future<String> friendRequestSentNotice({required String peerId}) {
    _record('friendRequestSentNotice', {'peerId': peerId});
    final override = friendRequestSentNoticeOverride;
    if (override != null) return override(peerId: peerId);
    return Future.value('Friend request sent to $peerId');
  }

  Future<String> Function(String error)? friendRequestSendFailedNoticeOverride;

  @override
  Future<String> friendRequestSendFailedNotice({required String error}) {
    _record('friendRequestSendFailedNotice', error);
    final override = friendRequestSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Friend request failed: $error');
  }

  Future<String> Function(String displayName)? groupLeftNoticeOverride;

  @override
  Future<String> groupLeftNotice({required String displayName}) {
    _record('groupLeftNotice', displayName);
    final override = groupLeftNoticeOverride;
    if (override != null) return override(displayName);
    return Future.value('Left group "$displayName".');
  }

  Future<String> Function(String error)? groupLeaveFailedNoticeOverride;

  @override
  Future<String> groupLeaveFailedNotice({required String error}) {
    _record('groupLeaveFailedNotice', error);
    final override = groupLeaveFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to leave group: $error');
  }

  Future<String> Function()? messageBodyEmptyNoticeOverride;

  @override
  Future<String> messageBodyEmptyNotice() {
    _record('messageBodyEmptyNotice');
    final override = messageBodyEmptyNoticeOverride;
    if (override != null) return override();
    return Future.value('Message body cannot be empty');
  }

  Future<String> Function()? noMessagesYetPlaceholderOverride;
  @override
  Future<String> noMessagesYetPlaceholder() {
    _record('noMessagesYetPlaceholder');
    final override = noMessagesYetPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No messages yet. Send one!');
  }

  @override
  String? noMessagesYetPlaceholderSync() => noMessagesYetFallback();

  Future<String> Function()? serviceNotRunningPlaceholderOverride;
  @override
  Future<String> serviceNotRunningPlaceholder() {
    _record('serviceNotRunningPlaceholder');
    final override = serviceNotRunningPlaceholderOverride;
    if (override != null) return override();
    return Future.value('Start the service to chat.');
  }

  @override
  String? serviceNotRunningPlaceholderSync() => serviceNotRunningFallback();

  Future<String> Function()? offlineLabelOverride;
  @override
  Future<String> offlineLabel() {
    _record('offlineLabel');
    final override = offlineLabelOverride;
    if (override != null) return override();
    return Future.value('Offline');
  }

  @override
  String? offlineLabelSync() => offlineFallback();

  Future<String> Function()? noSharesYetPlaceholderOverride;
  @override
  Future<String> noSharesYetPlaceholder() {
    _record('noSharesYetPlaceholder');
    final override = noSharesYetPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No shares yet.');
  }

  @override
  String? noSharesYetPlaceholderSync() => noSharesYetFallback();

  @override
  Future<String> emptyGroupListPlaceholder() =>
      Future.value('No groups yet. Create or join one!');

  @override
  String? emptyGroupListPlaceholderSync() =>
      emptyGroupListPlaceholderFallback();

  @override
  Future<String> noContactsYetPlaceholder() =>
      Future.value(noContactsYetFallback());

  @override
  String? noContactsYetPlaceholderSync() => noContactsYetFallback();

  @override
  Future<String> noContactsMatchPlaceholder() =>
      Future.value(noContactsMatchFallback());

  @override
  String? noContactsMatchPlaceholderSync() => noContactsMatchFallback();

  @override
  Future<String> noFriendsYetPlaceholder() => Future.value('No friends yet.');
  @override
  String? noFriendsYetPlaceholderSync() => noFriendsYetFallback();

  @override
  Future<String> noPendingFriendRequestsPlaceholder() =>
      Future.value('No pending friend requests.');
  @override
  String? noPendingFriendRequestsPlaceholderSync() =>
      noPendingFriendRequestsFallback();

  @override
  Future<String> noDiscoveredPeersPlaceholder() =>
      Future.value('No discovered peers.');
  @override
  String? noDiscoveredPeersPlaceholderSync() => noDiscoveredPeersFallback();

  Future<String> Function({required bool searchActive})?
  contactsEmptyPlaceholderOverride;
  String? Function({required bool searchActive})?
  contactsEmptyPlaceholderSyncOverride;

  @override
  Future<String> contactsEmptyPlaceholder({required bool searchActive}) {
    _record('contactsEmptyPlaceholder', '$searchActive');
    final override = contactsEmptyPlaceholderOverride;
    if (override != null) return override(searchActive: searchActive);
    return Future.value(
      searchActive ? 'No contacts match.' : 'No contacts yet.',
    );
  }

  @override
  String? contactsEmptyPlaceholderSync({required bool searchActive}) {
    final syncOverride = contactsEmptyPlaceholderSyncOverride;
    if (syncOverride != null) return syncOverride(searchActive: searchActive);
    return searchActive ? noContactsMatchFallback() : noContactsYetFallback();
  }

  Future<String> Function()? noShareManifestPlaceholderOverride;
  @override
  Future<String> noShareManifestPlaceholder() {
    _record('noShareManifestPlaceholder');
    final override = noShareManifestPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No manifest yet.');
  }

  @override
  String? noShareManifestPlaceholderSync() =>
      noShareManifestPlaceholderFallback();

  Future<String> Function()? shareManifestEmptyPlaceholderOverride;
  @override
  Future<String> shareManifestEmptyPlaceholder() {
    _record('shareManifestEmptyPlaceholder');
    final override = shareManifestEmptyPlaceholderOverride;
    if (override != null) return override();
    return Future.value('The manifest is empty.');
  }

  @override
  String? shareManifestEmptyPlaceholderSync() =>
      shareManifestEmptyPlaceholderFallback();

  Future<String> Function()? noShareGrantsPlaceholderOverride;
  @override
  Future<String> noShareGrantsPlaceholder() {
    _record('noShareGrantsPlaceholder');
    final override = noShareGrantsPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No explicit grants.');
  }

  @override
  String? noShareGrantsPlaceholderSync() => noShareGrantsPlaceholderFallback();

  Future<String> Function()? shareNetworkNoPeersPlaceholderOverride;
  @override
  Future<String> shareNetworkNoPeersPlaceholder() {
    _record('shareNetworkNoPeersPlaceholder');
    final override = shareNetworkNoPeersPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No connected peers. Network actions need a peer.');
  }

  Future<String> Function()? shareDiscoveryNoPeersPlaceholderOverride;
  @override
  Future<String> shareDiscoveryNoPeersPlaceholder() {
    _record('shareDiscoveryNoPeersPlaceholder');
    final override = shareDiscoveryNoPeersPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No connected peers. Discovery needs a peer.');
  }

  Future<String> Function()? shareDiscoveryNoOffersPlaceholderOverride;
  @override
  Future<String> shareDiscoveryNoOffersPlaceholder() {
    _record('shareDiscoveryNoOffersPlaceholder');
    final override = shareDiscoveryNoOffersPlaceholderOverride;
    if (override != null) return override();
    return Future.value(
      'No offers received yet. Search a peer to see its shares.',
    );
  }

  Future<String> Function()? shareLocalRootNotBoundOverride;
  @override
  Future<String> shareLocalRootNotBound() {
    _record('shareLocalRootNotBound');
    final override = shareLocalRootNotBoundOverride;
    if (override != null) return override();
    return Future.value('Not bound on this device');
  }

  Future<String> Function({required bool hasDiscoveredOffers})?
  emptySharesHintNeutralOverride;
  @override
  Future<String> emptySharesHintNeutral({required bool hasDiscoveredOffers}) {
    _record('emptySharesHintNeutral', {
      'hasDiscoveredOffers': hasDiscoveredOffers,
    });
    final override = emptySharesHintNeutralOverride;
    if (override != null) {
      return override(hasDiscoveredOffers: hasDiscoveredOffers);
    }
    return Future.value(
      hasDiscoveredOffers
          ? 'Create a private share or accept a discovered offer.'
          : 'Create a private share or wait for a peer to offer one.',
    );
  }

  @override
  String? emptySharesHintNeutralSync({required bool hasDiscoveredOffers}) =>
      emptySharesHintNeutralFallback(hasDiscoveredOffers: hasDiscoveredOffers);

  Future<String> Function({required String notice})?
  shareLastEventLabelOverride;
  @override
  Future<String> shareLastEventLabel({required String notice}) {
    _record('shareLastEventLabel', {'notice': notice});
    final override = shareLastEventLabelOverride;
    if (override != null) return override(notice: notice);
    return Future.value('Last event: $notice');
  }

  @override
  String? shareLastEventLabelSync({required String notice}) =>
      shareLastEventLabelFallback(notice);

  Future<String> Function()? noDmMessagesPlaceholderOverride;
  @override
  Future<String> noDmMessagesPlaceholder() {
    _record('noDmMessagesPlaceholder');
    final override = noDmMessagesPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No messages with this peer.');
  }

  @override
  String? noDmMessagesPlaceholderSync() => noDmMessagesFallback();

  Future<String> Function()? noGroupMessagesPlaceholderOverride;
  @override
  Future<String> noGroupMessagesPlaceholder() {
    _record('noGroupMessagesPlaceholder');
    final override = noGroupMessagesPlaceholderOverride;
    if (override != null) return override();
    return Future.value('No messages in this group yet.');
  }

  @override
  String? noGroupMessagesPlaceholderSync() => noGroupMessagesFallback();

  Future<String?> Function({required int count})? unreadCountLabelOverride;
  @override
  Future<String?> unreadCountLabel({required int count}) {
    _record('unreadCountLabel', {'count': count});
    final override = unreadCountLabelOverride;
    if (override != null) return override(count: count);
    if (count <= 0) return Future<String?>.value(null);
    final label = count == 1 ? '1 new message' : '$count new messages';
    return Future<String?>.value(label);
  }

  Future<String> Function({required int count})? messagesCopiedNoticeOverride;
  @override
  Future<String> messagesCopiedNotice({required int count}) {
    _record('messagesCopiedNotice', {'count': count});
    final override = messagesCopiedNoticeOverride;
    if (override != null) return override(count: count);
    final label = count == 1 ? '1 message copied' : '$count messages copied';
    return Future.value(label);
  }

  Future<String> Function()? logsEmptyNoticeOverride;
  @override
  Future<String> logsEmptyNotice() {
    _record('logsEmptyNotice');
    final override = logsEmptyNoticeOverride;
    if (override != null) return override();
    return Future.value('No logs yet');
  }

  Future<String> Function()? logsNothingToCopyNoticeOverride;
  @override
  Future<String> logsNothingToCopyNotice() {
    _record('logsNothingToCopyNotice');
    final override = logsNothingToCopyNoticeOverride;
    if (override != null) return override();
    return Future.value('No logs to copy');
  }

  Future<String> Function()? logsCopiedNoticeOverride;
  @override
  Future<String> logsCopiedNotice() {
    _record('logsCopiedNotice');
    final override = logsCopiedNoticeOverride;
    if (override != null) return override();
    return Future.value('Logs copied to clipboard');
  }

  Future<String> Function()? logsCopyFailedNoticeOverride;
  @override
  Future<String> logsCopyFailedNotice() {
    _record('logsCopyFailedNotice');
    final override = logsCopyFailedNoticeOverride;
    if (override != null) return override();
    return Future.value('Failed to copy logs');
  }

  Future<String> Function()? logsClearFailedNoticeOverride;
  @override
  Future<String> logsClearFailedNotice() {
    _record('logsClearFailedNotice');
    final override = logsClearFailedNoticeOverride;
    if (override != null) return override();
    return Future.value('Failed to clear logs');
  }

  Future<String> Function()? messagesCopyFailedNoticeOverride;
  @override
  Future<String> messagesCopyFailedNotice() {
    _record('messagesCopyFailedNotice');
    final override = messagesCopyFailedNoticeOverride;
    if (override != null) return override();
    return Future.value('Failed to copy messages');
  }

  Future<String> Function(String error)? dmSendFailedNoticeOverride;

  @override
  Future<String> dmSendFailedNotice({required String error}) {
    _record('dmSendFailedNotice', error);
    final override = dmSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to send DM: $error');
  }

  Future<String> Function(String error)? groupSendFailedNoticeOverride;

  @override
  Future<String> groupSendFailedNotice({required String error}) {
    _record('groupSendFailedNotice', error);
    final override = groupSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to send group message: $error');
  }

  Future<String> Function(String error)?
  groupAttachmentSendFailedNoticeOverride;

  @override
  Future<String> groupAttachmentSendFailedNotice({required String error}) {
    _record('groupAttachmentSendFailedNotice', error);
    final override = groupAttachmentSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to send group attachment: $error');
  }

  Future<String> Function(String error)? dmAttachmentSendFailedNoticeOverride;

  @override
  Future<String> dmAttachmentSendFailedNotice({required String error}) {
    _record('dmAttachmentSendFailedNotice', error);
    final override = dmAttachmentSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to send DM attachment: $error');
  }

  Future<String> Function(String error)? broadcastSendFailedNoticeOverride;

  @override
  Future<String> broadcastSendFailedNotice({required String error}) {
    _record('broadcastSendFailedNotice', error);
    final override = broadcastSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to send broadcast: $error');
  }

  Future<String> Function(String error)?
  broadcastAttachmentSendFailedNoticeOverride;

  @override
  Future<String> broadcastAttachmentSendFailedNotice({required String error}) {
    _record('broadcastAttachmentSendFailedNotice', error);
    final override = broadcastAttachmentSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to send broadcast attachment: $error');
  }

  Future<String> Function(String error)? callStartFailedNoticeOverride;
  @override
  Future<String> callStartFailedNotice({required String error}) {
    _record('callStartFailedNotice', error);
    final override = callStartFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to start call: $error');
  }

  Future<String> Function(String error)? deviceIntroSendFailedNoticeOverride;
  @override
  Future<String> deviceIntroSendFailedNotice({required String error}) {
    _record('deviceIntroSendFailedNotice', error);
    final override = deviceIntroSendFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to send device intro: $error');
  }

  Future<String> Function(String label)? deviceIntroSentNoticeOverride;
  @override
  Future<String> deviceIntroSentNotice({required String label}) {
    _record('deviceIntroSentNotice', label);
    final override = deviceIntroSentNoticeOverride;
    if (override != null) return override(label);
    return Future.value('Device intro sent to $label');
  }

  Future<String> Function(String error)? messageEditFailedNoticeOverride;

  @override
  Future<String> messageEditFailedNotice({required String error}) {
    _record('messageEditFailedNotice', error);
    final override = messageEditFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not edit message: $error');
  }

  Future<String> Function(String error)? messageDeleteFailedNoticeOverride;

  @override
  Future<String> messageDeleteFailedNotice({required String error}) {
    _record('messageDeleteFailedNotice', error);
    final override = messageDeleteFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not delete message: $error');
  }

  Future<String> Function(int deleted, int failed)?
  messageDeleteSummaryNoticeOverride;

  @override
  Future<String> messageDeleteSummaryNotice({
    required int deleted,
    required int failed,
  }) {
    _record('messageDeleteSummaryNotice', '$deleted:$failed');
    final override = messageDeleteSummaryNoticeOverride;
    if (override != null) return override(deleted, failed);
    final noun = deleted == 1 ? 'message' : 'messages';
    final summary = 'Deleted $deleted sent $noun on this device';
    if (failed == 0) return Future.value(summary);
    return Future.value('$summary; $failed failed');
  }

  @override
  Future<String> deleteMessageConfirmTitle({required int count}) =>
      Future.value(count == 1 ? 'Delete message?' : 'Delete $count messages?');

  @override
  Future<String> deleteMessageConfirmBody() => Future.value(
    'This hides the message only on this device. Other people keep their copies; no retraction is sent.',
  );

  @override
  Future<String> deleteMessageConfirmButton() => Future.value('Delete');

  Future<String> Function()? deleteMessageCancelButtonOverride;
  @override
  Future<String> deleteMessageCancelButton() {
    _record('deleteMessageCancelButton');
    final override = deleteMessageCancelButtonOverride;
    if (override != null) return override();
    return Future.value('Cancel');
  }

  Future<String> Function({required String name})?
  shareDeleteConfirmTitleOverride;
  @override
  Future<String> shareDeleteConfirmTitle({required String name}) {
    _record('shareDeleteConfirmTitle', name);
    final override = shareDeleteConfirmTitleOverride;
    if (override != null) return override(name: name);
    return Future.value('Delete share "$name"?');
  }

  Future<String> Function()? shareDeleteConfirmBodyOverride;
  @override
  Future<String> shareDeleteConfirmBody() {
    _record('shareDeleteConfirmBody');
    final override = shareDeleteConfirmBodyOverride;
    if (override != null) return override();
    return Future.value(
      'This removes the share, its entries and grants from this device. Files in the bound folder and stored blobs are kept; peers that already accepted the share keep their copy.',
    );
  }

  Future<String> Function({required String displayName})?
  groupLeaveConfirmTitleOverride;
  @override
  Future<String> groupLeaveConfirmTitle({required String displayName}) {
    _record('groupLeaveConfirmTitle', displayName);
    final override = groupLeaveConfirmTitleOverride;
    if (override != null) return override(displayName: displayName);
    return Future.value('Leave group "$displayName"?');
  }

  Future<String> Function()? groupLeaveConfirmBodyOverride;
  @override
  Future<String> groupLeaveConfirmBody() {
    _record('groupLeaveConfirmBody');
    final override = groupLeaveConfirmBodyOverride;
    if (override != null) return override();
    return Future.value(
      'This deletes the group and its history from this device. Other members keep their copy.',
    );
  }

  Future<String> Function()? groupLeaveConfirmButtonOverride;
  @override
  Future<String> groupLeaveConfirmButton() {
    _record('groupLeaveConfirmButton');
    final override = groupLeaveConfirmButtonOverride;
    if (override != null) return override();
    return Future.value('Leave');
  }

  @override
  Future<String> groupLeaveMenuLabel() async => 'Leave group…';

  @override
  Future<String> friendRequestsSectionLabel({required int count}) async =>
      'Friend requests ($count)';
  @override
  String? friendRequestsSectionLabelSync({required int count}) =>
      friendRequestsSectionLabelFallback(count);

  @override
  Future<String> friendsSectionLabel({required int count}) async =>
      'Friends ($count)';
  @override
  String? friendsSectionLabelSync({required int count}) =>
      friendsSectionLabelFallback(count);

  @override
  Future<String> discoveredPeersSectionLabel({required int count}) async =>
      'Discovered peers ($count)';
  @override
  String? discoveredPeersSectionLabelSync({required int count}) =>
      discoveredPeersSectionLabelFallback(count);

  Future<String> Function(String error)? shareDeleteFailedNoticeOverride;

  @override
  Future<String> shareDeleteFailedNotice({required String error}) {
    _record('shareDeleteFailedNotice', error);
    final override = shareDeleteFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not delete share: $error');
  }

  Future<String> Function(String name)? shareDeletedNoticeOverride;

  @override
  Future<String> shareDeletedNotice({required String name}) {
    _record('shareDeletedNotice', name);
    final override = shareDeletedNoticeOverride;
    if (override != null) return override(name);
    return Future.value('Share deleted: $name');
  }

  Future<String> Function(String error)? shareCreateFailedNoticeOverride;

  @override
  Future<String> shareCreateFailedNotice({required String error}) {
    _record('shareCreateFailedNotice', error);
    final override = shareCreateFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not create share: $error');
  }

  Future<String> Function(String name)? shareCreatedNoticeOverride;

  @override
  Future<String> shareCreatedNotice({required String name}) {
    _record('shareCreatedNotice', name);
    final override = shareCreatedNoticeOverride;
    if (override != null) return override(name);
    return Future.value('Share created: $name');
  }

  Future<String> Function(String error)? shareBindFolderFailedNoticeOverride;

  @override
  Future<String> shareBindFolderFailedNotice({required String error}) {
    _record('shareBindFolderFailedNotice', error);
    final override = shareBindFolderFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not bind share folder: $error');
  }

  Future<String> Function(String error)? shareClearFolderFailedNoticeOverride;

  @override
  Future<String> shareClearFolderFailedNotice({required String error}) {
    _record('shareClearFolderFailedNotice', error);
    final override = shareClearFolderFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not clear share folder: $error');
  }

  Future<String> Function(String error)? shareSnapshotFailedNoticeOverride;

  @override
  Future<String> shareSnapshotFailedNotice({required String error}) {
    _record('shareSnapshotFailedNotice', error);
    final override = shareSnapshotFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not snapshot share folder: $error');
  }

  Future<String> Function(String error)? shareAddFilesFailedNoticeOverride;

  @override
  Future<String> shareAddFilesFailedNotice({required String error}) {
    _record('shareAddFilesFailedNotice', error);
    final override = shareAddFilesFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Could not add share file: $error');
  }

  Future<String> Function()? shareBindFolderRequiredNoticeOverride;

  @override
  Future<String> shareBindFolderRequiredNotice() {
    _record('shareBindFolderRequiredNotice');
    final override = shareBindFolderRequiredNoticeOverride;
    if (override != null) return override();
    return Future.value('Bind a local folder before taking a snapshot.');
  }

  Future<String> Function()? shareUploadNoBytesNoticeOverride;

  @override
  Future<String> shareUploadNoBytesNotice() {
    _record('shareUploadNoBytesNotice');
    final override = shareUploadNoBytesNoticeOverride;
    if (override != null) return override();
    return Future.value('No bytes to upload.');
  }

  Future<String> Function(String error)? sharePickFolderFailedNoticeOverride;

  @override
  Future<String> sharePickFolderFailedNotice({required String error}) {
    _record('sharePickFolderFailedNotice', error);
    final override = sharePickFolderFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to pick folder: $error');
  }

  Future<String> Function(String error)? sharePickFilesFailedNoticeOverride;

  @override
  Future<String> sharePickFilesFailedNotice({required String error}) {
    _record('sharePickFilesFailedNotice', error);
    final override = sharePickFilesFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to pick files: $error');
  }

  Future<String> Function(String error)? shareUploadFileFailedNoticeOverride;

  @override
  Future<String> shareUploadFileFailedNotice({required String error}) {
    _record('shareUploadFileFailedNotice', error);
    final override = shareUploadFileFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Failed to upload file: $error');
  }

  Future<String> Function(String error)? sharePublishFailedNoticeOverride;

  @override
  Future<String> sharePublishFailedNotice({required String error}) {
    _record('sharePublishFailedNotice', error);
    final override = sharePublishFailedNoticeOverride;
    if (override != null) return override(error);
    return Future.value('Publish failed: $error');
  }

  Future<String> Function()? shareInitialRevisionNoPreviousNoticeOverride;

  @override
  Future<String> shareInitialRevisionNoPreviousNotice() {
    _record('shareInitialRevisionNoPreviousNotice');
    final override = shareInitialRevisionNoPreviousNoticeOverride;
    if (override != null) return override();
    return Future.value(
      'The initial revision has no previous version to publish.',
    );
  }

  Future<String> Function()? shareManifestRefreshRequiredNoticeOverride;

  @override
  Future<String> shareManifestRefreshRequiredNotice() {
    _record('shareManifestRefreshRequiredNotice');
    final override = shareManifestRefreshRequiredNoticeOverride;
    if (override != null) return override();
    return Future.value('No manifest received yet. Refresh before publishing.');
  }

  Future<String> Function()? sharePublishPeerRequiredNoticeOverride;

  @override
  Future<String> sharePublishPeerRequiredNotice() {
    _record('sharePublishPeerRequiredNotice');
    final override = sharePublishPeerRequiredNoticeOverride;
    if (override != null) return override();
    return Future.value('No connected peers. Publishing needs a peer.');
  }

  Future<String> Function()? shareRenamePeerRequiredNoticeOverride;

  @override
  Future<String> shareRenamePeerRequiredNotice() {
    _record('shareRenamePeerRequiredNotice');
    final override = shareRenamePeerRequiredNoticeOverride;
    if (override != null) return override();
    return Future.value('Select a connected peer before renaming.');
  }

  Future<String> Function(String shareId)?
  shareManifestStaleForPublishNoticeOverride;

  @override
  Future<String> shareManifestStaleForPublishNotice({required String shareId}) {
    _record('shareManifestStaleForPublishNotice', shareId);
    final override = shareManifestStaleForPublishNoticeOverride;
    if (override != null) return override(shareId);
    return Future.value(
      'Manifest is stale for $shareId. Refresh before publishing.',
    );
  }

  Future<String> Function()? shareManifestEmptyNoticeOverride;

  @override
  Future<String> shareManifestEmptyNotice() {
    _record('shareManifestEmptyNotice');
    final override = shareManifestEmptyNoticeOverride;
    if (override != null) return override();
    return Future.value('The manifest is empty; there is nothing to remove.');
  }

  Future<String> Function(int revision)? shareRevisionSubmittedNoticeOverride;

  @override
  Future<String> shareRevisionSubmittedNotice({required int revision}) {
    _record('shareRevisionSubmittedNotice', revision);
    final override = shareRevisionSubmittedNoticeOverride;
    if (override != null) return override(revision);
    return Future.value(
      'Submitted revision $revision; the owner may still reject it.',
    );
  }

  Future<String> Function()? sharePublishSelectFilesHintOverride;

  @override
  Future<String> sharePublishSelectFilesHint() {
    _record('sharePublishSelectFilesHint');
    final override = sharePublishSelectFilesHintOverride;
    if (override != null) return override();
    return Future.value("Select files to remove from the owner's manifest:");
  }

  Future<String> Function({required String kind, required bool publicWrite})?
  shareVisibilityNoticeOverride;

  @override
  Future<String> shareVisibilityNotice({
    required String kind,
    required bool publicWrite,
  }) {
    _record('shareVisibilityNotice', {
      'kind': kind,
      'publicWrite': publicWrite,
    });
    final override = shareVisibilityNoticeOverride;
    if (override != null) return override(kind: kind, publicWrite: publicWrite);
    return Future.value(
      'Share is $kind (public write: ${publicWrite ? 'yes' : 'no'})',
    );
  }

  Future<String> Function({
    required String oldPath,
    required String newPath,
    required String peerId,
  })?
  shareRenameSubmittedNoticeOverride;

  @override
  Future<String> shareRenameSubmittedNotice({
    required String oldPath,
    required String newPath,
    required String peerId,
  }) {
    _record('shareRenameSubmittedNotice', {
      'oldPath': oldPath,
      'newPath': newPath,
      'peerId': peerId,
    });
    final override = shareRenameSubmittedNoticeOverride;
    if (override != null) {
      return override(oldPath: oldPath, newPath: newPath, peerId: peerId);
    }
    return Future.value('Renamed $oldPath to $newPath; submitted to $peerId');
  }

  Future<String> Function({required int revision, required String peerId})?
  shareSnapshotSubmittedNoticeOverride;

  @override
  Future<String> shareSnapshotSubmittedNotice({
    required int revision,
    required String peerId,
  }) {
    _record('shareSnapshotSubmittedNotice', {
      'revision': revision,
      'peerId': peerId,
    });
    final override = shareSnapshotSubmittedNoticeOverride;
    if (override != null) return override(revision: revision, peerId: peerId);
    return Future.value('Revision $revision submitted to $peerId');
  }

  Future<String> Function({required int count, required String peerId})?
  shareDeletionSubmittedNoticeOverride;

  @override
  Future<String> shareDeletionSubmittedNotice({
    required int count,
    required String peerId,
  }) {
    _record('shareDeletionSubmittedNotice', {'count': count, 'peerId': peerId});
    final override = shareDeletionSubmittedNoticeOverride;
    if (override != null) return override(count: count, peerId: peerId);
    final noun = count == 1 ? 'file' : 'files';
    return Future.value('Deletion of $count $noun submitted to $peerId');
  }

  Future<String> Function({required String peerId})?
  shareManifestRequestedNoticeOverride;
  @override
  Future<String> shareManifestRequestedNotice({required String peerId}) {
    _record('shareManifestRequestedNotice', {'peerId': peerId});
    final override = shareManifestRequestedNoticeOverride;
    if (override != null) return override(peerId: peerId);
    return Future.value('Manifest requested from $peerId');
  }

  Future<String> Function({required String error})?
  shareManifestRequestFailedNoticeOverride;
  @override
  Future<String> shareManifestRequestFailedNotice({required String error}) {
    _record('shareManifestRequestFailedNotice', {'error': error});
    final override = shareManifestRequestFailedNoticeOverride;
    if (override != null) return override(error: error);
    return Future.value('Could not request share manifest: $error');
  }

  Future<String> Function({required String peerId})?
  shareReadvertisedNoticeOverride;
  @override
  Future<String> shareReadvertisedNotice({required String peerId}) {
    _record('shareReadvertisedNotice', {'peerId': peerId});
    final override = shareReadvertisedNoticeOverride;
    if (override != null) return override(peerId: peerId);
    return Future.value('Share re-advertised to $peerId');
  }

  Future<String> Function({required String error})?
  shareReadvertiseFailedNoticeOverride;
  @override
  Future<String> shareReadvertiseFailedNotice({required String error}) {
    _record('shareReadvertiseFailedNotice', {'error': error});
    final override = shareReadvertiseFailedNoticeOverride;
    if (override != null) return override(error: error);
    return Future.value('Could not re-advertise share: $error');
  }

  Future<String> Function({required String error})?
  shareOfferBuildFailedNoticeOverride;
  @override
  Future<String> shareOfferBuildFailedNotice({required String error}) {
    _record('shareOfferBuildFailedNotice', {'error': error});
    final override = shareOfferBuildFailedNoticeOverride;
    if (override != null) return override(error: error);
    return Future.value('Could not build share offer: $error');
  }

  Future<String> Function({required String peerId})?
  shareDiscoveryRequestedNoticeOverride;
  @override
  Future<String> shareDiscoveryRequestedNotice({required String peerId}) {
    _record('shareDiscoveryRequestedNotice', {'peerId': peerId});
    final override = shareDiscoveryRequestedNoticeOverride;
    if (override != null) return override(peerId: peerId);
    return Future.value('Share discovery requested from $peerId');
  }

  Future<String> Function({required String error})?
  shareDiscoveryRequestFailedNoticeOverride;
  @override
  Future<String> shareDiscoveryRequestFailedNotice({required String error}) {
    _record('shareDiscoveryRequestFailedNotice', {'error': error});
    final override = shareDiscoveryRequestFailedNoticeOverride;
    if (override != null) return override(error: error);
    return Future.value('Could not request share list: $error');
  }

  Future<String> Function({required String name, required String peerId})?
  shareDiscoveredAddedNoticeOverride;
  @override
  Future<String> shareDiscoveredAddedNotice({
    required String name,
    required String peerId,
  }) {
    _record('shareDiscoveredAddedNotice', {'name': name, 'peerId': peerId});
    final override = shareDiscoveredAddedNoticeOverride;
    if (override != null) return override(name: name, peerId: peerId);
    return Future.value('Added $name from $peerId');
  }

  Future<String> Function({required String error})?
  shareDiscoveredAddFailedNoticeOverride;
  @override
  Future<String> shareDiscoveredAddFailedNotice({required String error}) {
    _record('shareDiscoveredAddFailedNotice', {'error': error});
    final override = shareDiscoveredAddFailedNoticeOverride;
    if (override != null) return override(error: error);
    return Future.value('Could not add discovered share: $error');
  }

  Future<String> Function({required String error})?
  shareVisibilityChangeFailedNoticeOverride;

  @override
  Future<String> shareVisibilityChangeFailedNotice({required String error}) {
    _record('shareVisibilityChangeFailedNotice', error);
    final override = shareVisibilityChangeFailedNoticeOverride;
    if (override != null) return override(error: error);
    return Future.value('Could not change share visibility: $error');
  }

  Future<String> Function({required String error})?
  shareGrantSetFailedNoticeOverride;

  @override
  Future<String> shareGrantSetFailedNotice({required String error}) {
    _record('shareGrantSetFailedNotice', error);
    final override = shareGrantSetFailedNoticeOverride;
    if (override != null) return override(error: error);
    return Future.value('Could not set grant: $error');
  }

  Future<String> Function({required String userId, required String error})?
  shareGrantRevokeFailedNoticeOverride;

  @override
  Future<String> shareGrantRevokeFailedNotice({
    required String userId,
    required String error,
  }) {
    _record('shareGrantRevokeFailedNotice', [userId, error]);
    final override = shareGrantRevokeFailedNoticeOverride;
    if (override != null) return override(userId: userId, error: error);
    return Future.value('Could not revoke $userId: $error');
  }

  /// Rust-owned location helpers. Tests override these rather than formatting
  /// coordinates or URLs in Dart.
  Future<String> Function(LocationShareInput input)?
  buildLocationMessageOverride;
  Future<bool> Function(
    double startedAt,
    String mode,
    int? durationSecs,
    double now,
  )?
  locationSessionActiveOverride;
  Future<bool> Function(double? lastSentAt, double now, int intervalSecs)?
  locationSendDueOverride;

  @override
  Future<String> buildLocationMessage({required LocationShareInput input}) {
    _record('buildLocationMessage', input);
    final override = buildLocationMessageOverride;
    if (override != null) return override(input);
    throw UnimplementedError('set buildLocationMessageOverride in this test');
  }

  @override
  Future<bool> locationSessionActive({
    required double startedAt,
    required String mode,
    int? durationSecs,
    required double now,
  }) {
    _record('locationSessionActive', {
      'startedAt': startedAt,
      'mode': mode,
      'durationSecs': durationSecs,
      'now': now,
    });
    final override = locationSessionActiveOverride;
    if (override != null) return override(startedAt, mode, durationSecs, now);
    throw UnimplementedError('set locationSessionActiveOverride in this test');
  }

  @override
  Future<bool> locationSendDue({
    double? lastSentAt,
    required double now,
    required int intervalSecs,
  }) {
    _record('locationSendDue', {
      'lastSentAt': lastSentAt,
      'now': now,
      'intervalSecs': intervalSecs,
    });
    final override = locationSendDueOverride;
    if (override != null) return override(lastSentAt, now, intervalSecs);
    throw UnimplementedError('set locationSendDueOverride in this test');
  }

  /// Rust-owned location message / track / recipient helpers. Each call
  /// requires an override so a missing stub fails loudly in tests.
  String? Function(String content)? locationMessageUrlOverride;
  bool Function(double? lastQueryAt, double now, int intervalSecs)?
  locationQueryDueOverride;
  LocationDefaults Function()? getLocationDefaultsOverride;
  Future<void> Function(LocationDefaults input)? setLocationDefaultsOverride;
  List<LocationTrackPoint> Function(
    String peerId,
    String? fromText,
    String? toText,
  )?
  loadLocationTrackOverride;
  String Function(List<LocationTrackPoint> points, String deviceLabel)?
  locationGpxOverride;
  String? Function(List<LocationTrackPoint> points)? locationTrackUrlOverride;
  List<LocationTrackPointRow> Function(List<LocationTrackPoint> points)?
  locationTrackPointRowsOverride;
  List<LocationRecipient> Function()? listLocationRecipientsOverride;
  List<String> Function(
    List<String> selectedPeerIds,
    bool allDevices,
    String body,
  )?
  sendLocationToDevicesOverride;

  @override
  Future<String?> locationMessageUrl({required String content}) {
    _record('locationMessageUrl', content);
    final override = locationMessageUrlOverride;
    if (override != null) return Future.value(override(content));
    throw StateError('set locationMessageUrlOverride in this test');
  }

  @override
  Future<bool> locationQueryDue({
    double? lastQueryAt,
    required double now,
    required int intervalSecs,
  }) {
    _record('locationQueryDue', {
      'lastQueryAt': lastQueryAt,
      'now': now,
      'intervalSecs': intervalSecs,
    });
    final override = locationQueryDueOverride;
    if (override != null) {
      return Future.value(override(lastQueryAt, now, intervalSecs));
    }
    throw StateError('set locationQueryDueOverride in this test');
  }

  @override
  Future<LocationDefaults> getLocationDefaults() {
    _record('getLocationDefaults');
    final override = getLocationDefaultsOverride;
    if (override != null) return Future.value(override());
    throw StateError('set getLocationDefaultsOverride in this test');
  }

  @override
  Future<void> setLocationDefaults({required LocationDefaults input}) async {
    _record('setLocationDefaults', input);
    final override = setLocationDefaultsOverride;
    if (override == null) {
      throw StateError('set setLocationDefaultsOverride in this test');
    }
    await override(input);
  }

  @override
  Future<List<LocationTrackPoint>> loadLocationTrack({
    required String peerId,
    String? fromText,
    String? toText,
  }) {
    _record('loadLocationTrack', {
      'peerId': peerId,
      'fromText': fromText,
      'toText': toText,
    });
    final override = loadLocationTrackOverride;
    if (override != null) {
      return Future.value(override(peerId, fromText, toText));
    }
    throw StateError('set loadLocationTrackOverride in this test');
  }

  @override
  Future<String> locationGpx({
    required List<LocationTrackPoint> points,
    required String deviceLabel,
  }) {
    _record('locationGpx', {
      'points': points.length,
      'deviceLabel': deviceLabel,
    });
    final override = locationGpxOverride;
    if (override != null) return Future.value(override(points, deviceLabel));
    throw StateError('set locationGpxOverride in this test');
  }

  @override
  Future<String?> locationTrackUrl({required List<LocationTrackPoint> points}) {
    _record('locationTrackUrl', points.length);
    final override = locationTrackUrlOverride;
    if (override != null) return Future.value(override(points));
    throw StateError('set locationTrackUrlOverride in this test');
  }

  @override
  Future<List<LocationTrackPointRow>> locationTrackPointRows({
    required List<LocationTrackPoint> points,
  }) {
    _record('locationTrackPointRows', points.length);
    final override = locationTrackPointRowsOverride;
    if (override != null) return Future.value(override(points));
    throw StateError('set locationTrackPointRowsOverride in this test');
  }

  @override
  Future<List<LocationRecipient>> listLocationRecipients() {
    _record('listLocationRecipients');
    final override = listLocationRecipientsOverride;
    if (override != null) return Future.value(override());
    throw StateError('set listLocationRecipientsOverride in this test');
  }

  @override
  Future<List<String>> sendLocationToDevices({
    required List<String> selectedPeerIds,
    required bool allDevices,
    required String body,
  }) {
    _record('sendLocationToDevices', {
      'selectedPeerIds': selectedPeerIds,
      'allDevices': allDevices,
      'body': body,
    });
    final override = sendLocationToDevicesOverride;
    if (override != null) {
      return Future.value(override(selectedPeerIds, allDevices, body));
    }
    throw StateError('set sendLocationToDevicesOverride in this test');
  }

  @override
  Future<String?> getMyUserId() => throw UnimplementedError();

  @override
  Future<List<MobileDeviceInfo>> getUserDevices({required String userId}) =>
      throw UnimplementedError();

  @override
  Future<void> sendDeviceBindingIntro({required String peerId}) =>
      throw UnimplementedError();

  @override
  Future<void> acceptDeviceBinding({
    required String peerId,
    required Uint8List devicePubkey,
  }) => throw UnimplementedError();

  /// Returned by [getPeersWithStats] when set; otherwise the call throws.
  Future<List<PeerWithStats>> Function()? getPeersWithStatsOverride;

  @override
  Future<List<PeerWithStats>> getPeersWithStats() async {
    _record('getPeersWithStats');
    final override = getPeersWithStatsOverride;
    if (override == null) {
      throw UnimplementedError('set getPeersWithStatsOverride in this test');
    }
    return override();
  }

  /// Returned by [getContactsWithStats] when set; otherwise the call throws.
  Future<List<MobileContactRow>> Function()? getContactsWithStatsOverride;

  @override
  Future<List<MobileContactRow>> getContactsWithStats() async {
    _record('getContactsWithStats');
    final override = getContactsWithStatsOverride;
    if (override == null) {
      throw UnimplementedError('set getContactsWithStatsOverride in this test');
    }
    return override();
  }

  @override
  Future<List<ContactSortInput>> sortContacts({
    required List<ContactSortInput> contacts,
    required int sortColumn,
    required bool ascending,
  }) async {
    _record('sortContacts', contacts.length);
    final override = sortContactsOverride;
    // Rust owns contact ordering. The fake returns the rows unchanged unless an
    // override mirrors the real semantics (as `contact_list_test.dart` does).
    return override == null
        ? contacts
        : override(contacts, sortColumn, ascending);
  }

  /// Replaces Rust's canonical contact ordering in [sortContacts] when set.
  List<ContactSortInput> Function(
    List<ContactSortInput> contacts,
    int sortColumn,
    bool ascending,
  )?
  sortContactsOverride;

  Future<String?> Function({required List<String> peerIds, String? preferred})?
  selectConnectedPeerOverride;

  Future<List<String>> Function({required List<String> peerIds})?
  canonicalPeerIdsOverride;

  @override
  Future<List<String>> canonicalPeerIds({required List<String> peerIds}) async {
    _record('canonicalPeerIds', {'peerIds': peerIds});
    final override = canonicalPeerIdsOverride;
    if (override != null) return override(peerIds: peerIds);
    return (peerIds.toSet().toList()..sort());
  }

  @override
  Future<String?> selectConnectedPeer({
    required List<String> peerIds,
    String? preferred,
  }) async {
    _record('selectConnectedPeer', {
      'peerIds': peerIds,
      'preferred': preferred,
    });
    final override = selectConnectedPeerOverride;
    if (override != null) {
      return override(peerIds: peerIds, preferred: preferred);
    }
    return effectiveSharePeer(connectedShareActionPeerIds(peerIds), preferred);
  }

  @override
  Future<List<ContactFilterInput>> filterContacts({
    required List<ContactFilterInput> contacts,
    required String query,
  }) async {
    _record('filterContacts', contacts.length);
    final override = filterContactsOverride;
    if (override != null) return override(contacts, query);
    if (query.trim().isEmpty) return contacts;
    return contacts
        .where(
          (c) => contactFilterMatches(
            query: query,
            contactId: c.contactId,
            contactDisplayName: c.contactDisplayName,
            devicePeerIds: c.devicePeerIds,
            deviceDisplayNames: c.deviceDisplayNames,
          ),
        )
        .toList();
  }

  @override
  List<ContactFilterInput>? filterContactsSync({
    required List<ContactFilterInput> contacts,
    required String query,
  }) {
    _record('filterContactsSync', contacts.length);
    final override = filterContactsOverride;
    if (override != null) return override(contacts, query);
    if (query.trim().isEmpty) return contacts;
    return contacts
        .where(
          (c) => contactFilterMatches(
            query: query,
            contactId: c.contactId,
            contactDisplayName: c.contactDisplayName,
            devicePeerIds: c.devicePeerIds,
            deviceDisplayNames: c.deviceDisplayNames,
          ),
        )
        .toList();
  }

  @override
  List<String>? circuitListenAddrsSync({required List<String> listenAddrs}) {
    _record('circuitListenAddrsSync', listenAddrs.length);
    return listenAddrs.where((a) => a.contains('/p2p-circuit')).toList();
  }

  /// Replaces Rust's canonical contact filtering in [filterContacts] when set.
  List<ContactFilterInput> Function(
    List<ContactFilterInput> contacts,
    String query,
  )?
  filterContactsOverride;

  @override
  Future<String> startCall({required String peerId}) {
    final override = startCallOverride;
    return override != null
        ? override(peerId)
        : Future<String>.error(UnimplementedError());
  }

  Future<String> Function(String peerId)? startCallOverride;

  @override
  Future<void> sendCallSignal({
    required String peerId,
    required String callId,
    required String kind,
  }) => throw UnimplementedError();

  // --- Calls: Rust-owned media transport (recorded, no FFI) ---

  @override
  Future<void> startCallMedia({
    required String callId,
    required String peerId,
  }) async {
    _record('startCallMedia', (callId: callId, peerId: peerId));
  }

  @override
  Future<void> stopCallMedia() async {
    _record('stopCallMedia');
  }

  @override
  Future<void> sendCallMedia({
    required String callId,
    required List<int> pcm,
  }) async {
    _record('sendCallMedia', (callId: callId, pcm: pcm));
  }

  @override
  Future<void> setCallMediaMute({required bool muted}) async {
    _record('setCallMediaMute', muted);
  }

  // --- Versioned file shares (recorded; no FFI) ---

  /// Returned by [listShares] verbatim.
  List<MobileShare> Function()? listSharesOverride;

  /// Number of [listShares] calls, starting at 1. Tests can gate a specific
  /// read to model overlapping refreshes without a production-only seam.
  int listSharesCallCount = 0;

  /// Optional per-call gate held before [listShares] returns its rows.
  Future<void>? Function(int call)? listSharesGate;

  /// Per-call rows, used before [listSharesOverride] when set.
  List<MobileShare> Function(int call)? listSharesForCallOverride;

  /// Returned by [listShareGrants] and [loadShareManifest] when set.
  Future<List<MobileShareGrant>> Function(String shareId)?
  listShareGrantsOverride;
  Future<ShareManifest?> Function(String shareId)? loadShareManifestOverride;

  /// Overrides [deleteShare]; when unset it records the call and succeeds, so
  /// tests can drive the UI without a real share store.
  Future<void> Function(String shareId)? deleteShareOverride;

  /// Native folder actions record their arguments and delegate here when set.
  Future<MobileShare?> Function(String shareId)? getShareOverride;
  Future<void> Function(String shareId, String? root)? bindShareOverride;
  Future<ShareManifest> Function(String shareId, String root)?
  snapshotShareOverride;
  Future<ShareManifest> Function(
    String shareId,
    List<String> paths,
    bool allowSymlinks,
  )?
  addFilesToShareOverride;

  @override
  bool? isShareOwnerSync({required String ownerUserId, String? ownUserId}) =>
      isShareOwnerFallback(ownerUserId: ownerUserId, ownUserId: ownUserId);

  @override
  String? sharePublicWriteLabelSync({required bool publicWrite}) =>
      sharePublicWriteLabelFallback(publicWrite: publicWrite);

  @override
  String? shareKindLabelSync({required String kind}) =>
      shareKindLabelFallback(kind);

  @override
  String? shareModeLabelSync({required String mode}) =>
      shareModeLabelFallback(mode);

  @override
  String? shareLocalRootLabelSync({String? localRoot}) =>
      shareLocalRootLabelFallback(localRoot);

  @override
  String? shareListMetaSync({
    required String kind,
    required PlatformInt64 revision,
    required bool hasLocalRoot,
  }) => shareListMetaFallback(
    kind: kind,
    revision: revision.toInt(),
    hasLocalRoot: hasLocalRoot,
  );

  @override
  Future<List<MobileShare>> listShares() async {
    _record('listShares');
    final call = ++listSharesCallCount;
    final gate = listSharesGate?.call(call);
    if (gate != null) await gate;
    return listSharesForCallOverride?.call(call) ??
        listSharesOverride?.call() ??
        const [];
  }

  @override
  Future<MobileShare?> getShare(String shareId) async {
    _record('getShare', shareId);
    return getShareOverride?.call(shareId);
  }

  @override
  Future<MobileShare> createShare({required CreateShareParams params}) =>
      throw UnimplementedError();

  @override
  Future<void> bindShare({required BindShareParams params}) async {
    _record('bindShare', params);
    final override = bindShareOverride;
    if (override != null) await override(params.shareId, params.localRoot);
  }

  @override
  Future<void> deleteShare(String shareId) async {
    _record('deleteShare', shareId);
    final override = deleteShareOverride;
    if (override != null) await override(shareId);
  }

  @override
  Future<MobileShare> setShareVisibility({
    required String shareId,
    required String kind,
    required bool publicWrite,
  }) => throw UnimplementedError();

  @override
  Future<List<MobileShareGrant>> listShareGrants(String shareId) async {
    _record('listShareGrants', shareId);
    final override = listShareGrantsOverride;
    if (override == null) throw UnimplementedError();
    return override(shareId);
  }

  @override
  Future<void> setShareGrant({
    required String shareId,
    required String userId,
    required String mode,
  }) => throw UnimplementedError();

  @override
  Future<void> removeShareGrant({
    required String shareId,
    required String userId,
  }) => throw UnimplementedError();

  @override
  Future<ShareManifest?> loadShareManifest(String shareId) async {
    _record('loadShareManifest', shareId);
    final override = loadShareManifestOverride;
    if (override == null) throw UnimplementedError();
    return override(shareId);
  }

  @override
  Future<ShareManifest> reviseShareManifestForDeletion({
    required ReviseShareManifestForDeletionParams params,
  }) => throw UnimplementedError();

  @override
  Future<ShareManifest> reviseShareManifestForRename({
    required RenameShareManifestEntryParams params,
  }) => throw UnimplementedError();

  @override
  Future<void> saveShareManifest({
    required String shareId,
    required ShareManifest manifest,
  }) => throw UnimplementedError();

  @override
  Future<MobileShare> acceptShareOffer({required ShareOffer offer}) =>
      throw UnimplementedError();

  @override
  Future<List<({String peerId, ShareOffer offer})>> mergeDiscoveredShareRows({
    required List<({String peerId, ShareOffer offer})> rows,
    required String peerId,
    required ShareOffer offer,
  }) async {
    if (offer.shareId.isEmpty) return rows;
    final index = rows.indexWhere(
      (r) => r.peerId == peerId && r.offer.shareId == offer.shareId,
    );
    if (index < 0) return [...rows, (peerId: peerId, offer: offer)];
    return [
      for (var i = 0; i < rows.length; i++)
        if (i == index) (peerId: peerId, offer: offer) else rows[i],
    ];
  }

  @override
  Future<ShareManifest> snapshotShare({
    required String shareId,
    required String root,
  }) async {
    _record('snapshotShare', (shareId: shareId, root: root));
    final override = snapshotShareOverride;
    if (override != null) return override(shareId, root);
    throw UnimplementedError();
  }

  @override
  Future<ShareManifest> addFilesToShare({
    required String shareId,
    required List<String> paths,
    bool allowSymlinks = false,
  }) async {
    _record('addFilesToShare', (
      shareId: shareId,
      paths: paths,
      allowSymlinks: allowSymlinks,
    ));
    final override = addFilesToShareOverride;
    if (override != null) {
      return override(shareId, paths, allowSymlinks);
    }
    throw UnimplementedError(
      'addFilesToShare($shareId, $paths, allowSymlinks: $allowSymlinks)',
    );
  }

  Future<ShareManifest> Function(
    String shareId,
    String fileId,
    String path,
    String? mime,
  )?
  addUploadedFileToShareOverride;

  @override
  Future<ShareManifest> addUploadedFileToShare({
    required String shareId,
    required String fileId,
    required String path,
    String? mime,
  }) async {
    _record('addUploadedFileToShare', (
      shareId: shareId,
      fileId: fileId,
      path: path,
      mime: mime,
    ));
    final override = addUploadedFileToShareOverride;
    if (override != null) {
      return override(shareId, fileId, path, mime);
    }
    throw UnimplementedError(
      'addUploadedFileToShare($shareId, $fileId, $path)',
    );
  }

  Future<MobileAttachment> Function(Uint8List bytes, String name)?
  uploadBytesOverride;

  @override
  Future<MobileAttachment> uploadBytes(Uint8List bytes, String name) async {
    _record('uploadBytes', (bytes: bytes, name: name));
    final override = uploadBytesOverride;
    if (override != null) return override(bytes, name);
    throw UnimplementedError('uploadBytes($name)');
  }

  @override
  Future<void> requestPeerShares(String peerId) => throw UnimplementedError();

  @override
  Future<void> requestShareManifest({
    required String peerId,
    required String shareId,
  }) => throw UnimplementedError();

  @override
  Future<void> readvertiseShare({
    required String shareId,
    required String peerId,
  }) => throw UnimplementedError();

  @override
  Future<void> publishShareSnapshot({
    required String peerId,
    required PlatformInt64 baseRevision,
    required ShareManifest manifest,
  }) => throw UnimplementedError();
}
