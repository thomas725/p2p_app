import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

// PlatformInt64Util is frb's int<->i64 adapter (int on IO, BigInt on web);
// same ignore the generated files carry.
// ignore_for_file: invalid_use_of_internal_member

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show PlatformInt64, PlatformInt64Util;

import 'package:p2p_app_flutter/src/data/location_json.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/data/node_transport.dart';
import 'package:p2p_app_flutter/src/rust/connected.dart' show LastConnection;
import 'package:p2p_app_flutter/src/data/shares_json.dart';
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
import 'package:p2p_app_flutter/src/rust/network_config.dart';
import 'package:p2p_app_flutter/src/rust/reactions.dart';
import 'package:p2p_app_flutter/src/rust/theme.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/rust/settings.dart' show LocationDefaults;
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareManifest, ShareOffer;

/// Memoized Rust answer for a pure sync-render helper.
///
/// [load] is the async NodeApi method, so the memo populates through the
/// same deduped fetch that direct async callers use. A cold sync miss starts
/// that fetch in the background and returns `null` until it lands.
class _SyncMemo<T> {
  final Map<String, T> _cache = {};
  final Set<String> _warmupKeys = {};
  final Map<String, Future<T>> _inFlight = {};

  T? sync(String key, Future<T> Function() load) {
    final cached = _cache[key];
    if (cached != null) return cached;
    if (_warmupKeys.add(key)) {
      unawaited(() async {
        try {
          await load();
        } catch (_) {
          // Cold miss: Dart fallback stays active until next render.
        } finally {
          _warmupKeys.remove(key);
        }
      }());
    }
    return null;
  }

  Future<T> loadMemoized(String key, Future<T> Function() fetch) async {
    final cached = _cache[key];
    if (cached != null) return cached;
    final existing = _inFlight[key];
    if (existing != null) return await existing;
    final future = fetch().then((value) {
      _cache[key] = value;
      return value;
    });
    _inFlight[key] = future;
    try {
      return await future;
    } finally {
      _inFlight.remove(key);
    }
  }
}

/// [NodeApi] over a running `p2p_chat_server`: every call is one JSON
/// request frame on the WebSocket (`{id, method, params}` answered by
/// `{id, ok|err}`), attachment bytes go over `POST /api/upload`, and the
/// server pushes swarm events as `{"event": ...}` frames — this replaces
/// the client-side poll loop the in-process transport uses.
///
/// A dropped connection fails all in-flight calls; the next call lazily
/// reconnects (events pushed while disconnected are not replayed — screens
/// refresh on reconnect-worthy changes).
class HttpNodeApi implements NodeApi {
  HttpNodeApi({required Future<RemoteTransport> Function() connect})
    : _connect = connect;

  /// Connect to the node server serving this page (or [origin]). Auth is
  /// HTTP Basic: the browser holds the session cookie minted by the login and
  /// attaches it to both the WebSocket handshake and the attachment routes.
  factory HttpNodeApi.toServer({Uri? origin}) =>
      HttpNodeApi(connect: () => WsRemoteTransport.connect(origin: origin));

  final Future<RemoteTransport> Function() _connect;
  RemoteTransport? _transport;

  /// The single in-flight connection attempt, shared by concurrent callers
  /// (`startEventPump` + the first `_call`) so the transport's frames stream
  /// is listened to exactly once. Cleared on drop so reconnects re-run it.
  Future<void>? _connecting;
  StreamSubscription<String>? _framesSub;
  final Map<int, Completer<dynamic>> _pending = {};
  int _nextId = 0;
  void Function(SwarmEventJson event)? _onEvent;

  /// Memoized Rust answers for pure sync-render helpers. A memo hit is
  /// exactly Rust's answer (see the `*Sync` methods below).
  final _SyncMemo<String> _timeFormatMemo = _SyncMemo<String>();
  final _SyncMemo<ui.NameOrigin> _nameOriginMemo = _SyncMemo<ui.NameOrigin>();
  final _SyncMemo<String> _senderLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _quotedHeaderMemo = _SyncMemo<String>();
  final _SyncMemo<List<ContactFilterInput>> _contactFilterMemo =
      _SyncMemo<List<ContactFilterInput>>();
  final _SyncMemo<List<String>> _circuitListenAddrsMemo =
      _SyncMemo<List<String>>();
  final _SyncMemo<String> _editedMarkerMemo = _SyncMemo<String>();
  final _SyncMemo<String> _formatLogsMemo = _SyncMemo<String>();
  final _SyncMemo<String> _formatClipboardMemo = _SyncMemo<String>();
  final _SyncMemo<bool> _isShareOwnerMemo = _SyncMemo<bool>();
  final _SyncMemo<String> _sharePublicWriteLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _shareKindLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _shareModeLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _shareLocalRootLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _shareListMetaMemo = _SyncMemo<String>();
  final _SyncMemo<String> _dhtModeLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _dhtModeSubtitleMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noSharesYetPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _emptyGroupListPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noContactsYetPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noContactsMatchPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noShareManifestPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _shareManifestEmptyPlaceholderMemo =
      _SyncMemo<String>();
  final _SyncMemo<String> _noShareGrantsPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _emptySharesHintNeutralMemo = _SyncMemo<String>();
  final _SyncMemo<String> _shareLastEventLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noMessagesYetPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _serviceNotRunningPlaceholderMemo =
      _SyncMemo<String>();
  final _SyncMemo<String> _offlineLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noDmMessagesPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noGroupMessagesPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noFriendsYetPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _noPendingFriendRequestsPlaceholderMemo =
      _SyncMemo<String>();
  final _SyncMemo<String> _noDiscoveredPeersPlaceholderMemo =
      _SyncMemo<String>();
  final _SyncMemo<String> _contactsEmptyPlaceholderMemo = _SyncMemo<String>();
  final _SyncMemo<String> _friendRequestsSectionLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _friendsSectionLabelMemo = _SyncMemo<String>();
  final _SyncMemo<String> _discoveredPeersSectionLabelMemo =
      _SyncMemo<String>();
  String? _chatTopic;

  @override
  bool get isRemoteTransport => true;

  // ── Event pump ────────────────────────────────────────────────────────────

  @override
  void startEventPump(void Function(SwarmEventJson event) onEvent) {
    _onEvent = onEvent;
    // Eagerly (best-effort) establish the connection so pushed events flow
    // even before the first request; failures surface on the next _call.
    unawaited(_ensureConnected().catchError((Object _) {}));
  }

  @override
  void stopEventPump() {
    _onEvent = null;
  }

  // ── Wire plumbing ─────────────────────────────────────────────────────────

  Future<void> _ensureConnected() {
    if (_transport != null) return Future<void>.value();
    final pending = _connecting;
    if (pending != null) return pending;
    final attempt = _connectAndListen();
    _connecting = attempt;
    // A failed attempt must not poison future calls: clear the shared future
    // (the original still delivers the error to whoever awaited it).
    unawaited(
      attempt.catchError((Object _) {
        if (identical(_connecting, attempt)) _connecting = null;
      }),
    );
    return attempt;
  }

  Future<void> _connectAndListen() async {
    final transport = await _connect();
    _transport = transport;
    _framesSub = transport.frames.listen(
      _onFrame,
      onError: (Object _) => _dropConnection(transport),
      onDone: () => _dropConnection(transport),
    );
    await transport.ready;
  }

  void _onFrame(String raw) {
    dynamic decoded;
    try {
      decoded = jsonDecode(raw);
    } on FormatException {
      return; // Non-protocol frame: ignore rather than kill the stream.
    }
    if (decoded is! Map<String, dynamic>) return;
    final event = decoded['event'];
    if (event is Map<String, dynamic>) {
      _onEvent?.call(eventFromJson(event));
      return;
    }
    final completer = _pending.remove(decoded['id']);
    if (completer == null) return;
    final error = decoded['err'];
    if (error != null) {
      completer.completeError(Exception('node call failed: $error'));
    } else {
      completer.complete(decoded['ok']);
    }
  }

  void _dropConnection(RemoteTransport transport) {
    if (!identical(_transport, transport)) return;
    unawaited(_framesSub?.cancel());
    _framesSub = null;
    _transport = null;
    _connecting = null;
    for (final completer in _pending.values) {
      completer.completeError(Exception('connection to the node closed'));
    }
    _pending.clear();
  }

  /// One request/response round trip over the WebSocket. Method and param
  /// names mirror the FRB function names (see `src/web/methods.rs`).
  Future<dynamic> _call(String method, [Map<String, dynamic>? params]) async {
    await _ensureConnected();
    final transport = _transport;
    if (transport == null) {
      throw Exception('not connected to the node');
    }
    final id = ++_nextId;
    final completer = Completer<dynamic>();
    _pending[id] = completer;
    await transport.send(
      jsonEncode({'id': id, 'method': method, 'params': params ?? const {}}),
    );
    try {
      // Generous bound: local-node calls are fast, but a wedged server must
      // not hang a screen forever.
      return await completer.future.timeout(const Duration(seconds: 60));
    } on TimeoutException {
      _pending.remove(id);
      rethrow;
    }
  }

  Future<Map<String, dynamic>> _upload(
    RemoteTransport transport,
    Uint8List bytes,
    String? name,
  ) async {
    final body = await transport.upload(
      name: name ?? 'attachment',
      bytes: bytes,
    );
    return body['attachment'] as Map<String, dynamic>;
  }

  // ── JSON -> generated model conversion (camelCase wire per the Rust
  //    `serde(rename_all = "camelCase")` on the FRB-facing structs; the upload
  //    descriptor is the snake_case persisted `files::MessageAttachment` shape
  //    and is passed through to `saveOutgoing*` unchanged) ──────────────────

  static List<T> _list<T>(dynamic raw, T Function(dynamic) convert) =>
      (raw as List<dynamic>? ?? const <dynamic>[]).map(convert).toList();

  /// Reply snapshots use Rust's `serde(rename_all = "camelCase")` shape on the
  /// wire; a missing `replyTo` means an ordinary (non-reply) message.
  static ReplyRef? replyFromJson(dynamic raw) {
    if (raw == null) return null;
    final m = raw as Map<String, dynamic>;
    return ReplyRef(
      msgId: m['msgId'] as String,
      sender: m['sender'] as String,
      preview: m['preview'] as String,
    );
  }

  static Map<String, dynamic>? replyToJson(ReplyRef? reply) => reply == null
      ? null
      : {
          'msgId': reply.msgId,
          'sender': reply.sender,
          'preview': reply.preview,
        };

  /// `attachment` travels in both directions: messages carry the frb projection
  /// of the descriptor (camelCase, incl. Rust's `sizeLabel`), uploads hand back
  /// the server's snake_case `files::MessageAttachment` map, which
  /// `saveOutgoing*` accepts verbatim — so no Dart-side serializer exists.
  static MobileAttachment attachmentFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return MobileAttachment(
      fileId: m['fileId'] as String,
      name: m['name'] as String,
      size: PlatformInt64Util.from(m['size'] as int),
      sizeLabel: m['sizeLabel'] as String,
      chip: m['chip'] as String,
      mime: m['mime'] as String?,
    );
  }

  /// The inverse projection, used when a pure Rust helper needs the descriptor
  /// the browser already holds. `size` crosses the wire as a JSON number on
  /// both platforms (Dart's `int` on IO, `BigInt` on web).
  static Map<String, dynamic> attachmentToJson(MobileAttachment attachment) => {
    'fileId': attachment.fileId,
    'name': attachment.name,
    'size': attachment.size.toInt(),
    'sizeLabel': attachment.sizeLabel,
    'chip': attachment.chip,
    'mime': attachment.mime,
  };

  static ChatMessage chatMessageFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return ChatMessage(
      id: m['id'] as int,
      content: m['content'] as String,
      peerId: m['peerId'] as String?,
      origin: ChatMessageOrigin(
        isBroadcast: m['isBroadcast'] as bool,
        sent: m['sent'] as bool,
      ),
      targetPeer: m['targetPeer'] as String?,
      msgId: m['msgId'] as String?,
      replyTo: replyFromJson(m['replyTo']),
      sentAt: m['sentAt'] as String?,
      createdAt: m['createdAt'] as String,
      senderNickname: m['senderNickname'] as String?,
      attachment: m['attachment'] == null
          ? null
          : attachmentFromJson(m['attachment']),
      encrypted: m['encrypted'] as bool? ?? false,
      confirmed: m['confirmed'] as bool? ?? false,
      edited: m['edited'] as bool? ?? false,
      latency: m['latency'] as String?,
      reactions: reactionSummariesFromJson(m['reactions']),
    );
  }

  /// Decode a Rust-built search hit. Every display string (sender label,
  /// snippet, timestamp) is produced server-side; the web client only reads.
  static ChatSearchResult chatSearchResultFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return ChatSearchResult(
      messageId: m['messageId'] as int,
      isGroup: m['isGroup'] as bool? ?? false,
      groupId: m['groupId'] as String?,
      peerId: m['peerId'] as String?,
      senderLabel: m['senderLabel'] as String,
      snippet: m['snippet'] as String,
      timestamp: m['timestamp'] as String,
      sent: m['sent'] as bool? ?? false,
    );
  }

  /// Parse the aggregated reaction chips attached to a JSON message row. The
  /// canonical shape is produced by Rust (`ReactionSummary`), so the web client
  /// only decodes it; it never assembles counts or "mine" flags itself.
  static List<ReactionSummary> reactionSummariesFromJson(dynamic raw) {
    if (raw is! List) return const [];
    return raw
        .whereType<Map<String, dynamic>>()
        .map(
          (m) => ReactionSummary(
            emoji: m['emoji'] as String,
            count: (m['count'] as num).toInt(),
            mine: m['mine'] as bool? ?? false,
          ),
        )
        .toList();
  }

  static MobileGroup groupFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return MobileGroup(
      groupId: m['groupId'] as String,
      displayName: m['displayName'] as String,
      memberCount: PlatformInt64Util.from(m['memberCount'] as int),
      isPrivate: m['isPrivate'] as bool,
    );
  }

  static MobileGroupMessage groupMessageFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return MobileGroupMessage(
      id: m['id'] as int,
      content: m['content'] as String,
      peerId: m['peerId'] as String?,
      sent: m['sent'] as bool,
      confirmed: m['confirmed'] as bool? ?? false,
      edited: m['edited'] as bool? ?? false,
      msgId: m['msgId'] as String?,
      replyTo: replyFromJson(m['replyTo']),
      sentAt: m['sentAt'] as String?,
      createdAt: m['createdAt'] as String,
      senderNickname: m['senderNickname'] as String?,
      attachment: m['attachment'] == null
          ? null
          : attachmentFromJson(m['attachment']),
      reactions: reactionSummariesFromJson(m['reactions']),
    );
  }

  static MobilePeerStatus peerStatusFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return MobilePeerStatus(
      databaseUrl: m['databaseUrl'] as String,
      localPeerId: m['localPeerId'] as String,
      selfNickname: m['selfNickname'] as String?,
    );
  }

  static NetworkInterfaceInfo networkInterfaceFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return NetworkInterfaceInfo(
      name: m['name'] as String,
      mac: m['mac'] as String?,
      ipv4: _list(m['ipv4'], (item) => item as String),
      ipv6: _list(m['ipv6'], (item) => item as String),
      internal: m['internal'] as bool,
      heading: m['heading'] as String? ?? '',
      ipv4Summary: m['ipv4Summary'] as String? ?? '',
      ipv6Summary: m['ipv6Summary'] as String? ?? '',
    );
  }

  static NetworkDetails networkDetailsFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return NetworkDetails(
      interfaces: _list(m['interfaces'], networkInterfaceFromJson),
      listenAddrs: _list(m['listenAddrs'], (item) => item as String),
      externalAddrs: _list(m['externalAddrs'], (item) => item as String),
      externalCandidates: _list(
        m['externalCandidates'],
        (item) => item as String,
      ),
      reachability: m['reachability'] as String,
      natStatus: m['natStatus'] as String,
      natPublicAddr: m['natPublicAddr'] as String?,
      natProbeSuccesses: m['natProbeSuccesses'] as int,
      natProbeFailures: m['natProbeFailures'] as int,
      holePunchAttempts: m['holePunchAttempts'] as int,
      holePunchSuccesses: m['holePunchSuccesses'] as int,
      relayReservations: _list(
        m['relayReservations'],
        (item) => item as String,
      ),
      relayStatus: m['relayStatus'] as String,
      dhtMode: m['dhtMode'] as String,
      dhtConnected: m['dhtConnected'] as bool,
      dhtRoutingPeers: m['dhtRoutingPeers'] as int,
      dhtBootstrapSuccesses: m['dhtBootstrapSuccesses'] as int,
      dhtBootstrapFailures: m['dhtBootstrapFailures'] as int,
      dhtRoutingCacheHints: (m['dhtRoutingCacheHints'] as num?)?.toInt() ?? 0,
      dhtStatus: m['dhtStatus'] as String? ?? '',
      autonatStatus: m['autonatStatus'] as String? ?? '',
      holePunchStatus: m['holePunchStatus'] as String? ?? '',
      relaySummary: m['relaySummary'] as String? ?? '',
      dhtAnnouncementSummary: m['dhtAnnouncementSummary'] as String? ?? '',
      upnpSummary: m['upnpSummary'] as String? ?? '',
      upnpStatus: m['upnpStatus'] as String? ?? 'No UPnP activity',
      upnpMappings: _list(m['upnpMappings'], (item) => item as String),
      dhtAnnounced: m['dhtAnnounced'] as bool,
      dhtAnnounceStatus: m['dhtAnnounceStatus'] as String,
      dhtAnnounceAt: (m['dhtAnnounceAt'] as num?)?.toDouble(),
      candidatePublicDhtIps: _list(
        m['candidatePublicDhtIps'],
        (item) => item as String,
      ),
    );
  }

  static LastConnection? lastConnectionFromJson(dynamic raw) {
    if (raw == null) return null;
    final m = raw as Map<String, dynamic>;
    return LastConnection(
      peerId: m['peerId'] as String,
      label: m['label'] as String,
      timestamp: m['timestamp'] as String,
      display: m['display'] as String? ?? '',
    );
  }

  static PeerQuality peerQualityFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return PeerQuality(
      peerId: m['peerId'] as String,
      rttMs: (m['rttMs'] as num?)?.toDouble(),
      pingSuccesses: m['pingSuccesses'] as int,
      pingFailures: m['pingFailures'] as int,
      pingLoss: (m['pingLoss'] as num).toDouble(),
      rttLabel: m['rttLabel'] as String,
      lossLabel: m['lossLabel'] as String,
    );
  }

  static NetworkPeer networkPeerFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return NetworkPeer(
      id: m['id'] as int,
      kind: m['kind'] as String,
      multiaddr: m['multiaddr'] as String,
      createdAt: m['createdAt'] as String,
    );
  }

  static DirectInviteSummary directInviteSummaryFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return DirectInviteSummary(
      invite: m['invite'] as String,
      peerId: m['peerId'] as String,
      addresses: (m['addresses'] as List<dynamic>).cast<String>(),
      issuedAt: BigInt.from(m['issuedAt'] as num),
      expiresAt: BigInt.from(m['expiresAt'] as num),
    );
  }

  static DirectInviteAcceptResult directInviteAcceptResultFromJson(
    dynamic raw,
  ) {
    final m = raw as Map<String, dynamic>;
    return DirectInviteAcceptResult(
      peerId: m['peerId'] as String,
      addresses: (m['addresses'] as List<dynamic>).cast<String>(),
      notice: m['notice'] as String,
    );
  }

  static AppTheme appThemeFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return AppTheme(
      dark: m['dark'] as bool,
      accentName: m['accentName'] as String,
      accentArgb: m['accentArgb'] as int,
      accents: (m['accents'] as List<dynamic>)
          .map(
            (a) => AccentOption(
              name: (a as Map<String, dynamic>)['name'] as String,
              argb: a['argb'] as int,
            ),
          )
          .toList(),
    );
  }

  static MobileDeviceInfo deviceInfoFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return MobileDeviceInfo(
      claimId: m['claimId'] as String,
      userId: m['userId'] as String,
      peerId: m['peerId'] as String,
      displayName: m['displayName'] as String,
      devicePubkey: Uint8List.fromList(
        (m['devicePubkey'] as List<dynamic>).cast<int>(),
      ),
      boundAt: m['boundAt'] as String,
    );
  }

  static PeerWithStats peerWithStatsFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return PeerWithStats(
      peerId: m['peerId'] as String,
      displayName: m['displayName'] as String,
      firstSeen: m['firstSeen'] as String,
      lastSeen: m['lastSeen'] as String,
      nickname: m['nickname'] as String?,
      localNickname: m['localNickname'] as String?,
      dmCount: PlatformInt64Util.from(m['dmCount'] as int),
      broadcastSentToPeer: PlatformInt64Util.from(
        m['broadcastSentToPeer'] as int,
      ),
    );
  }

  static MobileContactDevice contactDeviceFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return MobileContactDevice(
      peerId: m['peerId'] as String,
      displayName: m['displayName'] as String,
      firstSeen: m['firstSeen'] as String,
      lastSeen: m['lastSeen'] as String,
      receivedNickname: m['receivedNickname'] as String?,
      localNickname: m['localNickname'] as String?,
    );
  }

  static MobileContactRow contactRowFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return MobileContactRow(
      contactId: m['contactId'] as String,
      isUser: m['isUser'] as bool,
      displayName: m['displayName'] as String,
      deviceCount: BigInt.from(m['deviceCount'] as int),
      deviceRows: _list(m['deviceRows'], contactDeviceFromJson),
      firstSeen: m['firstSeen'] as String,
      lastSeen: m['lastSeen'] as String,
      dmCount: PlatformInt64Util.from(m['dmCount'] as int),
      broadcastSentToPeer: PlatformInt64Util.from(
        m['broadcastSentToPeer'] as int,
      ),
    );
  }

  static ContactSortInput contactSortFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return ContactSortInput(
      contactId: m['contactId'] as String,
      displayName: m['displayName'] as String,
      lastSeen: m['lastSeen'] as String,
      firstSeen: m['firstSeen'] as String,
      dmCount: PlatformInt64Util.from(m['dmCount'] as int),
      broadcastSentToPeer: PlatformInt64Util.from(
        m['broadcastSentToPeer'] as int,
      ),
    );
  }

  static Map<String, dynamic> contactSortToJson(ContactSortInput row) => {
    'contactId': row.contactId,
    'displayName': row.displayName,
    'lastSeen': row.lastSeen,
    'firstSeen': row.firstSeen,
    'dmCount': row.dmCount.toInt(),
    'broadcastSentToPeer': row.broadcastSentToPeer.toInt(),
  };

  static Map<String, dynamic> contactFilterToJson(ContactFilterInput row) => {
    'contactId': row.contactId,
    'contactDisplayName': row.contactDisplayName,
    'devicePeerIds': row.devicePeerIds,
    'deviceDisplayNames': row.deviceDisplayNames,
  };

  static ContactFilterInput contactFilterFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    return ContactFilterInput(
      contactId: m['contactId'] as String,
      contactDisplayName: m['contactDisplayName'] as String,
      devicePeerIds: (m['devicePeerIds'] as List<dynamic>).cast<String>(),
      deviceDisplayNames: (m['deviceDisplayNames'] as List<dynamic>)
          .cast<String>(),
    );
  }

  static SwarmEventJson eventFromJson(dynamic raw) {
    final m = raw as Map<String, dynamic>;
    final pubkey = m['devicePubkey'];
    final audio = m['audio'];
    return SwarmEventJson(
      eventType: m['eventType'] as String,
      peerId: m['peerId'] as String?,
      content: m['content'] as String?,
      lastConnection: lastConnectionFromJson(m['lastConnection']),
      latency: m['latency'] as String?,
      nickname: m['nickname'] as String?,
      msgId: m['msgId'] as String?,
      replyTo: replyFromJson(m['replyTo']),
      attachment: m['attachment'] == null
          ? null
          : attachmentFromJson(m['attachment']),
      encrypted: m['encrypted'] as bool? ?? false,
      address: m['address'] as String?,
      groupId: m['groupId'] as String?,
      devicePubkey: pubkey == null
          ? null
          : Uint8List.fromList((pubkey as List<dynamic>).cast<int>()),
      // Rust sends Vec<i16> as a JSON int array; decode it exactly like the
      // native FRB transport's i16 list so `call_media` audio reaches the
      // call screen instead of being silently dropped on web.
      audio: audio == null
          ? null
          : Int16List.fromList((audio as List<dynamic>).cast<int>()),
      notification: notificationFromJson(m['notification']),
      notice: m['notice'] as String?,
      shareOffer: m['shareOffer'] == null
          ? null
          : shareOfferFromJson(m['shareOffer'] as Map<String, dynamic>),
    );
  }

  /// Rust-built notification payload (US-027/US-028). Kept here rather than
  /// in a util so both the event parser and the settings path share one
  /// decoder; the fields mirror the serde camelCase names exactly.
  static Notification? notificationFromJson(dynamic raw) {
    if (raw == null) return null;
    final m = raw as Map<String, dynamic>;
    return Notification(
      title: m['title'] as String,
      body: m['body'] as String,
      conversationKey: m['conversationKey'] as String,
      sound: m['sound'] as bool? ?? false,
      desktop: m['desktop'] as bool? ?? false,
    );
  }

  // ── Node lifecycle ────────────────────────────────────────────────────────

  @override
  Future<MobileInitStatus> initMobileDatabase({required String dbPath}) async {
    // The server owns its database; mirror the boot handshake without
    // touching its configuration.
    final status = await getMobilePeerStatus();
    return MobileInitStatus(
      databaseUrl: status.databaseUrl,
      localPeerId: status.localPeerId,
    );
  }

  @override
  Future<MobilePeerStatus> getMobilePeerStatus() async =>
      peerStatusFromJson(await _call('getMobilePeerStatus'));

  @override
  Future<int> getDhtRoutingCacheCount() async =>
      (await _call('getDhtRoutingCacheCount') as num).toInt();

  @override
  Future<NetworkDetails> getNetworkDetails() async =>
      networkDetailsFromJson(await _call('getNetworkDetails'));

  @override
  Future<LastConnection?> getLastConnection() async =>
      lastConnectionFromJson(await _call('getLastConnection'));

  @override
  Future<PeerQuality> getPeerQuality(String peerId) async =>
      peerQualityFromJson(await _call('getPeerQuality', {'peerId': peerId}));

  @override
  Future<String> startNode({required String dbPath}) async =>
      await _call('startNode', {'dbPath': dbPath}) as String;

  @override
  Future<String> startNodeAuto() async =>
      await _call('startNodeAuto') as String;

  @override
  Future<void> stopNode() => _call('stopNode');

  // ── Logs ──────────────────────────────────────────────────────────────────

  @override
  Future<List<String>> getLogs() async =>
      _list(await _call('getLogs'), (raw) => raw as String);

  @override
  Future<void> clearLogs() => _call('clearLogs');

  // ── Messages ──────────────────────────────────────────────────────────────

  @override
  Future<List<ChatMessage>> loadBroadcastMessages({required int limit}) async =>
      _list(
        await _call('loadBroadcastMessages', {'limit': limit}),
        chatMessageFromJson,
      );

  @override
  Future<int> getBroadcastUnreadCount() async =>
      await _call('getBroadcastUnreadCount') as int;

  @override
  Future<void> markBroadcastViewed() => _call('markBroadcastViewed');

  @override
  Future<List<ChatMessage>> loadDmMessages({
    required String peerId,
    required int limit,
  }) async => _list(
    await _call('loadDmMessages', {'peerId': peerId, 'limit': limit}),
    chatMessageFromJson,
  );

  @override
  Future<List<ChatSearchResult>> searchChatMessages({
    String? peerId,
    String? groupId,
    required String query,
    int limit = 100,
  }) async => _list(
    await _call('searchChatMessages', {
      'peerId': peerId,
      'groupId': groupId,
      'query': query,
      'limit': limit,
    }),
    chatSearchResultFromJson,
  );

  @override
  Future<String> exportChatTranscript({
    String? peerId,
    String? groupId,
    int limit = 1000,
  }) async =>
      (await _call('exportChatTranscript', {
            'peerId': peerId,
            'groupId': groupId,
            'limit': limit,
          }))
          as String;

  @override
  Future<void> deleteMessage({required int messageId, required bool isGroup}) =>
      _call('deleteMessage', {'messageId': messageId, 'isGroup': isGroup});

  @override
  Future<void> editMessage({
    required int messageId,
    required bool isGroup,
    required String content,
  }) => _call('editMessage', {
    'messageId': messageId,
    'isGroup': isGroup,
    'content': content,
  });

  @override
  Future<void> sendTyping({required String peerId, required bool isTyping}) =>
      _call('sendTyping', {'peerId': peerId, 'isTyping': isTyping});

  @override
  Future<List<ReactionSummary>> toggleReaction({
    required String msgId,
    required String emoji,
  }) async {
    final raw = await _call('toggleReaction', {'msgId': msgId, 'emoji': emoji});
    return reactionSummariesFromJson(raw);
  }

  @override
  Future<List<ReactionSummary>> getReactions({required String msgId}) async {
    final raw = await _call('getReactions', {'msgId': msgId});
    return reactionSummariesFromJson(raw);
  }

  @override
  Future<bool> validateEmoji({required String emoji}) async =>
      await _call('validateEmoji', {'emoji': emoji}) as bool;

  @override
  Future<List<String>> quickReactions() async =>
      _list(await _call('quickReactions'), (raw) => raw as String);

  @override
  Future<ChatMessage> saveOutgoingBroadcast({
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) async {
    Map<String, dynamic>? attachment;
    if (attachmentBytes != null) {
      await _ensureConnected();
      attachment = await _upload(_transport!, attachmentBytes, attachmentName);
    }
    return chatMessageFromJson(
      await _call('saveOutgoingBroadcast', {
        'content': content,
        'attachmentPath': ?attachmentPath,
        'attachment': ?attachment,
        'replyTo': ?replyToJson(replyTo),
      }),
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
  }) async {
    Map<String, dynamic>? attachment;
    if (attachmentBytes != null) {
      await _ensureConnected();
      attachment = await _upload(_transport!, attachmentBytes, attachmentName);
    }
    return chatMessageFromJson(
      await _call('saveOutgoingDm', {
        'peerId': peerId,
        'content': content,
        'attachmentPath': ?attachmentPath,
        'attachment': ?attachment,
        'replyTo': ?replyToJson(replyTo),
      }),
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
  }) async => chatMessageFromJson(
    await _call('saveIncomingMessage', {
      'content': content,
      'peerId': peerId,
      'isDirect': isDirect,
      'nickname': ?nickname,
      'latency': ?latency,
      'msgId': ?msgId,
      'replyTo': ?replyToJson(replyTo),
      'attachment': ?(attachment == null ? null : attachmentToJson(attachment)),
      'encrypted': encrypted,
    }),
  );

  @override
  Future<void> dialPeer({required String address}) async {
    await _call('dialPeer', {'address': address});
  }

  @override
  Future<void> lookupPeer({required String peerId}) async {
    await _call('lookupPeer', {'peerId': peerId});
  }

  @override
  Future<List<String>> directInviteCandidates() async {
    final raw = await _call('directInviteCandidates') as List<dynamic>;
    return raw.map((e) => e as String).toList();
  }

  @override
  Future<DirectInviteSummary> generateDirectInvite({
    required List<String> addresses,
    required int validitySecs,
  }) async => HttpNodeApi.directInviteSummaryFromJson(
    await _call('generateDirectInvite', {
      'addresses': addresses,
      'validitySecs': validitySecs,
    }),
  );

  @override
  Future<DirectInviteAcceptResult> acceptDirectInvite({
    required String invite,
  }) async => HttpNodeApi.directInviteAcceptResultFromJson(
    await _call('acceptDirectInvite', {'invite': invite}),
  );

  @override
  Future<void> sendFriendRequest({required String peerId}) async {
    await _call('sendFriendRequest', {'peerId': peerId});
  }

  @override
  Future<void> respondFriendRequest({
    required String requestId,
    required String responder,
    required bool accepted,
  }) async {
    await _call('respondFriendRequest', {
      'requestId': requestId,
      'responder': responder,
      'accepted': accepted,
    });
  }

  // ── Persisted network configuration ──────────────────────────────────────

  @override
  Future<List<NetworkPeer>> listNetworkPeers() async {
    final raw = await _call('listNetworkPeers') as List<dynamic>;
    return raw.map(HttpNodeApi.networkPeerFromJson).toList();
  }

  @override
  Future<NetworkPeer> addNetworkPeer({
    required String kind,
    required String multiaddr,
  }) async => HttpNodeApi.networkPeerFromJson(
    await _call('addNetworkPeer', {'kind': kind, 'multiaddr': multiaddr}),
  );

  @override
  Future<bool> removeNetworkPeer({required int id}) async =>
      await _call('removeNetworkPeer', {'id': id}) as bool;

  @override
  Future<bool> getLanOnly() async => await _call('getLanOnly') as bool;

  @override
  Future<void> setLanOnly({required bool enabled}) async {
    await _call('setLanOnly', {'enabled': enabled});
  }

  @override
  Future<bool> getReadReceipts() async =>
      await _call('getReadReceipts') as bool;

  @override
  Future<void> setReadReceipts({required bool enabled}) async {
    await _call('setReadReceipts', {'enabled': enabled});
  }

  @override
  Future<bool> markDmSeen({
    required String peerId,
    required String msgId,
  }) async =>
      await _call('markDmSeen', {'peerId': peerId, 'msgId': msgId}) as bool;

  @override
  Future<List<String>> dmSeenMessageIds({required List<String> msgIds}) async =>
      ((await _call('dmSeenMessageIds', {'msgIds': msgIds})) as List<dynamic>)
          .whereType<String>()
          .toList();

  @override
  Future<bool> markGroupSeen({
    required String groupId,
    required String msgId,
  }) async =>
      await _call('markGroupSeen', {'groupId': groupId, 'msgId': msgId})
          as bool;

  @override
  bool attachmentIsImageSync({String? mime, required String name}) =>
      attachmentIsImageFallback(mime: mime, name: name);

  @override
  Future<String> dhtModeLabel({required String mode}) =>
      _dhtModeLabelMemo.loadMemoized(
        mode,
        () async => await _call('dhtModeLabel', {'mode': mode}) as String,
      );

  @override
  String? dhtModeLabelSync({required String mode}) =>
      _dhtModeLabelMemo.sync(mode, () => dhtModeLabel(mode: mode));

  @override
  Future<String> dhtModeSubtitle({required String mode}) =>
      _dhtModeSubtitleMemo.loadMemoized(
        mode,
        () async => await _call('dhtModeSubtitle', {'mode': mode}) as String,
      );

  @override
  String? dhtModeSubtitleSync({required String mode}) =>
      _dhtModeSubtitleMemo.sync(mode, () => dhtModeSubtitle(mode: mode));

  @override
  Future<String> getDhtMode() async => await _call('getDhtMode') as String;

  @override
  Future<String?> getToxPublicKey() async {
    final value = await _call('getToxPublicKey');
    return value as String?;
  }

  @override
  Future<void> setDhtMode({required String mode}) async {
    await _call('setDhtMode', {'mode': mode});
  }

  @override
  Future<String> getPublicDhtChoice() async =>
      await _call('getPublicDhtChoice') as String;

  @override
  Future<void> setPublicDhtEnabled({required bool enabled}) async {
    await _call('setPublicDhtEnabled', {'enabled': enabled});
  }

  @override
  Future<List<String>> getPublicDhtAddresses() async =>
      (await _call('getPublicDhtAddresses') as List<dynamic>).cast<String>();

  @override
  Future<void> setPublicDhtAddresses({required List<String> addresses}) async {
    await _call('setPublicDhtAddresses', {'addresses': addresses});
  }

  @override
  Future<AppTheme> getTheme() async =>
      HttpNodeApi.appThemeFromJson(await _call('getTheme'));

  @override
  Future<void> setTheme({
    required bool dark,
    required String accentName,
  }) async {
    await _call('setTheme', {'dark': dark, 'accentName': accentName});
  }

  @override
  Future<NotificationSettings> getNotificationSettings() async {
    final m = await _call('getNotificationSettings') as Map<String, dynamic>;
    return NotificationSettings(
      sound: m['sound'] as bool? ?? true,
      desktop: m['desktop'] as bool? ?? false,
    );
  }

  @override
  Future<void> setNotificationSettings({
    required bool sound,
    required bool desktop,
  }) async {
    await _call('setNotificationSettings', {
      'sound': sound,
      'desktop': desktop,
    });
  }

  // ── Peer blocklist / mute (US-054) ───────────────────────────────────────

  @override
  Future<bool> isPeerBlocked({required String peerId}) async =>
      await _call('isPeerBlocked', {'peerId': peerId}) as bool;

  @override
  Future<bool> blockPeer({required String peerId}) async =>
      await _call('blockPeer', {'peerId': peerId}) as bool;

  @override
  Future<bool> unblockPeer({required String peerId}) async =>
      await _call('unblockPeer', {'peerId': peerId}) as bool;

  @override
  Future<List<String>> listBlockedPeers() async =>
      (await _call('listBlockedPeers') as List<dynamic>).cast<String>();

  // ── Groups ────────────────────────────────────────────────────────────────

  @override
  Future<MobileGroup> createGroup({required String name}) async =>
      groupFromJson(await _call('createGroup', {'name': name}));

  @override
  Future<List<MobileGroup>> listGroups() async =>
      _list(await _call('listGroups'), groupFromJson);

  @override
  Future<List<MobileGroupMessage>> loadGroupMessages({
    required String groupId,
    required int limit,
  }) async => _list(
    await _call('loadGroupMessages', {'groupId': groupId, 'limit': limit}),
    groupMessageFromJson,
  );

  @override
  Future<MobileGroupMessage> saveOutgoingGroup({
    required String groupId,
    required String content,
    String? attachmentPath,
    Uint8List? attachmentBytes,
    String? attachmentName,
    ReplyRef? replyTo,
  }) async {
    Map<String, dynamic>? attachment;
    if (attachmentBytes != null) {
      await _ensureConnected();
      attachment = await _upload(_transport!, attachmentBytes, attachmentName);
    }
    return groupMessageFromJson(
      await _call('saveOutgoingGroup', {
        'groupId': groupId,
        'content': content,
        'attachmentPath': ?attachmentPath,
        'attachment': ?attachment,
        'replyTo': ?replyToJson(replyTo),
      }),
    );
  }

  @override
  Future<MobileGroup> acceptGroupInvite({required String groupId}) async =>
      groupFromJson(await _call('acceptGroupInvite', {'groupId': groupId}));

  @override
  Future<void> deleteGroup({required String groupId}) =>
      _call('deleteGroup', {'groupId': groupId});

  // ── Nickname / self ───────────────────────────────────────────────────────

  @override
  Future<void> setSelfNickname({required String nickname}) =>
      _call('setSelfNickname', {'name': nickname});

  @override
  Future<void> setPeerLocalNickname({
    required String peerId,
    required String nickname,
  }) => _call('setPeerLocalNickname', {'peerId': peerId, 'nickname': nickname});

  @override
  Future<void> setContactNickname({
    required String contactUserId,
    String? nickname,
  }) => _call('setContactNickname', {
    'contactUserId': contactUserId,
    'nickname': nickname,
  });

  @override
  Future<bool> validateNickname({required String nickname}) async =>
      await _call('validateNickname', {'name': nickname}) as bool;

  @override
  Future<String> networkSizeLabel({required int peerCount}) async =>
      await _call('networkSizeLabel', {'peerCount': peerCount}) as String;

  @override
  Future<String> groupCreateFailedNotice({required String error}) async =>
      await _call('groupCreateFailedNotice', {'error': error}) as String;

  @override
  Future<String> groupJoinedNotice({required String displayName}) async =>
      await _call('groupJoinedNotice', {'displayName': displayName}) as String;

  @override
  Future<String> groupInviteFailedNotice({required String error}) async =>
      await _call('groupInviteFailedNotice', {'error': error}) as String;

  @override
  Future<String> directInviteGenerateFailedNotice({
    required String error,
  }) async =>
      await _call('directInviteGenerateFailedNotice', {'error': error})
          as String;

  @override
  Future<String> directInviteCopiedNotice() async =>
      await _call('directInviteCopiedNotice') as String;

  @override
  Future<String> directInviteNotAcceptedNotice({required String error}) async =>
      await _call('directInviteNotAcceptedNotice', {'error': error}) as String;

  @override
  Future<String> locationTrackLoadFailedNotice({
    required String peerId,
    required String error,
  }) async =>
      await _call('locationTrackLoadFailedNotice', {
            'peerId': peerId,
            'error': error,
          })
          as String;

  @override
  Future<String> locationTrackExportFailedNotice({
    required String error,
  }) async =>
      await _call('locationTrackExportFailedNotice', {'error': error})
          as String;

  @override
  Future<String> settingsNotificationNotSavedNotice({
    required String error,
  }) async =>
      await _call('settingsNotificationNotSavedNotice', {'error': error})
          as String;

  @override
  Future<String> settingsDhtModeNotSavedNotice({required String error}) async =>
      await _call('settingsDhtModeNotSavedNotice', {'error': error}) as String;

  @override
  Future<String> settingsDhtAddressesNotSavedNotice({
    required String error,
  }) async =>
      await _call('settingsDhtAddressesNotSavedNotice', {'error': error})
          as String;

  @override
  Future<String> settingsThemeNotSavedNotice({required String error}) async =>
      await _call('settingsThemeNotSavedNotice', {'error': error}) as String;

  @override
  Future<String> networkPeerSavedNotice() async =>
      await _call('networkPeerSavedNotice') as String;

  @override
  Future<String> networkPeerNotSavedNotice({required String error}) async =>
      await _call('networkPeerNotSavedNotice', {'error': error}) as String;

  @override
  Future<String> networkPeerNotRemovedNotice({required String error}) async =>
      await _call('networkPeerNotRemovedNotice', {'error': error}) as String;

  @override
  Future<String> dialingPeerNotice({required String address}) async =>
      await _call('dialingPeerNotice', {'address': address}) as String;

  @override
  Future<String> dialPeerFailedNotice({
    required String address,
    required String error,
  }) async =>
      await _call('dialPeerFailedNotice', {'address': address, 'error': error})
          as String;

  @override
  Future<String> peerLookupStartedNotice({required String peerId}) async =>
      await _call('peerLookupStartedNotice', {'peerId': peerId}) as String;

  @override
  Future<String> peerLookupFailedNotice({required String error}) async =>
      await _call('peerLookupFailedNotice', {'error': error}) as String;

  @override
  Future<String> enterPeerIdToLookupNotice() async =>
      await _call('enterPeerIdToLookupNotice') as String;

  @override
  Future<String> locationSettingsLoadFailedNotice({
    required String error,
  }) async =>
      await _call('locationSettingsLoadFailedNotice', {'error': error})
          as String;

  @override
  Future<String> locationShareFailedNotice({required String error}) async =>
      await _call('locationShareFailedNotice', {'error': error}) as String;

  @override
  Future<String> locationShareStopFailedNotice({required String error}) async =>
      await _call('locationShareStopFailedNotice', {'error': error}) as String;

  @override
  Future<String> friendRequestSentNotice({required String peerId}) async =>
      await _call('friendRequestSentNotice', {'peerId': peerId}) as String;

  @override
  Future<String> friendRequestSendFailedNotice({required String error}) async =>
      await _call('friendRequestSendFailedNotice', {'error': error}) as String;

  @override
  Future<String> groupLeftNotice({required String displayName}) async =>
      await _call('groupLeftNotice', {'displayName': displayName}) as String;

  @override
  Future<String> groupLeaveFailedNotice({required String error}) async =>
      await _call('groupLeaveFailedNotice', {'error': error}) as String;

  @override
  Future<String> messageBodyEmptyNotice() async =>
      await _call('messageBodyEmptyNotice') as String;

  @override
  Future<String> noMessagesYetPlaceholder() =>
      _noMessagesYetPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noMessagesYetPlaceholder') as String,
      );

  @override
  String? noMessagesYetPlaceholderSync() =>
      _noMessagesYetPlaceholderMemo.sync('value', noMessagesYetPlaceholder);

  @override
  Future<String> serviceNotRunningPlaceholder() =>
      _serviceNotRunningPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('serviceNotRunningPlaceholder') as String,
      );

  @override
  String? serviceNotRunningPlaceholderSync() =>
      _serviceNotRunningPlaceholderMemo.sync(
        'value',
        serviceNotRunningPlaceholder,
      );

  @override
  Future<String> offlineLabel() => _offlineLabelMemo.loadMemoized(
    'value',
    () async => await _call('offlineLabel') as String,
  );

  @override
  String? offlineLabelSync() => _offlineLabelMemo.sync('value', offlineLabel);

  @override
  Future<String> noSharesYetPlaceholder() =>
      _noSharesYetPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noSharesYetPlaceholder') as String,
      );

  @override
  String? noSharesYetPlaceholderSync() =>
      _noSharesYetPlaceholderMemo.sync('value', noSharesYetPlaceholder);

  @override
  Future<String> emptyGroupListPlaceholder() =>
      _emptyGroupListPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('emptyGroupListPlaceholder') as String,
      );

  @override
  String? emptyGroupListPlaceholderSync() =>
      _emptyGroupListPlaceholderMemo.sync('value', emptyGroupListPlaceholder);

  @override
  Future<String> noContactsYetPlaceholder() =>
      _noContactsYetPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noContactsYetPlaceholder') as String,
      );

  @override
  String? noContactsYetPlaceholderSync() =>
      _noContactsYetPlaceholderMemo.sync('value', noContactsYetPlaceholder);

  @override
  Future<String> noContactsMatchPlaceholder() =>
      _noContactsMatchPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noContactsMatchPlaceholder') as String,
      );

  @override
  String? noContactsMatchPlaceholderSync() =>
      _noContactsMatchPlaceholderMemo.sync('value', noContactsMatchPlaceholder);

  @override
  Future<String> noFriendsYetPlaceholder() =>
      _noFriendsYetPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noFriendsYetPlaceholder') as String,
      );
  @override
  String? noFriendsYetPlaceholderSync() =>
      _noFriendsYetPlaceholderMemo.sync('value', noFriendsYetPlaceholder);

  @override
  Future<String> noPendingFriendRequestsPlaceholder() =>
      _noPendingFriendRequestsPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noPendingFriendRequestsPlaceholder') as String,
      );
  @override
  String? noPendingFriendRequestsPlaceholderSync() =>
      _noPendingFriendRequestsPlaceholderMemo.sync(
        'value',
        noPendingFriendRequestsPlaceholder,
      );

  @override
  Future<String> noDiscoveredPeersPlaceholder() =>
      _noDiscoveredPeersPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noDiscoveredPeersPlaceholder') as String,
      );
  @override
  String? noDiscoveredPeersPlaceholderSync() =>
      _noDiscoveredPeersPlaceholderMemo.sync(
        'value',
        noDiscoveredPeersPlaceholder,
      );

  @override
  Future<String> contactsEmptyPlaceholder({required bool searchActive}) =>
      _contactsEmptyPlaceholderMemo.loadMemoized(
        '$searchActive',
        () async =>
            await _call('contactsEmptyPlaceholder', {
                  'searchActive': searchActive,
                })
                as String,
      );

  @override
  String? contactsEmptyPlaceholderSync({required bool searchActive}) =>
      _contactsEmptyPlaceholderMemo.sync(
        '$searchActive',
        () => contactsEmptyPlaceholder(searchActive: searchActive),
      );

  @override
  Future<String> noShareManifestPlaceholder() =>
      _noShareManifestPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noShareManifestPlaceholder') as String,
      );

  @override
  String? noShareManifestPlaceholderSync() =>
      _noShareManifestPlaceholderMemo.sync('value', noShareManifestPlaceholder);

  @override
  Future<String> shareManifestEmptyPlaceholder() =>
      _shareManifestEmptyPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('shareManifestEmptyPlaceholder') as String,
      );

  @override
  String? shareManifestEmptyPlaceholderSync() =>
      _shareManifestEmptyPlaceholderMemo.sync(
        'value',
        shareManifestEmptyPlaceholder,
      );

  @override
  Future<String> noShareGrantsPlaceholder() =>
      _noShareGrantsPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noShareGrantsPlaceholder') as String,
      );

  @override
  String? noShareGrantsPlaceholderSync() =>
      _noShareGrantsPlaceholderMemo.sync('value', noShareGrantsPlaceholder);

  @override
  Future<String> shareNetworkNoPeersPlaceholder() async =>
      await _call('shareNetworkNoPeersPlaceholder') as String;

  @override
  Future<String> shareDiscoveryNoPeersPlaceholder() async =>
      await _call('shareDiscoveryNoPeersPlaceholder') as String;

  @override
  Future<String> shareDiscoveryNoOffersPlaceholder() async =>
      await _call('shareDiscoveryNoOffersPlaceholder') as String;

  @override
  Future<String> shareLocalRootNotBound() async =>
      await _call('shareLocalRootNotBound') as String;

  @override
  Future<String> emptySharesHintNeutral({required bool hasDiscoveredOffers}) =>
      _emptySharesHintNeutralMemo.loadMemoized(
        '$hasDiscoveredOffers',
        () async =>
            await _call('emptySharesHintNeutral', {
                  'hasDiscoveredOffers': hasDiscoveredOffers,
                })
                as String,
      );

  @override
  String? emptySharesHintNeutralSync({required bool hasDiscoveredOffers}) =>
      _emptySharesHintNeutralMemo.sync(
        '$hasDiscoveredOffers',
        () => emptySharesHintNeutral(hasDiscoveredOffers: hasDiscoveredOffers),
      );

  @override
  Future<String> shareLastEventLabel({required String notice}) =>
      _shareLastEventLabelMemo.loadMemoized(
        notice,
        () async =>
            await _call('shareLastEventLabel', {'notice': notice}) as String,
      );

  @override
  String? shareLastEventLabelSync({required String notice}) =>
      _shareLastEventLabelMemo.sync(
        notice,
        () => shareLastEventLabel(notice: notice),
      );

  @override
  Future<String> noDmMessagesPlaceholder() =>
      _noDmMessagesPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noDmMessagesPlaceholder') as String,
      );

  @override
  String? noDmMessagesPlaceholderSync() =>
      _noDmMessagesPlaceholderMemo.sync('value', noDmMessagesPlaceholder);

  @override
  Future<String> noGroupMessagesPlaceholder() =>
      _noGroupMessagesPlaceholderMemo.loadMemoized(
        'value',
        () async => await _call('noGroupMessagesPlaceholder') as String,
      );

  @override
  String? noGroupMessagesPlaceholderSync() =>
      _noGroupMessagesPlaceholderMemo.sync('value', noGroupMessagesPlaceholder);

  @override
  Future<String?> unreadCountLabel({required int count}) async =>
      await _call('unreadCountLabel', {'count': count}) as String?;

  @override
  Future<String> messagesCopiedNotice({required int count}) async =>
      await _call('messagesCopiedNotice', {'count': count}) as String;

  @override
  Future<String> logsEmptyNotice() async =>
      await _call('logsEmptyNotice') as String;

  @override
  Future<String> logsNothingToCopyNotice() async =>
      await _call('logsNothingToCopyNotice') as String;

  @override
  Future<String> logsCopiedNotice() async =>
      await _call('logsCopiedNotice') as String;

  @override
  Future<String> logsCopyFailedNotice() async =>
      await _call('logsCopyFailedNotice') as String;

  @override
  Future<String> logsClearFailedNotice() async =>
      await _call('logsClearFailedNotice') as String;

  @override
  Future<String> messagesCopyFailedNotice() async =>
      await _call('messagesCopyFailedNotice') as String;

  @override
  Future<String> dmSendFailedNotice({required String error}) async =>
      await _call('dmSendFailedNotice', {'error': error}) as String;

  @override
  Future<String> groupSendFailedNotice({required String error}) async =>
      await _call('groupSendFailedNotice', {'error': error}) as String;

  @override
  Future<String> groupAttachmentSendFailedNotice({
    required String error,
  }) async =>
      await _call('groupAttachmentSendFailedNotice', {'error': error})
          as String;

  @override
  Future<String> dmAttachmentSendFailedNotice({required String error}) async =>
      await _call('dmAttachmentSendFailedNotice', {'error': error}) as String;

  @override
  Future<String> broadcastSendFailedNotice({required String error}) async =>
      await _call('broadcastSendFailedNotice', {'error': error}) as String;

  @override
  Future<String> broadcastAttachmentSendFailedNotice({
    required String error,
  }) async =>
      await _call('broadcastAttachmentSendFailedNotice', {'error': error})
          as String;

  @override
  Future<String> callStartFailedNotice({required String error}) async =>
      await _call('callStartFailedNotice', {'error': error}) as String;

  @override
  Future<String> deviceIntroSendFailedNotice({required String error}) async =>
      await _call('deviceIntroSendFailedNotice', {'error': error}) as String;

  @override
  Future<String> deviceIntroSentNotice({required String label}) async =>
      await _call('deviceIntroSentNotice', {'label': label}) as String;

  @override
  Future<String> messageEditFailedNotice({required String error}) async =>
      await _call('messageEditFailedNotice', {'error': error}) as String;

  @override
  Future<String> messageDeleteFailedNotice({required String error}) async =>
      await _call('messageDeleteFailedNotice', {'error': error}) as String;

  @override
  Future<String> messageDeleteSummaryNotice({
    required int deleted,
    required int failed,
  }) async =>
      await _call('messageDeleteSummaryNotice', {
            'deleted': deleted,
            'failed': failed,
          })
          as String;

  @override
  Future<String> deleteMessageConfirmTitle({required int count}) async =>
      await _call('deleteMessageConfirmTitle', {'count': count}) as String;

  @override
  Future<String> deleteMessageConfirmBody() async =>
      await _call('deleteMessageConfirmBody') as String;

  @override
  Future<String> deleteMessageConfirmButton() async =>
      await _call('deleteMessageConfirmButton') as String;

  @override
  Future<String> deleteMessageCancelButton() async =>
      await _call('deleteMessageCancelButton') as String;

  @override
  Future<String> shareDeleteConfirmTitle({required String name}) async =>
      await _call('shareDeleteConfirmTitle', {'name': name}) as String;

  @override
  Future<String> shareDeleteConfirmBody() async =>
      await _call('shareDeleteConfirmBody') as String;

  @override
  Future<String> groupLeaveConfirmTitle({required String displayName}) async =>
      await _call('groupLeaveConfirmTitle', {'displayName': displayName})
          as String;

  @override
  Future<String> groupLeaveConfirmBody() async =>
      await _call('groupLeaveConfirmBody') as String;

  @override
  Future<String> groupLeaveConfirmButton() async =>
      await _call('groupLeaveConfirmButton') as String;

  @override
  Future<String> groupLeaveMenuLabel() async =>
      await _call('groupLeaveMenuLabel') as String;

  @override
  Future<String> friendRequestsSectionLabel({required int count}) =>
      _friendRequestsSectionLabelMemo.loadMemoized(
        '$count',
        () async =>
            await _call('friendRequestsSectionLabel', {'count': count})
                as String,
      );
  @override
  String? friendRequestsSectionLabelSync({required int count}) =>
      _friendRequestsSectionLabelMemo.sync(
        '$count',
        () => friendRequestsSectionLabel(count: count),
      );

  @override
  Future<String> friendsSectionLabel({required int count}) =>
      _friendsSectionLabelMemo.loadMemoized(
        '$count',
        () async =>
            await _call('friendsSectionLabel', {'count': count}) as String,
      );
  @override
  String? friendsSectionLabelSync({required int count}) =>
      _friendsSectionLabelMemo.sync(
        '$count',
        () => friendsSectionLabel(count: count),
      );

  @override
  Future<String> discoveredPeersSectionLabel({required int count}) =>
      _discoveredPeersSectionLabelMemo.loadMemoized(
        '$count',
        () async =>
            await _call('discoveredPeersSectionLabel', {'count': count})
                as String,
      );
  @override
  String? discoveredPeersSectionLabelSync({required int count}) =>
      _discoveredPeersSectionLabelMemo.sync(
        '$count',
        () => discoveredPeersSectionLabel(count: count),
      );

  @override
  Future<String> shareDeleteFailedNotice({required String error}) async =>
      await _call('shareDeleteFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareDeletedNotice({required String name}) async =>
      await _call('shareDeletedNotice', {'name': name}) as String;

  @override
  Future<String> shareCreateFailedNotice({required String error}) async =>
      await _call('shareCreateFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareCreatedNotice({required String name}) async =>
      await _call('shareCreatedNotice', {'name': name}) as String;

  @override
  Future<String> shareBindFolderFailedNotice({required String error}) async =>
      await _call('shareBindFolderFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareClearFolderFailedNotice({required String error}) async =>
      await _call('shareClearFolderFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareSnapshotFailedNotice({required String error}) async =>
      await _call('shareSnapshotFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareAddFilesFailedNotice({required String error}) async =>
      await _call('shareAddFilesFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareBindFolderRequiredNotice() async =>
      await _call('shareBindFolderRequiredNotice') as String;

  @override
  Future<String> shareUploadNoBytesNotice() async =>
      await _call('shareUploadNoBytesNotice') as String;

  @override
  Future<String> sharePickFolderFailedNotice({required String error}) async =>
      await _call('sharePickFolderFailedNotice', {'error': error}) as String;

  @override
  Future<String> sharePickFilesFailedNotice({required String error}) async =>
      await _call('sharePickFilesFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareUploadFileFailedNotice({required String error}) async =>
      await _call('shareUploadFileFailedNotice', {'error': error}) as String;

  @override
  Future<String> sharePublishFailedNotice({required String error}) async =>
      await _call('sharePublishFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareInitialRevisionNoPreviousNotice() async =>
      await _call('shareInitialRevisionNoPreviousNotice') as String;

  @override
  Future<String> shareManifestRefreshRequiredNotice() async =>
      await _call('shareManifestRefreshRequiredNotice') as String;

  @override
  Future<String> sharePublishPeerRequiredNotice() async =>
      await _call('sharePublishPeerRequiredNotice') as String;

  @override
  Future<String> shareRenamePeerRequiredNotice() async =>
      await _call('shareRenamePeerRequiredNotice') as String;

  @override
  Future<String> shareManifestStaleForPublishNotice({
    required String shareId,
  }) async =>
      await _call('shareManifestStaleForPublishNotice', {'shareId': shareId})
          as String;

  @override
  Future<String> shareManifestEmptyNotice() async =>
      await _call('shareManifestEmptyNotice') as String;

  @override
  Future<String> shareRevisionSubmittedNotice({required int revision}) async =>
      await _call('shareRevisionSubmittedNotice', {'revision': revision})
          as String;

  @override
  Future<String> sharePublishSelectFilesHint() async =>
      await _call('sharePublishSelectFilesHint') as String;

  @override
  Future<String> shareVisibilityNotice({
    required String kind,
    required bool publicWrite,
  }) async =>
      await _call('shareVisibilityNotice', {
            'kind': kind,
            'publicWrite': publicWrite,
          })
          as String;

  @override
  Future<String> shareRenameSubmittedNotice({
    required String oldPath,
    required String newPath,
    required String peerId,
  }) async =>
      await _call('shareRenameSubmittedNotice', {
            'oldPath': oldPath,
            'newPath': newPath,
            'peerId': peerId,
          })
          as String;

  @override
  Future<String> shareSnapshotSubmittedNotice({
    required int revision,
    required String peerId,
  }) async =>
      await _call('shareSnapshotSubmittedNotice', {
            'revision': revision,
            'peerId': peerId,
          })
          as String;

  @override
  Future<String> shareDeletionSubmittedNotice({
    required int count,
    required String peerId,
  }) async =>
      await _call('shareDeletionSubmittedNotice', {
            'count': count,
            'peerId': peerId,
          })
          as String;

  @override
  Future<String> shareManifestRequestedNotice({required String peerId}) async =>
      await _call('shareManifestRequestedNotice', {'peerId': peerId}) as String;

  @override
  Future<String> shareManifestRequestFailedNotice({
    required String error,
  }) async =>
      await _call('shareManifestRequestFailedNotice', {'error': error})
          as String;

  @override
  Future<String> shareReadvertisedNotice({required String peerId}) async =>
      await _call('shareReadvertisedNotice', {'peerId': peerId}) as String;

  @override
  Future<String> shareReadvertiseFailedNotice({required String error}) async =>
      await _call('shareReadvertiseFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareOfferBuildFailedNotice({required String error}) async =>
      await _call('shareOfferBuildFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareDiscoveryRequestedNotice({
    required String peerId,
  }) async =>
      await _call('shareDiscoveryRequestedNotice', {'peerId': peerId})
          as String;

  @override
  Future<String> shareDiscoveryRequestFailedNotice({
    required String error,
  }) async =>
      await _call('shareDiscoveryRequestFailedNotice', {'error': error})
          as String;

  @override
  Future<String> shareDiscoveredAddedNotice({
    required String name,
    required String peerId,
  }) async =>
      await _call('shareDiscoveredAddedNotice', {
            'name': name,
            'peerId': peerId,
          })
          as String;

  @override
  Future<String> shareDiscoveredAddFailedNotice({
    required String error,
  }) async =>
      await _call('shareDiscoveredAddFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareVisibilityChangeFailedNotice({
    required String error,
  }) async =>
      await _call('shareVisibilityChangeFailedNotice', {'error': error})
          as String;

  @override
  Future<String> shareGrantSetFailedNotice({required String error}) async =>
      await _call('shareGrantSetFailedNotice', {'error': error}) as String;

  @override
  Future<String> shareGrantRevokeFailedNotice({
    required String userId,
    required String error,
  }) async =>
      await _call('shareGrantRevokeFailedNotice', {
            'userId': userId,
            'error': error,
          })
          as String;

  @override
  Future<String> buildLocationMessage({
    required LocationShareInput input,
  }) async =>
      await _call('buildLocationMessage', {
            'latitude': input.latitude,
            'longitude': input.longitude,
            'accuracy': input.accuracy,
            'mode': input.mode,
            'durationSecs': input.durationSecs,
            'sensorIntervalSecs': input.sensorIntervalSecs,
            'sendIntervalSecs': input.sendIntervalSecs,
            'motionGate': input.motionGate,
            'sessionId': input.sessionId,
            'sequence': input.sequence,
            'isFinal': input.isFinal,
          })
          as String;

  @override
  Future<bool> locationSessionActive({
    required double startedAt,
    required String mode,
    int? durationSecs,
    required double now,
  }) async =>
      await _call('locationSessionActive', {
            'startedAt': startedAt,
            'mode': mode,
            'durationSecs': durationSecs,
            'now': now,
          })
          as bool;

  @override
  Future<bool> locationSendDue({
    double? lastSentAt,
    required double now,
    required int intervalSecs,
  }) async =>
      await _call('locationSendDue', {
            'lastSentAt': lastSentAt,
            'now': now,
            'intervalSecs': intervalSecs,
          })
          as bool;

  @override
  Future<String?> locationMessageUrl({required String content}) async =>
      await _call('locationMessageUrl', {'content': content}) as String?;

  @override
  Future<bool> locationQueryDue({
    double? lastQueryAt,
    required double now,
    required int intervalSecs,
  }) async =>
      await _call('locationQueryDue', {
            'lastQueryAt': lastQueryAt,
            'now': now,
            'intervalSecs': intervalSecs,
          })
          as bool;

  @override
  Future<LocationDefaults> getLocationDefaults() async =>
      locationDefaultsFromJson(
        await _call('getLocationDefaults') as Map<String, dynamic>,
      );

  @override
  Future<void> setLocationDefaults({required LocationDefaults input}) async {
    await _call('setLocationDefaults', locationDefaultsToJson(input));
  }

  @override
  Future<List<LocationTrackPoint>> loadLocationTrack({
    required String peerId,
    String? fromText,
    String? toText,
  }) async => _list(
    await _call('loadLocationTrack', {
      'peerId': peerId,
      'fromText': ?fromText,
      'toText': ?toText,
    }),
    (raw) => locationTrackPointFromJson(raw as Map<String, dynamic>),
  );

  @override
  Future<String> locationGpx({
    required List<LocationTrackPoint> points,
    required String deviceLabel,
  }) async =>
      await _call('locationGpx', {
            'points': [
              for (final point in points) locationTrackPointToJson(point),
            ],
            'deviceLabel': deviceLabel,
          })
          as String;

  @override
  Future<String?> locationTrackUrl({
    required List<LocationTrackPoint> points,
  }) async =>
      await _call('locationTrackUrl', {
            'points': [
              for (final point in points) locationTrackPointToJson(point),
            ],
          })
          as String?;

  @override
  Future<List<LocationTrackPointRow>> locationTrackPointRows({
    required List<LocationTrackPoint> points,
  }) async => _list(
    await _call('locationTrackPointRows', {
      'points': [for (final point in points) locationTrackPointToJson(point)],
    }),
    (raw) => locationTrackPointRowFromJson(raw as Map<String, dynamic>),
  );

  @override
  Future<List<LocationRecipient>> listLocationRecipients() async => _list(
    await _call('listLocationRecipients'),
    (raw) => locationRecipientFromJson(raw as Map<String, dynamic>),
  );

  @override
  Future<List<String>> sendLocationToDevices({
    required List<String> selectedPeerIds,
    required bool allDevices,
    required String body,
  }) async =>
      (await _call('sendLocationToDevices', {
                'selectedPeerIds': selectedPeerIds,
                'allDevices': allDevices,
                'body': body,
              })
              as List<dynamic>)
          .cast<String>();

  // ── Identity / device binding ─────────────────────────────────────────────

  @override
  Future<String> chatTopic() async {
    final cached = _chatTopic;
    if (cached != null) return cached;
    final data = await _call('chatTopic', {});
    final value = data as String;
    _chatTopic = value;
    return value;
  }

  @override
  Future<String> peerDisplayNameOrShort(String peerId) async {
    final data = await _call('peerDisplayNameOrShort', {'peerId': peerId});
    return data as String;
  }

  @override
  Future<String?> getMyUserId() async => await _call('getMyUserId') as String?;

  @override
  Future<List<MobileDeviceInfo>> getUserDevices({
    required String userId,
  }) async => _list(
    await _call('getUserDevices', {'userId': userId}),
    deviceInfoFromJson,
  );

  @override
  Future<void> sendDeviceBindingIntro({required String peerId}) =>
      _call('sendDeviceBindingIntro', {'peerId': peerId});

  @override
  Future<void> acceptDeviceBinding({
    required String peerId,
    required Uint8List devicePubkey,
  }) => _call('acceptDeviceBinding', {
    'peerId': peerId,
    'devicePubkey': devicePubkey,
  });

  // ── Peers + contacts ──────────────────────────────────────────────────────

  @override
  Future<List<PeerWithStats>> getPeersWithStats() async =>
      _list(await _call('getPeersWithStats'), peerWithStatsFromJson);

  @override
  Future<List<MobileContactRow>> getContactsWithStats() async =>
      _list(await _call('getContactsWithStats'), contactRowFromJson);

  @override
  Future<List<ContactSortInput>> sortContacts({
    required List<ContactSortInput> contacts,
    required int sortColumn,
    required bool ascending,
  }) async => _list(
    await _call('sortContacts', {
      'contacts': [for (final row in contacts) contactSortToJson(row)],
      'sortColumn': sortColumn,
      'ascending': ascending,
    }),
    contactSortFromJson,
  );

  @override
  Future<List<String>> canonicalPeerIds({
    required List<String> peerIds,
  }) async => (await _call('canonicalPeerIds', {'peerIds': peerIds}) as List)
      .map((e) => e as String)
      .toList();

  @override
  Future<String?> selectConnectedPeer({
    required List<String> peerIds,
    String? preferred,
  }) async =>
      await _call('selectConnectedPeer', {
            'peerIds': peerIds,
            'preferred': preferred,
          })
          as String?;

  String _contactFilterCacheKey(
    List<ContactFilterInput> contacts,
    String query,
  ) => jsonEncode({
    'contacts': [for (final row in contacts) contactFilterToJson(row)],
    'query': query,
  });

  @override
  List<ContactFilterInput>? filterContactsSync({
    required List<ContactFilterInput> contacts,
    required String query,
  }) => _contactFilterMemo.sync(
    _contactFilterCacheKey(contacts, query),
    () => filterContacts(contacts: contacts, query: query),
  );

  @override
  Future<List<ContactFilterInput>> filterContacts({
    required List<ContactFilterInput> contacts,
    required String query,
  }) => _contactFilterMemo.loadMemoized(
    _contactFilterCacheKey(contacts, query),
    () async => _list(
      await _call('filterContacts', {
        'contacts': [for (final row in contacts) contactFilterToJson(row)],
        'query': query,
      }),
      contactFilterFromJson,
    ),
  );

  @override
  List<String>? circuitListenAddrsSync({required List<String> listenAddrs}) =>
      _circuitListenAddrsMemo.sync(
        jsonEncode(listenAddrs),
        () => _circuitListenAddrs(listenAddrs),
      );

  Future<List<String>> _circuitListenAddrs(List<String> listenAddrs) =>
      _circuitListenAddrsMemo.loadMemoized(
        jsonEncode(listenAddrs),
        () async => _list(
          await _call('circuitListenAddrs', {'listenAddrs': listenAddrs}),
          (raw) => raw as String,
        ),
      );

  // ── Calls ─────────────────────────────────────────────────────────────────

  @override
  Future<String> startCall({required String peerId}) async =>
      await _call('startCall', {'peerId': peerId}) as String;

  @override
  Future<void> sendCallSignal({
    required String peerId,
    required String callId,
    required String kind,
  }) => _call('sendCallSignal', {
    'peerId': peerId,
    'callId': callId,
    'kind': kind,
  });

  @override
  Future<void> startCallMedia({
    required String callId,
    required String peerId,
  }) => _call('startCallMedia', {'callId': callId, 'peerId': peerId});

  @override
  Future<void> stopCallMedia() => _call('stopCallMedia', {});

  @override
  Future<void> sendCallMedia({
    required String callId,
    required List<int> pcm,
  }) => _call('sendCallMedia', {'callId': callId, 'pcm': pcm});

  @override
  Future<void> setCallMediaMute({required bool muted}) =>
      _call('setCallMediaMute', {'muted': muted});

  // ── Versioned file shares ────────────────────────────────────────────────

  String _isShareOwnerCacheKey(String ownerUserId, String? ownUserId) =>
      '$ownerUserId\u0000${ownUserId ?? ''}';

  Future<bool> _isShareOwner(String ownerUserId, String? ownUserId) =>
      _isShareOwnerMemo.loadMemoized(
        _isShareOwnerCacheKey(ownerUserId, ownUserId),
        () async =>
            await _call('isShareOwner', {
                  'ownerUserId': ownerUserId,
                  'ownUserId': ownUserId,
                })
                as bool,
      );

  @override
  bool? isShareOwnerSync({required String ownerUserId, String? ownUserId}) =>
      _isShareOwnerMemo.sync(
        _isShareOwnerCacheKey(ownerUserId, ownUserId),
        () => _isShareOwner(ownerUserId, ownUserId),
      );

  Future<String> _sharePublicWriteLabel(bool publicWrite) =>
      _sharePublicWriteLabelMemo.loadMemoized(
        '$publicWrite',
        () async =>
            await _call('sharePublicWriteLabel', {'publicWrite': publicWrite})
                as String,
      );

  @override
  String? sharePublicWriteLabelSync({required bool publicWrite}) =>
      _sharePublicWriteLabelMemo.sync(
        '$publicWrite',
        () => _sharePublicWriteLabel(publicWrite),
      );

  Future<String> _shareKindLabel(String kind) =>
      _shareKindLabelMemo.loadMemoized(
        kind,
        () async => await _call('shareKindLabel', {'kind': kind}) as String,
      );

  @override
  String? shareKindLabelSync({required String kind}) =>
      _shareKindLabelMemo.sync(kind, () => _shareKindLabel(kind));

  Future<String> _shareModeLabel(String mode) =>
      _shareModeLabelMemo.loadMemoized(
        mode,
        () async => await _call('shareModeLabel', {'mode': mode}) as String,
      );

  @override
  String? shareModeLabelSync({required String mode}) =>
      _shareModeLabelMemo.sync(mode, () => _shareModeLabel(mode));

  Future<String> _shareLocalRootLabel(String? localRoot) =>
      _shareLocalRootLabelMemo.loadMemoized(
        localRoot ?? '',
        () async =>
            await _call('shareLocalRootLabel', {'localRoot': localRoot})
                as String,
      );

  @override
  String? shareLocalRootLabelSync({String? localRoot}) =>
      _shareLocalRootLabelMemo.sync(
        localRoot ?? '',
        () => _shareLocalRootLabel(localRoot),
      );

  Map<String, dynamic> _shareListMetaParams({
    required String kind,
    required PlatformInt64 revision,
    required bool hasLocalRoot,
  }) => {
    'kind': kind,
    'revision': revision.toInt(),
    'hasLocalRoot': hasLocalRoot,
  };

  Future<String> _shareListMeta({
    required String kind,
    required PlatformInt64 revision,
    required bool hasLocalRoot,
  }) {
    final params = _shareListMetaParams(
      kind: kind,
      revision: revision,
      hasLocalRoot: hasLocalRoot,
    );
    return _shareListMetaMemo.loadMemoized(
      jsonEncode(params),
      () async => await _call('shareListMeta', params) as String,
    );
  }

  @override
  String? shareListMetaSync({
    required String kind,
    required PlatformInt64 revision,
    required bool hasLocalRoot,
  }) => _shareListMetaMemo.sync(
    jsonEncode(
      _shareListMetaParams(
        kind: kind,
        revision: revision,
        hasLocalRoot: hasLocalRoot,
      ),
    ),
    () => _shareListMeta(
      kind: kind,
      revision: revision,
      hasLocalRoot: hasLocalRoot,
    ),
  );

  @override
  Future<List<MobileShare>> listShares() async {
    final raw = await _call('listShares') as List<dynamic>;
    return raw
        .map((row) => mobileShareFromJson(row as Map<String, dynamic>))
        .toList();
  }

  @override
  Future<MobileShare?> getShare(String shareId) async {
    final raw = await _call('getShare', {'shareId': shareId});
    return raw == null
        ? null
        : mobileShareFromJson(raw as Map<String, dynamic>);
  }

  @override
  Future<MobileShare> createShare({required CreateShareParams params}) async =>
      mobileShareFromJson(
        (await _call('createShare', createShareParamsToJson(params))
            as Map<String, dynamic>),
      );

  @override
  Future<void> bindShare({required BindShareParams params}) async {
    await _call(
      'bindShare',
      bindShareParamsToJson(params.shareId, params.localRoot),
    );
  }

  @override
  Future<void> deleteShare(String shareId) async {
    await _call('deleteShare', {'shareId': shareId});
  }

  @override
  Future<MobileShare> setShareVisibility({
    required String shareId,
    required String kind,
    required bool publicWrite,
  }) async => mobileShareFromJson(
    (await _call('setShareVisibility', {
          'shareId': shareId,
          'kind': kind,
          'publicWrite': publicWrite,
        })
        as Map<String, dynamic>),
  );

  @override
  Future<List<MobileShareGrant>> listShareGrants(String shareId) async {
    final raw =
        await _call('listShareGrants', {'shareId': shareId}) as List<dynamic>;
    return raw
        .map((row) => mobileShareGrantFromJson(row as Map<String, dynamic>))
        .toList();
  }

  @override
  Future<void> setShareGrant({
    required String shareId,
    required String userId,
    required String mode,
  }) async {
    await _call('setShareGrant', {
      'shareId': shareId,
      'userId': userId,
      'mode': mode,
    });
  }

  @override
  Future<void> removeShareGrant({
    required String shareId,
    required String userId,
  }) async {
    await _call('removeShareGrant', {'shareId': shareId, 'userId': userId});
  }

  @override
  Future<ShareManifest?> loadShareManifest(String shareId) async {
    final raw = await _call('loadShareManifest', {'shareId': shareId});
    return raw == null
        ? null
        : shareManifestFromJson(raw as Map<String, dynamic>);
  }

  @override
  Future<ShareManifest> reviseShareManifestForDeletion({
    required ReviseShareManifestForDeletionParams params,
  }) async => shareManifestFromJson(
    (await _call('reviseShareManifestForDeletion', {
          'shareId': params.shareId,
          'removedPaths': params.removedPaths,
        }))
        as Map<String, dynamic>,
  );

  @override
  Future<ShareManifest> reviseShareManifestForRename({
    required RenameShareManifestEntryParams params,
  }) async => shareManifestFromJson(
    (await _call('reviseShareManifestForRename', {
          'shareId': params.shareId,
          'oldPath': params.oldPath,
          'newPath': params.newPath,
        }))
        as Map<String, dynamic>,
  );

  @override
  Future<void> saveShareManifest({
    required String shareId,
    required ShareManifest manifest,
  }) async {
    await _call('saveShareManifest', {
      'shareId': shareId,
      'manifest': shareManifestToJson(manifest),
    });
  }

  @override
  Future<MobileShare> acceptShareOffer({required ShareOffer offer}) async =>
      mobileShareFromJson(
        (await _call('acceptShareOffer', {'offer': shareOfferToJson(offer)})
            as Map<String, dynamic>),
      );

  @override
  Future<List<({String peerId, ShareOffer offer})>> mergeDiscoveredShareRows({
    required List<({String peerId, ShareOffer offer})> rows,
    required String peerId,
    required ShareOffer offer,
  }) async {
    final raw =
        await _call('mergeDiscoveredShareRows', {
              'rows': [for (final row in rows) discoveredShareToJson(row)],
              'peerId': peerId,
              'offer': shareOfferToJson(offer),
            })
            as List;
    return [
      for (final row in raw.cast<Map>())
        discoveredShareFromJson(row.cast<String, dynamic>()),
    ];
  }

  @override
  Future<ShareManifest> snapshotShare({
    required String shareId,
    required String root,
  }) async => shareManifestFromJson(
    (await _call('snapshotShare', {'shareId': shareId, 'root': root})
        as Map<String, dynamic>),
  );

  @override
  Future<ShareManifest> addFilesToShare({
    required String shareId,
    required List<String> paths,
    bool allowSymlinks = false,
  }) async => shareManifestFromJson(
    (await _call('addFilesToShare', {
          'shareId': shareId,
          'paths': paths,
          'allowSymlinks': allowSymlinks,
        })
        as Map<String, dynamic>),
  );

  @override
  Future<ShareManifest> addUploadedFileToShare({
    required String shareId,
    required String fileId,
    required String path,
    String? mime,
  }) async => shareManifestFromJson(
    (await _call('addUploadedFileToShare', {
          'shareId': shareId,
          'fileId': fileId,
          'path': path,
          'mime': ?mime,
        })
        as Map<String, dynamic>),
  );

  @override
  Future<MobileAttachment> uploadBytes(Uint8List bytes, String name) async {
    final body = await _upload(_transport!, bytes, name);
    return attachmentFromJson(body['attachment']);
  }

  @override
  Future<void> requestPeerShares(String peerId) async {
    await _call('requestPeerShares', {'peerId': peerId});
  }

  @override
  Future<void> requestShareManifest({
    required String peerId,
    required String shareId,
  }) async {
    await _call('requestShareManifest', {'peerId': peerId, 'shareId': shareId});
  }

  @override
  Future<void> readvertiseShare({
    required String shareId,
    required String peerId,
  }) async {
    await _call('readvertiseShare', {'shareId': shareId, 'peerId': peerId});
  }

  @override
  Future<void> publishShareSnapshot({
    required String peerId,
    required PlatformInt64 baseRevision,
    required ShareManifest manifest,
  }) async {
    await _call('publishShareSnapshot', {
      'peerId': peerId,
      'baseRevision': baseRevision.toInt(),
      'manifest': shareManifestToJson(manifest),
    });
  }

  // ── Pure UI helpers (Rust is the single source) ───────────────────────────

  @override
  String? formatTimeHhmmSync({required String dt}) =>
      _timeFormatMemo.sync(dt, () => formatTimeHhmm(dt: dt));

  @override
  Future<String> formatTimeHhmm({required String dt}) =>
      _timeFormatMemo.loadMemoized(
        dt,
        () async => await _call('formatTimeHhmm', {'dt': dt}) as String,
      );

  @override
  Future<String> getDbEncryptionMode() async =>
      await _call('getDbEncryptionMode', {}) as String;

  @override
  Future<void> setDbEncryptionMode({
    required String mode,
    String? passphrase,
  }) async {
    await _call('setDbEncryptionMode', {
      'mode': mode,
      'passphrase': ?passphrase,
    });
  }

  String _nameOriginCacheKey(String? localNickname, String? receivedNickname) =>
      '${localNickname ?? ''}\u0000${receivedNickname ?? ''}';

  @override
  ui.NameOrigin? nameOriginSync({
    String? localNickname,
    String? receivedNickname,
  }) => _nameOriginMemo.sync(
    _nameOriginCacheKey(localNickname, receivedNickname),
    () => nameOrigin(
      localNickname: localNickname,
      receivedNickname: receivedNickname,
    ),
  );

  @override
  Future<ui.NameOrigin> nameOrigin({
    String? localNickname,
    String? receivedNickname,
  }) => _nameOriginMemo.loadMemoized(
    _nameOriginCacheKey(localNickname, receivedNickname),
    () async {
      final map =
          await _call('nameOrigin', {
                'localNickname': localNickname,
                'receivedNickname': receivedNickname,
              })
              as Map;
      return ui.NameOrigin(
        label: map['label'] as String,
        detail: map['detail'] as String,
      );
    },
  );

  String _senderLabelCacheKey(
    String? senderNickname,
    String? peerId,
    bool isOwn,
  ) => '${senderNickname ?? ''}\u0000${peerId ?? ''}\u0000$isOwn';

  @override
  String? messageSenderLabelSync({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  }) => _senderLabelMemo.sync(
    _senderLabelCacheKey(senderNickname, peerId, isOwn),
    () => messageSenderLabel(
      senderNickname: senderNickname,
      peerId: peerId,
      isOwn: isOwn,
    ),
  );

  @override
  Future<String> messageSenderLabel({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  }) => _senderLabelMemo.loadMemoized(
    _senderLabelCacheKey(senderNickname, peerId, isOwn),
    () async =>
        await _call('messageSenderLabel', {
              'senderNickname': senderNickname,
              'peerId': peerId,
              'isOwn': isOwn,
            })
            as String,
  );

  String _quotedHeaderCacheKey(ReplyRef reply) =>
      '${reply.msgId}\u0000${reply.sender}\u0000${reply.preview}';

  @override
  String? quotedHeaderSync({required ReplyRef reply}) => _quotedHeaderMemo.sync(
    _quotedHeaderCacheKey(reply),
    () => quotedHeader(reply: reply),
  );

  @override
  Future<String> quotedHeader({required ReplyRef reply}) =>
      _quotedHeaderMemo.loadMemoized(
        _quotedHeaderCacheKey(reply),
        () async =>
            await _call('quotedHeader', {'reply': replyToJson(reply)})
                as String,
      );

  @override
  String? editedMarkerSync() =>
      _editedMarkerMemo.sync('', () => editedMarker());

  @override
  Future<String> editedMarker() => _editedMarkerMemo.loadMemoized(
    '',
    () async => await _call('editedMarker') as String,
  );

  @override
  String? formatLogsForCopySync({required List<String> logs}) {
    if (logs.isEmpty) return null;
    return _formatLogsMemo.sync(
      jsonEncode(logs),
      () async => await formatLogsForCopy(logs: logs) as String,
    );
  }

  @override
  Future<String?> formatLogsForCopy({required List<String> logs}) async {
    if (logs.isEmpty) return null;
    return _formatLogsMemo.loadMemoized(
      jsonEncode(logs),
      () async => await _call('formatLogsForCopy', {'logs': logs}) as String,
    );
  }

  Map<String, dynamic> _formatClipboardParams({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
    required String content,
    required bool edited,
    required String timestamp,
    ReplyRef? reply,
    String? attachmentName,
    int? attachmentSize,
  }) => {
    'senderNickname': senderNickname,
    'peerId': peerId,
    'isOwn': isOwn,
    'content': content,
    'edited': edited,
    'timestamp': timestamp,
    'reply': reply == null ? null : replyToJson(reply),
    'attachmentName': attachmentName,
    'attachmentSize': attachmentSize,
  };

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
    final params = _formatClipboardParams(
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
    return _formatClipboardMemo.sync(
      jsonEncode(params),
      () => formatClipboardMessage(
        senderNickname: senderNickname,
        peerId: peerId,
        isOwn: isOwn,
        content: content,
        edited: edited,
        timestamp: timestamp,
        reply: reply,
        attachmentName: attachmentName,
        attachmentSize: attachmentSize,
      ),
    );
  }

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
  }) {
    final params = _formatClipboardParams(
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
    return _formatClipboardMemo.loadMemoized(
      jsonEncode(params),
      () async => await _call('formatClipboardMessage', params) as String,
    );
  }

  @override
  Future<ReplyRef?> replyDraft({
    String? msgId,
    String? senderNickname,
    String? peerId,
    required String content,
    MobileAttachment? attachment,
  }) async {
    final raw = await _call('replyDraft', {
      'msgId': ?msgId,
      'senderNickname': ?senderNickname,
      'peerId': ?peerId,
      'content': content,
      'attachment': ?(attachment == null ? null : attachmentToJson(attachment)),
    });
    return replyFromJson(raw);
  }

  @override
  Future<bool> isAtBottom({
    required int scrollOffset,
    required int total,
    required int visible,
  }) async =>
      await _call('isAtBottom', {
            'scrollOffset': scrollOffset,
            'total': total,
            'visible': visible,
          })
          as bool;

  // ── Attachments ───────────────────────────────────────────────────────────

  @override
  Future<String> resolveAttachmentLocation(String fileId) async {
    await _ensureConnected();
    final transport = _transport;
    if (transport == null) {
      throw Exception('not connected to the node');
    }
    return transport.downloadUrl(fileId);
  }
}
