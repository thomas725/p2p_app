import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/data/chat_message_ext.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/data/shares_json.dart'
    show shareRevisionToPlatformInt64;
import 'package:p2p_app_flutter/src/rust/api.dart'
    show
        BindShareParams,
        CreateShareParams,
        MobileShare,
        RenameShareManifestEntryParams,
        ReviseShareManifestForDeletionParams;
import 'package:p2p_app_flutter/src/rust/shares.dart' show ShareManifest;
import 'package:p2p_app_flutter/src/rust/connected.dart' show LastConnection;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart'
    hide nameOrigin, shortIdTail;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/screens/contact_list.dart';
import 'package:p2p_app_flutter/src/screens/call_screen.dart';
import 'package:p2p_app_flutter/src/screens/dm_chat.dart';
import 'package:p2p_app_flutter/src/screens/group_chat.dart';
import 'package:p2p_app_flutter/src/screens/group_list.dart';
import 'package:p2p_app_flutter/src/screens/log_tab.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';
import 'package:p2p_app_flutter/src/screens/nav_bar.dart';
import 'package:p2p_app_flutter/src/screens/peer_info.dart';
import 'package:p2p_app_flutter/src/screens/share_discovery.dart';
import 'package:p2p_app_flutter/src/screens/share_list.dart'
    show ShareDetailScreen, ShareListScreen;
import 'package:p2p_app_flutter/src/screens/settings.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';
import 'package:p2p_app_flutter/src/util/blocklist.dart';
import 'package:p2p_app_flutter/src/util/event_bus.dart';
import 'package:p2p_app_flutter/src/util/notifications.dart'
    show setFocusedConversation;
import 'package:p2p_app_flutter/src/util/attachments.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';
import 'package:p2p_app_flutter/src/util/share_folders.dart'
    show pickDirectoryOverride, pickFilesOverride;
import 'package:p2p_app_flutter/src/util/share_peers.dart'
    show connectedShareActionPeerIds;

/// Prompt whether to bind an incoming device into this account. Shown when a
/// peer's `device_binding_intro` arrives; accepting mints a signed claim that
/// adds that peer's device to our user's device-set.
///
/// [accept] performs the bind (defaults to the FFI-backed `acceptDeviceBinding`
/// in production; injectable for widget tests).
Future<void> promptDeviceBinding(
  BuildContext context, {
  required String peerId,
  required String displayName,
  required Uint8List devicePubkey,
  required Future<void> Function(String peerId, Uint8List devicePubkey) accept,
}) async {
  final allowed = await showDialog<bool>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: const Text('Link device to my account?'),
      content: Text('Allow $displayName to join your account as a device?'),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(ctx, false),
          child: const Text('Decline'),
        ),
        FilledButton(
          onPressed: () => Navigator.pop(ctx, true),
          child: const Text('Allow'),
        ),
      ],
    ),
  );
  if (allowed == true) {
    await accept(peerId, devicePubkey);
  }
}

/// Prompt for an explicit decision on a signed friend request (phase 3). The
/// invite was already signature-checked and stored by Rust; declining writes no
/// contact and accepting is the only path that may persist one.
///
/// [responder] is the inviter's install peer id from the incoming event: Rust
/// matches it against the stored invite's sender before signing the decision.
/// It is deliberately not this install's own peer id.
///
/// [respond] performs the signed decision (defaults to the FFI-backed
/// `respondFriendRequest` in production; injectable for widget tests).
/// [activeDismissers] lets the caller dismiss a stale dialog when Rust resolves
/// the same request id out of band.
Future<bool?> promptFriendRequest(
  BuildContext context, {
  required String requestId,
  required String responder,
  required String notice,
  required Future<void> Function(
    String requestId,
    String responder,
    bool accepted,
  )
  respond,
  Map<String, VoidCallback>? activeDismissers,
}) async {
  var registered = false;
  final accepted = await showDialog<bool>(
    context: context,
    builder: (ctx) {
      if (!registered) {
        registered = true;
        activeDismissers?[requestId] = () {
          if (ctx.mounted) Navigator.of(ctx).pop();
        };
      }
      return AlertDialog(
        key: const Key('friend-request-dialog'),
        title: const Text('Friend request'),
        content: Text(notice),
        actions: [
          TextButton(
            key: const Key('friend-request-decline'),
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Decline'),
          ),
          FilledButton(
            key: const Key('friend-request-accept'),
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Accept'),
          ),
        ],
      );
    },
  );
  activeDismissers?.remove(requestId);
  if (accepted != null) {
    await respond(requestId, responder, accepted);
  }
  return accepted;
}

/// Root tabbed screen: Broadcast chat, Contacts, Groups, Log, and Settings.
class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key});

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  int _tabIndex = 0;
  MobilePeerStatus? _status;
  String? _error;
  bool _loading = true;
  bool _serviceRunning = false;
  String _networkName = 'test-net';
  bool _atBottom = true;
  int _unreadCount = 0;
  bool _selectionMode = false;
  final Set<int> _selectedIndices = {};

  /// Frozen quote for the next broadcast we send (US-006). Owned by the shell
  /// because BroadcastChat lives inside the IndexedStack; cancelling selection
  /// never clears it — only the Reply affordance or a send does.
  ReplyRef? _replyTo;

  /// A later reply (or a cancel) invalidates any draft still being built.
  int _replyGeneration = 0;

  final List<ChatMessage> _messages = [];

  /// Invalidates history loads that started before a newer one. Combined with
  /// the id merge below, a late DB snapshot can neither drop a live row nor
  /// overwrite a fresher snapshot.
  int _historyGeneration = 0;

  /// One broadcast save at a time, shared by the text composer and the file
  /// picker. Set before the first `await` so a double tap cannot queue a second
  /// send; the composer stays editable while this is true.
  bool _broadcastSending = false;

  /// Canonical roster/groups snapshots. Notifiers let routes pushed from Home
  /// follow refreshes while they stay open instead of rendering the constructor
  /// snapshot; the private getters/setters keep the rest of this screen reading
  /// plain lists.
  final ValueNotifier<List<MobilePeerRecord>> _peerRows = ValueNotifier(
    const [],
  );
  List<MobilePeerRecord> get _peers => _peerRows.value;
  set _peers(List<MobilePeerRecord> rows) => _peerRows.value = rows;

  final ValueNotifier<List<MobileContactRow>> _contactRows = ValueNotifier(
    const [],
  );
  List<MobileContactRow> get _contacts => _contactRows.value;
  set _contacts(List<MobileContactRow> rows) => _contactRows.value = rows;

  /// Peer ids currently muted (on the blocklist). Muted contacts stay in the
  /// roster and keep their history; the Contacts table just marks them.
  Set<String> _blockedPeerIds = <String>{};

  final ValueNotifier<List<MobileGroup>> _groupRows = ValueNotifier(const []);
  List<MobileGroup> get _groups => _groupRows.value;
  set _groups(List<MobileGroup> rows) => _groupRows.value = rows;

  List<MobileShare> _shares = [];

  /// Live view of [_shares] for the already-open File shares route. A detail
  /// route can delete or a list route can create a share, then pop without
  /// rebuilding the route below it; this notifier delivers the new canonical
  /// store contents to that route.
  final ValueNotifier<List<MobileShare>> _shareRows = ValueNotifier(const []);

  /// Rust-rendered "last event" line for share events, shown verbatim by the
  /// File shares route so it matches the TUI Shares tab.
  final ValueNotifier<String?> _shareNotice = ValueNotifier(null);

  /// Offers announced by peers. Rust owns merge/dedup policy
  /// (`mergeDiscoveredShareRows`); this notifier only holds the resulting rows
  /// so an open discovery route sees new `share_offered` events without rebuild.
  final ValueNotifier<List<DiscoveredShare>> _discoveredShares = ValueNotifier(
    const [],
  );
  Future<void> _discoveredMergeQueue = Future<void>.value();

  /// The canonical connected-peer set for share actions, broadcast to any open
  /// network/publish/discovery picker. A notifier lets a picker follow a peer
  /// disconnecting while its route stays open, instead of acting on a stale id
  /// captured when the route was pushed.
  final ValueNotifier<List<String>> _sharePeerIds = ValueNotifier(const []);

  final List<String> _connectedPeerIds = [];
  int get _connectedCount => _connectedPeerIds.length;
  final List<String> _listenAddresses = [];

  /// Single Rust-owned snapshot for the Settings "Last connection lost" row.
  /// A live disconnect supplies the DTO minted at close time; after a restart
  /// Rust's DB-backed fallback supplies the same shape. Dart never assembles
  /// a clock or a display name.
  LastConnection? _lastConnection;

  /// Whether a device-binding intro prompt is already on screen (single-slot).
  bool _deviceBindingPromptActive = false;

  /// call_id of the call currently presented by an open [CallScreen] (null when
  /// none). One session at a time: guards against stacking a second call screen
  /// and against placing an outgoing call while another session is live.
  String? _activeCallId;

  /// This install's user identity for the Settings page: our user ID and the
  /// devices bound into it. Refreshed on Settings-tab open and whenever a
  /// claim exchange changes the local user (accepting an intro binds a foreign
  /// device into our user; a `device_binding_received` binds us into a foreign
  /// user).
  String? _ownUserId;
  List<MobileDeviceInfo> _ownDevices = const [];

  /// Live connection snapshot, broadcast to the Settings page.
  final ValueNotifier<LiveStatus> _liveStatus = ValueNotifier(
    const LiveStatus(
      connectedCount: 0,
      connectedPeerIds: [],
      listenAddresses: [],
    ),
  );

  /// Live node status (peer id, nickname, db url), broadcast to the Settings page.
  final ValueNotifier<MobilePeerStatus?> _statusNotifier =
      ValueNotifier<MobilePeerStatus?>(null);

  /// Latest network-diagnostics snapshot (interfaces, reachability, relay, DHT)
  /// for the Settings page. Polled on open + on the events that change it.
  final ValueNotifier<NetworkDetails?> _networkNotifier =
      ValueNotifier<NetworkDetails?>(null);

  /// Last peer whose DHT lookup produced a dial candidate. Settings uses it to
  /// offer an explicit signed friend request; a failed lookup leaves it null so
  /// no stale peer can be invited.
  final ValueNotifier<String?> _lastPeerLookup = ValueNotifier<String?>(null);

  /// Request ids with an open decision dialog; retransmits are idempotent and
  /// must not stack a second prompt on top of the first.
  final Set<String> _activeFriendRequests = {};
  final Map<String, VoidCallback> _friendRequestDismissers = {};

  /// Periodic refresh while the Settings tab is visible.
  Timer? _networkRefreshTimer;

  Future<void> _refreshNetworkDetails() async {
    try {
      final details = await nodeApi.getNetworkDetails();
      if (mounted) _networkNotifier.value = details;
    } catch (_) {}
  }

  void _stopNetworkRefresh() {
    _networkRefreshTimer?.cancel();
    _networkRefreshTimer = null;
  }

  void _syncLiveStatus() {
    _liveStatus.value = LiveStatus(
      connectedCount: _connectedCount,
      connectedPeerIds: List<String>.from(_connectedPeerIds),
      listenAddresses: List<String>.from(_listenAddresses),
      lastConnection: _lastConnection,
    );
    final sharePeerIds = connectedShareActionPeerIds(_connectedPeerIds);
    if (!listEquals(_sharePeerIds.value, sharePeerIds)) {
      _sharePeerIds.value = sharePeerIds;
    }
  }

  void _syncStatus() {
    _statusNotifier.value = _status;
  }

  /// Re-fetch the node status when the Settings tab is (re)opened so it always
  /// shows current data even if it was offscreen when something changed.
  Future<void> _refreshSettingsOnOpen() async {
    await _refreshNetworkDetails();
    if (!_serviceRunning) return;
    // Load the Rust-owned last-connected fallback. Live disconnect events win
    // while this session has one, so only fill it when none has been seen.
    if (_lastConnection == null) {
      try {
        final last = await nodeApi.getLastConnection();
        if (mounted && last != null && _lastConnection == null) {
          setState(() => _lastConnection = last);
        }
      } catch (_) {}
    }
    try {
      final status = await nodeApi.getMobilePeerStatus();
      if (mounted) {
        _status = status;
        _syncStatus();
        _syncLiveStatus();
      }
    } catch (_) {}
    await _refreshIdentity();
  }

  /// Resolve our user ID + bound devices through the Rust bindings (the single
  /// source of truth for the identity layer) and surface them on Settings.
  Future<void> _refreshIdentity() async {
    try {
      final userId = await nodeApi.getMyUserId();
      List<MobileDeviceInfo> devices = const [];
      if (userId != null) {
        devices = await nodeApi.getUserDevices(userId: userId);
      }
      if (!mounted) return;
      setState(() {
        _ownUserId = userId;
        _ownDevices = devices;
      });
    } catch (_) {}
  }

  @override
  void initState() {
    super.initState();
    setEventSink(_handleSwarmEvent);
    // The home screen's broadcast chat is the visible conversation only while
    // the Chat tab is selected; DM/group screens override this on top.
    setFocusedConversation(_tabIndex == 0 ? 'broadcast' : null);
    _scrollController.addListener(_onScroll);
    _init();
  }

  @override
  void dispose() {
    setFocusedConversation(null);
    _scrollController.removeListener(_onScroll);
    setEventSink(null);
    _scrollController.dispose();
    _stopNetworkRefresh();
    _liveStatus.dispose();
    _statusNotifier.dispose();
    _networkNotifier.dispose();
    _lastPeerLookup.dispose();
    _peerRows.dispose();
    _contactRows.dispose();
    _groupRows.dispose();
    _discoveredShares.dispose();
    _sharePeerIds.dispose();
    _shareRows.dispose();
    _shareNotice.dispose();
    super.dispose();
  }

  Future<void> _onScroll() async {
    if (!_scrollController.hasClients) return;
    final atBottom = await chatScrollAtBottom(_scrollController.position);
    if (!mounted || atBottom == _atBottom) return;
    setState(() {
      _atBottom = atBottom;
      if (_atBottom) _unreadCount = 0;
    });
    // The user has actually read up to the newest broadcast: persist the
    // viewed watermark in Rust so every frontend agrees on the next launch,
    // even when they got here by natural scrolling (not the jump button).
    if (atBottom) unawaited(nodeApi.markBroadcastViewed());
  }

  void _onBubbleDoubleTap(int index) {
    setState(() {
      _selectionMode = true;
      _selectedIndices.add(index);
    });
  }

  void _onBubbleTap(int index) {
    if (!_selectionMode) return;
    setState(() {
      if (_selectedIndices.contains(index)) {
        _selectedIndices.remove(index);
        if (_selectedIndices.isEmpty) _selectionMode = false;
      } else {
        _selectedIndices.add(index);
      }
    });
  }

  void _cancelSelection() {
    setState(() {
      _selectionMode = false;
      _selectedIndices.clear();
    });
  }

  /// Capture a single selected row as the next broadcast's quote. The draft is
  /// independent of selection mode, so clearing that mode keeps it visible.
  void _onReply(int index) async {
    if (index < 0 || index >= _messages.length) return;
    final generation = ++_replyGeneration;
    final draft = await replyDraftFor(_messages[index]);
    if (!mounted || generation != _replyGeneration || draft == null) return;
    setState(() => _replyTo = draft);
  }

  void _cancelReply() {
    _replyGeneration++;
    setState(() => _replyTo = null);
  }

  Future<void> _copySelected() async {
    try {
      await copySelectedMessages(context, _messages, _selectedIndices);
    } finally {
      _cancelSelection();
    }
  }

  Future<void> _editSelected() async {
    final edited = await editSelectedMessage(
      context,
      _messages,
      _selectedIndices,
      isGroup: false,
    );
    if (!mounted || edited == null) return;
    setState(() {
      final idx = _messages.indexWhere((m) => m.id == edited.id);
      if (idx >= 0) _messages[idx] = edited;
      _selectionMode = false;
      _selectedIndices.clear();
    });
  }

  Future<void> _deleteSelected() async {
    final deleted = await deleteSelectedMessages(
      context,
      _messages,
      _selectedIndices,
      isGroup: false,
    );
    if (!mounted) return;
    setState(() {
      _messages.removeWhere((m) => deleted.contains(m.id));
      _selectionMode = false;
      _selectedIndices.clear();
    });
    if (_atBottom) unawaited(nodeApi.markBroadcastViewed());
  }

  /// Show an operational failure without replacing the whole app. Startup
  /// failures use [_error] (which offers Retry); send/toggle/share failures are
  /// transient and must leave the rest of the UI usable.
  void _showError(Object e) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..clearSnackBars()
      ..showSnackBar(SnackBar(content: Text(e.toString())));
  }

  /// Ask once, before the node is built, whether public discovery may be used.
  /// The copy is shared with the TUI's first-run prompt in
  /// `docs/peer_discovery_by_id.md`.
  Future<void> _ensurePublicDhtConsent() async {
    String choice;
    try {
      choice = await nodeApi.getPublicDhtChoice();
    } catch (e) {
      debugPrint('Failed to read public-DHT choice: $e');
      return;
    }
    if (choice != 'unset' || !mounted) {
      return;
    }
    final enable = await showDialog<bool>(
      context: context,
      barrierDismissible: false,
      builder: (context) => AlertDialog(
        key: const Key('public-dht-consent-dialog'),
        title: const Text('Public peer discovery?'),
        content: const Text(
          'Public peer discovery lets friends find you by Peer ID through '
          'public IPFS bootstrap nodes. It connects to those nodes and shares '
          'your reachable addresses. You can keep the app local to your LAN '
          'instead.',
        ),
        actions: [
          TextButton(
            key: const Key('public-dht-consent-local'),
            onPressed: () => Navigator.of(context).pop(false),
            child: const Text('Keep local only'),
          ),
          FilledButton(
            key: const Key('public-dht-consent-enable'),
            onPressed: () => Navigator.of(context).pop(true),
            child: const Text('Enable public discovery'),
          ),
        ],
      ),
    );
    if (enable == null) {
      return;
    }
    try {
      await nodeApi.setPublicDhtEnabled(enabled: enable);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Public discovery choice not saved: $e')),
        );
      }
    }
  }

  Future<void> _init() async {
    // Retry re-enters here from the full-screen error view. Clear the error and
    // restore the spinner first, otherwise a successful retry would rebuild
    // straight back into the error view with the stale message.
    setState(() {
      _error = null;
      _loading = true;
    });
    try {
      bool running = false;
      if (isAndroid) {
        running =
            await serviceChannel.invokeMethod<bool>('isServiceRunning') ??
            false;
      }
      if (isAndroid) {
        await nodeApi.initMobileDatabase(dbPath: defaultDbPath);
      }
      // The node has not started yet on this path, so this is the only place
      // where the first-run public-DHT answer can still gate discovery. Web and
      // an already-running Android service own their node elsewhere; their
      // choice is made in Settings and applied on the next start.
      if (!running && !nodeApi.isRemoteTransport) {
        await _ensurePublicDhtConsent();
      }
      final status = await nodeApi.getMobilePeerStatus();
      String networkName = _networkName;
      try {
        networkName = await nodeApi.chatTopic();
      } catch (_) {}
      if (!mounted) return;
      setState(() {
        // The web client is always attached to a server-owned node (its
        // lifecycle belongs to `p2p_chat_server`), so never auto-start one.
        _serviceRunning = running || nodeApi.isRemoteTransport;
        _status = status;
        _loading = false;
        _networkName = networkName;
      });
      _syncStatus();
      _syncLiveStatus();
      await _loadHistory();
      await _refreshRoster();
      await _refreshGroups();
      await _refreshShares();
      await _scrollToFirstUnread();
      // Auto-start the node (on Android this also starts the foreground service)
      if (!_serviceRunning) {
        await _toggleService();
      } else if (nodeApi.isRemoteTransport) {
        // Events are server-pushed on the remote transport; registering the
        // sink is all that's needed.
        startEventPolling();
      }
    } catch (e) {
      setState(() {
        _error = e.toString();
        _loading = false;
      });
    }
  }

  Future<void> _loadHistory() async {
    final generation = ++_historyGeneration;
    try {
      final messages = await nodeApi.loadBroadcastMessages(limit: 200);
      if (!mounted || generation != _historyGeneration) return;
      setState(() {
        // A live broadcast can append while this fetch is in flight, and a
        // newer load can supersede it entirely. Keep rows the snapshot does not
        // know about instead of clearing them with an older DB snapshot.
        final historyIds = messages.map((m) => m.id).toSet();
        final live = _messages
            .where((m) => !historyIds.contains(m.id))
            .toList();
        _messages
          ..clear()
          ..addAll(messages)
          ..addAll(live);
      });
    } catch (_) {}
  }

  /// Sequence for roster loads, and the newest one that has successfully
  /// written state. Messages, connection events and settings writes can all
  /// start a load while another is in flight; an older load must never
  /// overwrite a newer snapshot. A failed newer load leaves the last successful
  /// sequence untouched, so an older successful load can still apply.
  int _rosterLoadSequence = 0;
  int _lastRosterWrite = -1;

  /// Refresh the whole roster in one canonical pass: peer list + stats (used by
  /// Settings and broadcast-sender resolution), aggregated Contacts rows and
  /// the blocklist. Only the newest successful load may write the snapshot.
  Future<void> _refreshRoster() async {
    final sequence = ++_rosterLoadSequence;
    try {
      final rows = await nodeApi.getPeersWithStats();
      final peers = <MobilePeerRecord>[];
      for (final row in rows) {
        peers.add(
          MobilePeerRecord(
            peerId: row.peerId,
            firstSeen: row.firstSeen,
            lastSeen: row.lastSeen,
            nickname: row.nickname,
            localNickname: row.localNickname,
            displayName: row.displayName,
          ),
        );
      }
      final contacts = await nodeApi.getContactsWithStats();
      final blocked = await nodeApi.listBlockedPeers();
      if (mounted && sequence > _lastRosterWrite) {
        setState(() {
          _peers = peers;
          _contacts = contacts;
          _blockedPeerIds = {...blocked};
        });
        _lastRosterWrite = sequence;
      }
    } catch (_) {
      // Keep the last known roster visible: a failed refresh is not a reason to
      // pretend the peer list became empty.
    }
  }

  /// Toggle this device's blocklist entry, then refresh the roster so the
  /// Contacts marker reflects the new state. The toggle itself is Rust's
  /// (shared `togglePeerBlock` helper); this only adds the marker refresh.
  Future<bool> _togglePeerBlock(String peerId) async {
    final blocked = await togglePeerBlock(peerId);
    await _refreshRoster();
    return blocked;
  }

  /// Sequence for group-list loads and direct writes. Incoming messages,
  /// accepted invites and service toggles can all start a load while another is
  /// in flight; only the newest successful write may replace the snapshot.
  int _groupLoadSequence = 0;
  int _lastGroupWrite = -1;

  /// Apply a group snapshot and advance its sequence. Loads pass the sequence
  /// they captured so an older read cannot overwrite a newer direct write.
  void _applyGroups(List<MobileGroup> groups, {int? sequence}) {
    final write = sequence ?? ++_groupLoadSequence;
    _lastGroupWrite = write;
    _groups = groups;
  }

  Future<void> _refreshGroups() async {
    final sequence = ++_groupLoadSequence;
    try {
      final groups = await nodeApi.listGroups();
      if (mounted && sequence > _lastGroupWrite) {
        setState(() => _applyGroups(groups, sequence: sequence));
      }
    } catch (_) {}
  }

  /// Sequence for share-list loads. Share events, route pop callbacks and
  /// detail actions can all start a reload while another is in flight; only the
  /// newest successful read may replace the list and its notifier.
  int _shareLoadSequence = 0;
  int _lastShareWrite = -1;

  /// Refresh the read-only share list. New manifests arrive on the event bus;
  /// the loader itself is the same Rust facade both transports expose.
  Future<void> _refreshShares() async {
    final sequence = ++_shareLoadSequence;
    try {
      final shares = await nodeApi.listShares();
      if (mounted && sequence > _lastShareWrite) {
        setState(() {
          _shares = shares;
          _shareRows.value = shares;
        });
        _lastShareWrite = sequence;
      }
    } catch (_) {}
  }

  /// Keep the Rust-built notice from a share event so an already-open File
  /// shares route can show the same "Last event" line as the TUI.
  void _recordShareNotice(SwarmEventJson event) {
    final notice = event.notice;
    if (notice != null && notice.isNotEmpty) _shareNotice.value = notice;
  }

  /// Keep the Rust-built offer from a `share_offered` event in the discovery
  /// notifier. Rust parses the wire advertisement into a typed DTO and owns the
  /// merge/dedup policy; Dart only keeps the resulting list as UI state.
  ///
  /// Merges are serialized so two rapid offers cannot read the same stale rows.
  void _recordDiscoveredOffer(SwarmEventJson event) {
    final offer = event.shareOffer;
    final peerId = event.peerId;
    if (offer == null || peerId == null) return;
    _discoveredMergeQueue = _discoveredMergeQueue.catchError((_) {}).then((
      _,
    ) async {
      _discoveredShares.value = await nodeApi.mergeDiscoveredShareRows(
        rows: _discoveredShares.value,
        peerId: peerId,
        offer: offer,
      );
    });
  }

  Future<void> _createGroup(String name) async {
    await nodeApi.createGroup(name: name);
    await _refreshGroups();
  }

  /// Leave a group: delete its local rows + unsubscribe, then refresh the list.
  /// Leaving is local-only — other members keep the history. A confirmation
  /// dialog lives in [GroupList].
  Future<void> _leaveGroup(MobileGroup group) async {
    await nodeApi.deleteGroup(groupId: group.groupId);
    await _refreshGroups();
  }

  /// Persist a per-peer local nickname (this install only), then refresh the
  /// roster. Returns the refreshed record so an open PeerInfo page reflects the
  /// edit immediately; null when the peer is no longer in the roster.
  Future<MobilePeerRecord?> _setPeerNickname(
    MobilePeerRecord peer,
    String nickname,
  ) async {
    await nodeApi.setPeerLocalNickname(peerId: peer.peerId, nickname: nickname);
    await _refreshRoster();
    return _peers.where((p) => p.peerId == peer.peerId).firstOrNull;
  }

  /// Set or clear (`null`) the owner-side nickname for a bound user contact,
  /// then refresh the roster so Rust's resolved display names update.
  /// `ContactList` only exposes the callback on `isUser` rows; the Rust writer
  /// independently refuses a non-user target, so there is no Dart-side guard
  /// that could report success without writing.
  Future<void> _setContactNickname(
    MobileContactRow contact,
    String? nickname,
  ) async {
    await nodeApi.setContactNickname(
      contactUserId: contact.contactId,
      nickname: nickname,
    );
    await _refreshRoster();
  }

  /// Resolve a peer id to the best available display name: roster entry,
  /// Rust-owned resolver, then local short-id fallback.
  Future<String> _displayNameForPeer(String peerId) async {
    final peer = _peers.where((p) => p.peerId == peerId).firstOrNull;
    if (peer != null) return peer.displayName;
    try {
      return await nodeApi.peerDisplayNameOrShort(peerId);
    } catch (_) {
      return shortIdTail(peerId);
    }
  }

  /// Prompt to bind an incoming device into this account. Single-slot, like the
  /// TUI: a retransmit or second intro is dropped while one prompt is active.
  Future<void> _handleDeviceBindingIntro(
    String peerId,
    Uint8List devicePubkey,
  ) async {
    if (_deviceBindingPromptActive) {
      debugPrint('Device-binding intro dropped: a prompt is already active');
      return;
    }
    _deviceBindingPromptActive = true;
    final displayName = await _displayNameForPeer(peerId);
    if (!mounted) {
      _deviceBindingPromptActive = false;
      return;
    }
    try {
      await promptDeviceBinding(
        context,
        peerId: peerId,
        displayName: displayName,
        devicePubkey: devicePubkey,
        accept: (id, pubkey) async {
          await nodeApi.acceptDeviceBinding(peerId: id, devicePubkey: pubkey);
          if (!mounted) return;
          _refreshRoster();
          _refreshIdentity();
        },
      );
    } catch (e) {
      debugPrint('Failed to handle device-binding intro: $e');
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text('Device binding failed: $e')));
      }
    } finally {
      _deviceBindingPromptActive = false;
    }
  }

  /// Accept an incoming group invite: persist membership + subscribe (like the
  /// TUI) and refresh the Groups list so the accepted group appears.
  Future<void> _acceptInvite(String groupId) async {
    try {
      final group = await nodeApi.acceptGroupInvite(groupId: groupId);
      if (mounted) {
        setState(() {
          final updated = List<MobileGroup>.from(_groups);
          if (!updated.any((g) => g.groupId == group.groupId)) {
            updated.add(group);
          }
          _applyGroups(updated);
        });
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Joined group: ${group.displayName}'),
            duration: const Duration(seconds: 2),
          ),
        );
      }
    } catch (e) {
      debugPrint('Failed to accept group invite: $e');
    } finally {
      _refreshGroups();
    }
  }

  /// Send the local decision for a verified friend request. [responder] is the
  /// inviter's peer id carried by the incoming event: Rust checks it against the
  /// stored invite before signing, so a stale/foreign id cannot decide another
  /// invite. This install's own peer id would never match that stored sender.
  Future<void> _respondFriendRequest(
    String requestId,
    String responder,
    bool accepted,
  ) async {
    try {
      await nodeApi.respondFriendRequest(
        requestId: requestId,
        responder: responder,
        accepted: accepted,
      );
      if (accepted) {
        // Rust persists on the accept path before the response is sent; the
        // roster refresh is only display-side and never creates the contact.
        _refreshRoster();
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Could not answer friend request: $e')),
        );
      }
    }
  }

  void _handleSwarmEvent(SwarmEventJson event) {
    if (!mounted) return;
    switch (event.eventType) {
      case 'broadcast':
        if (event.content != null && event.peerId != null) {
          _saveIncomingBroadcast(
            event.content!,
            event.peerId!,
            event.nickname,
            event.latency,
            msgId: event.msgId,
            replyTo: event.replyTo,
            attachment: event.attachment,
            encrypted: event.encrypted,
          );
        } else if (event.nickname != null) {
          // A nickname without a message still updates the display name.
          _refreshRoster();
        }
        break;
      case 'dm':
        // Persist incoming DMs for history. They must never be appended to the
        // broadcast chat; an open DmChatScreen owns the event sink and persists
        // its own messages, so this path only runs while no DM screen is open.
        if (event.content != null && event.peerId != null) {
          _persistIncomingDm(
            event.content!,
            event.peerId!,
            event.nickname,
            event.latency,
            msgId: event.msgId,
            replyTo: event.replyTo,
            attachment: event.attachment,
            encrypted: event.encrypted,
          );
        } else if (event.nickname != null) {
          // A nickname without a message still updates the display name.
          _refreshRoster();
        }
        break;
      case 'group_message':
        // Incoming group messages are persisted by the Rust swarm handler; a
        // new message means the group's member set may have changed, so refresh
        // the list (counts stay in sync even when no group chat is open).
        _refreshGroups();
        break;
      case 'group_invite':
        // Accept incoming group invites (record local membership + subscribe),
        // mirroring the TUI's auto-accept behavior, then surface the group.
        if (event.groupId != null) {
          _acceptInvite(event.groupId!);
        }
        break;
      // Updated/rejected events mutate persisted rows in Rust, so the UI just
      // reloads. An offer is different: nothing is persisted until the user
      // accepts it, so Home keeps it for the discovery route. The notice is
      // rendered in Rust and shown verbatim by an open File shares route.
      case 'share_offered':
        _recordShareNotice(event);
        _recordDiscoveredOffer(event);
        _refreshShares();
        break;
      case 'share_updated':
      case 'share_rejected':
        _recordShareNotice(event);
        _refreshShares();
        break;
      case 'device_binding_intro':
        // A peer advertises its device for binding into our account. Prompt
        // the account holder; only an explicit Allow mints the claim.
        if (event.peerId != null && event.devicePubkey != null) {
          _handleDeviceBindingIntro(event.peerId!, event.devicePubkey!);
        }
        break;
      case 'device_binding_received':
        // Our account gained a device (e.g. we accepted a peer's intro), so
        // the roster's user-grouping may have changed.
        _refreshRoster();
        _refreshIdentity();
        final notice = event.content;
        if (mounted && notice != null && notice.isNotEmpty) {
          ScaffoldMessenger.of(
            context,
          ).showSnackBar(SnackBar(content: Text(notice)));
        }
        break;
      case 'peer_connected':
        setState(() {
          if (event.peerId != null &&
              !_connectedPeerIds.contains(event.peerId!)) {
            _connectedPeerIds.add(event.peerId!);
          }
        });
        _refreshRoster();
        break;
      case 'peer_discovered':
        _refreshRoster();
        break;
      case 'peer_lookup_result':
        // Rust owns the wording and the canonical dial decision. The query is
        // ephemeral: no roster write happens until an explicit friend request.
        // Rust fills `address` only when it found a dial candidate, so a failed
        // lookup can never leave a stale friend-request target behind.
        if (event.address != null && event.peerId != null) {
          _lastPeerLookup.value = event.peerId;
        } else {
          _lastPeerLookup.value = null;
        }
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(event.content ?? 'Peer lookup finished'),
            duration: const Duration(seconds: 3),
          ),
        );
        break;
      case 'friend_request_incoming':
        // Rust already verified the signature and stored the invite. The dialog
        // is the explicit consent step; no contact is persisted before it.
        if (event.requestId != null &&
            event.peerId != null &&
            _activeFriendRequests.add(event.requestId!)) {
          unawaited(
            promptFriendRequest(
                  context,
                  requestId: event.requestId!,
                  responder: event.peerId!,
                  notice:
                      event.notice ??
                      event.content ??
                      'Friend request received',
                  respond: _respondFriendRequest,
                  activeDismissers: _friendRequestDismissers,
                )
                .catchError((Object e) {
                  debugPrint('Failed to handle friend request: $e');
                  if (mounted) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      SnackBar(content: Text('Friend request failed: $e')),
                    );
                  }
                  return null;
                })
                .whenComplete(() {
                  _activeFriendRequests.remove(event.requestId);
                  _friendRequestDismissers.remove(event.requestId);
                }),
          );
        }
        break;
      case 'friend_request_resolved':
        final requestId = event.requestId;
        if (requestId != null) {
          _friendRequestDismissers.remove(requestId)?.call();
          _activeFriendRequests.remove(requestId);
        }
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(
                event.notice ?? event.content ?? 'Friend request resolved',
              ),
              duration: const Duration(seconds: 3),
            ),
          );
        }
        if (event.content == 'accept') {
          _refreshRoster();
        }
        break;
      case 'receipt':
        // A recipient acknowledged one of our messages: light up its delivery
        // tick in the broadcast chat (DMs are owned by DmChatScreen, which also
        // watches receipts; history reloads read the flag from the DB).
        if (event.msgId != null) {
          _markConfirmed(event.msgId!);
        }
        break;
      case 'reaction':
        // A reaction changed on a message this view may show. Rust owns the
        // aggregated chips; the event carries only the wire id.
        if (event.msgId != null) {
          unawaited(_applyReaction(event.msgId!));
        }
        break;
      case 'peer_disconnected':
        setState(() {
          if (event.peerId != null) {
            _connectedPeerIds.remove(event.peerId!);
          }
          // Rust mints the timestamp at close time and resolves the display
          // name from the canonical lookup, so use its DTO verbatim — never
          // assemble a clock or petname here.
          _lastConnection = event.lastConnection;
        });
        _refreshRoster();
        break;
      case 'listen_addr':
        if (event.address != null &&
            !_listenAddresses.contains(event.address)) {
          setState(() => _listenAddresses.add(event.address!));
        }
        _refreshNetworkDetails();
        break;
      // AutoNAT / DCUtR / relay reachability changed: the Rust snapshot is
      // authoritative, so just re-poll it for the Settings view.
      case 'external_address':
      case 'nat_status':
      case 'hole_punch':
        _refreshNetworkDetails();
        break;
      case 'call_invite':
        // An incoming call ring: open the call screen (or implicitly decline
        // while another call is already active — one session at a time).
        if (event.peerId != null && event.content != null) {
          _handleCallInvite(event.peerId!, event.content!);
        }
        break;
    }
    _syncLiveStatus();
  }

  /// Flip the delivery tick on the broadcast message a `receipt` acknowledged.
  /// A no-op for unknown ids (e.g. a DM's receipt, or a message not loaded here).
  void _markConfirmed(String msgId) {
    final idx = confirmedMessageIndex(_messages, msgId);
    if (idx < 0 || _messages[idx].confirmed) return;
    setState(() => _messages[idx] = _messages[idx].withConfirmed(true));
  }

  /// Refresh chips for a live reaction event (US-008) on any matching row.
  Future<void> _applyReaction(String msgId) async {
    await applyReactionEvent(_messages, msgId);
    if (mounted) setState(() {});
  }

  /// Toggle a reaction from a chip tap, applying the canonical returned chips.
  /// The wire id is the stable target: an arrival or delete between the tap and
  /// Rust's answer can move or remove the original row.
  Future<void> _onReact(String msgId, String emoji) async {
    await toggleReaction(_messages, msgId, emoji);
    if (mounted) setState(() {});
  }

  Future<void> _handleCallInvite(String peerId, String callId) async {
    if (_activeCallId != null) {
      // We're already in a session; decline the new ring so its caller stops
      // ringing us. Best-effort — the caller times out the invite anyway.
      try {
        await nodeApi.sendCallSignal(
          peerId: peerId,
          callId: callId,
          kind: 'reject',
        );
      } catch (e) {
        debugPrint('Failed to decline concurrent call: $e');
      }
      return;
    }
    final displayName = await _displayNameForPeer(peerId);
    if (!mounted) return;
    _activeCallId = callId;
    await Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => CallScreen(
          peerId: peerId,
          displayName: displayName,
          callId: callId,
          initialPhase: CallScreenPhase.ringing,
          onNavigate: _navigateToTab,
          currentTab: 0,
        ),
      ),
    );
    // Back from the call; drop the live-session guard (the CallScreen has
    // already restored the event sink on dispose).
    if (mounted) setState(() => _activeCallId = null);
  }

  /// Append an incoming broadcast to the chat. `latency` is the live
  /// round-trip time the event carried (the TUI renders it inline; it is
  /// decoration only and never persisted).
  Future<void> _saveIncomingBroadcast(
    String content,
    String peerId,
    String? nickname,
    String? latency, {
    String? msgId,
    ReplyRef? replyTo,
    required bool encrypted,
    MobileAttachment? attachment,
  }) async {
    try {
      final msg = await nodeApi.saveIncomingMessage(
        content: content,
        peerId: peerId,
        isDirect: false,
        nickname: nickname,
        latency: latency,
        msgId: msgId,
        replyTo: replyTo,
        attachment: attachment,
        encrypted: encrypted,
      );
      if (mounted) {
        setState(() {
          _messages.add(msg);
          if (!_atBottom) _unreadCount++;
        });
        _scrollToBottom();
        // Every message changes the sender's last-seen and the contact's
        // counts. Refresh after the write so Contacts matches the TUI even
        // when the envelope carries no nickname (common after first contact).
        await _refreshRoster();
      }
    } catch (e) {
      debugPrint('Failed to save incoming: $e');
    }
  }

  /// Persist an incoming DM without displaying it in the broadcast chat.
  Future<void> _persistIncomingDm(
    String content,
    String peerId,
    String? nickname,
    String? latency, {
    String? msgId,
    ReplyRef? replyTo,
    required bool encrypted,
    MobileAttachment? attachment,
  }) async {
    try {
      await nodeApi.saveIncomingMessage(
        content: content,
        peerId: peerId,
        isDirect: true,
        nickname: nickname,
        latency: latency,
        msgId: msgId,
        replyTo: replyTo,
        attachment: attachment,
        encrypted: encrypted,
      );
      // DMs update the contact's aggregate count even without a nickname.
      if (mounted) await _refreshRoster();
    } catch (e) {
      debugPrint('Failed to save incoming DM: $e');
    }
  }

  final _scrollController = ScrollController();

  void _scrollToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_scrollController.hasClients && _atBottom) {
        _scrollController.jumpTo(_scrollController.position.maxScrollExtent);
      }
    });
  }

  void _forceScrollToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_scrollController.hasClients) {
        _scrollController.jumpTo(_scrollController.position.maxScrollExtent);
        setState(() {
          _atBottom = true;
          _unreadCount = 0;
        });
      }
    });
    unawaited(nodeApi.markBroadcastViewed());
  }

  Future<void> _scrollToFirstUnread() async {
    // Rust owns the watermark, so every transport agrees after a restart. The
    // count is DB-backed: it cannot drift when history is capped or trimmed.
    final unreadCount = await nodeApi.getBroadcastUnreadCount();

    if (unreadCount > 0 && _messages.isNotEmpty) {
      // This read happens after an `await`, so a frame may already show zero
      // unread. Publish the count or the "N new" banner never appears until an
      // unrelated rebuild happens.
      if (!mounted) return;
      setState(() => _unreadCount = unreadCount);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (_scrollController.hasClients) {
          // Unread rows are the newest ones, so they sit at the tail of the
          // loaded window. Clamp covers a window shorter than the count.
          final firstUnreadIndex = (_messages.length - unreadCount).clamp(
            0,
            _messages.length - 1,
          );
          final targetOffset = (firstUnreadIndex * 70.0) - 20.0;
          _scrollController.jumpTo(
            targetOffset.clamp(0.0, _scrollController.position.maxScrollExtent),
          );
        }
      });
    } else {
      _forceScrollToBottom();
    }
  }

  Future<bool> _sendBroadcast(String text) async {
    if (_broadcastSending || text.isEmpty) return false;
    final reply = _replyTo;
    setState(() => _broadcastSending = true);
    try {
      final msg = await nodeApi.saveOutgoingBroadcast(
        content: text,
        replyTo: reply,
      );
      if (!mounted) return false;
      setState(() {
        _messages.add(msg);
        if (identical(_replyTo, reply)) _replyTo = null;
      });
      _forceScrollToBottom();
      return true;
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text('Failed to send broadcast: $e')));
      }
      return false;
    } finally {
      if (mounted) setState(() => _broadcastSending = false);
    }
  }

  /// Pick a file and send it as an attachment-only broadcast (files lane §12).
  /// Native picks send by path; web picks upload the picked bytes.
  Future<void> _pickAndSendBroadcast() async {
    if (_broadcastSending) return;
    setState(() => _broadcastSending = true);
    try {
      final picked = await pickFileOverride();
      if (!mounted || picked == null) return;
      final reply = _replyTo;
      final msg = await nodeApi.saveOutgoingBroadcast(
        content: '',
        attachmentPath: picked.path,
        attachmentBytes: picked.bytes,
        attachmentName: picked.name,
        replyTo: reply,
      );
      if (!mounted) return;
      setState(() {
        _messages.add(msg);
        if (identical(_replyTo, reply)) _replyTo = null;
      });
      _forceScrollToBottom();
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Failed to send broadcast attachment: $e')),
        );
      }
    } finally {
      if (mounted) setState(() => _broadcastSending = false);
    }
  }

  /// Resolve and open a received attachment's stored blob.
  Future<void> _openBroadcastAttachment(ChatMessage msg) async {
    final error = await openAttachedFile(msg);
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..clearSnackBars()
      ..showSnackBar(
        SnackBar(
          content: Text(error ?? 'Opening ${msg.attachment?.name}'),
          duration: const Duration(seconds: 2),
        ),
      );
  }

  Future<void> _toggleService() async {
    try {
      if (_serviceRunning) {
        if (isAndroid) {
          await serviceChannel.invokeMethod('stopService');
        }
        stopEventPolling();
        await nodeApi.stopNode();
        setState(() {
          _serviceRunning = false;
          _connectedPeerIds.clear();
          _listenAddresses.clear();
          _applyGroups(const []);
          _lastConnection = null;
        });
        _syncLiveStatus();
      } else {
        if (isAndroid) {
          await serviceChannel.invokeMethod('startService', {
            'dbPath': defaultDbPath,
          });
        }
        if (isAndroid) {
          await nodeApi.startNode(dbPath: defaultDbPath);
        } else {
          await nodeApi.startNodeAuto();
        }
        setState(() {
          _serviceRunning = true;
          _connectedPeerIds.clear();
          _listenAddresses.clear();
          _lastConnection = null;
        });
        final status = await nodeApi.getMobilePeerStatus();
        setState(() => _status = status);
        _syncStatus();
        _syncLiveStatus();
        // Load history/peers BEFORE the poller forwards live events: a message
        // that arrives while polling is already forwarding would otherwise be
        // appended, then wiped out a moment later when this reload `clear()`s
        // the list with a snapshot that predates the new insert.
        await _loadHistory();
        await _refreshRoster();
        await _refreshGroups();
        startEventPolling();
      }
    } catch (e) {
      _showError(e);
    }
  }

  Future<void> _shareApk() async {
    if (!isAndroid) return;
    try {
      await serviceChannel.invokeMethod('shareApk');
    } catch (e) {
      _showError(e);
    }
  }

  // Switch the main tab from a full-screen route (peer info / DM / group chat)
  // so the user can navigate without the back button.
  void _navigateToTab(int i) {
    setState(() => _tabIndex = i);
    // Only the Chat tab shows the broadcast conversation; every other tab has
    // no focused chat, so system notifications should fire for broadcasts.
    setFocusedConversation(i == 0 ? 'broadcast' : null);
    if (i == 4) _refreshSettingsOnOpen();
  }

  /// Materialize a [MobilePeerRecord] from an exact device row (the peer-info
  /// and DM screens take a peer, not a contact).
  MobilePeerRecord _deviceToPeer(MobileContactDevice device) {
    return MobilePeerRecord(
      peerId: device.peerId,
      firstSeen: device.firstSeen,
      lastSeen: device.lastSeen,
      nickname: device.receivedNickname,
      localNickname: device.localNickname,
      displayName: device.displayName,
    );
  }

  /// The contact row that owns [peerId]'s device, or null when it isn't in the
  /// roster. Its aggregate stats back the Peer Info page (matching the row the
  /// user clicked, and the TUI's contact-row lookup).
  MobileContactRow? _contactForPeer(String peerId) {
    for (final contact in _contacts) {
      if (contact.deviceRows.any((d) => d.peerId == peerId)) return contact;
    }
    return null;
  }

  NameOrigin _resolveNameOrigin({
    String? localNickname,
    String? receivedNickname,
  }) {
    try {
      final rust = nodeApi.nameOriginSync(
        localNickname: localNickname,
        receivedNickname: receivedNickname,
      );
      if (rust != null) return rust;
    } catch (_) {
      // RustLib may be unavailable (e.g. widget tests); fall back to the
      // canonical Dart mirror of the rule.
    }
    return nameOrigin(
      localNickname: localNickname,
      receivedNickname: receivedNickname,
    );
  }

  /// Contact rows pass their best device ([MobileContactRow.deviceRows] is
  /// sorted by the canonical model, so the first device is the newest); device
  /// sub-rows pass the exact device the row represents.
  void _openPeerInfo(MobileContactRow contact, MobileContactDevice device) {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => PeerInfoScreen(
          peer: _deviceToPeer(device),
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 1,
          onCall: (p) => _startCallTo(p.peerId, p.displayName),
          onEditLocalNickname: _setPeerNickname,
          contact: contact,
          loadQuality: nodeApi.getPeerQuality,
          loadBlocked: peerIsBlocked,
          toggleBlock: _togglePeerBlock,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          onLinkDevice: (p) => _sendIntroToPeer(p.peerId, p.displayName),
          peerRows: _peerRows,
          contactRows: _contactRows,
          nameOriginResolver: _resolveNameOrigin,
        ),
      ),
    );
  }

  /// Place an outgoing call to a contact device: mint a fresh session id via
  /// the Rust `start_call` binding and open the call screen in its `calling`
  /// phase. A no-op while a call is already active (one session at a time).
  Future<void> _startCall(MobileContactDevice device) async {
    await _startCallTo(device.peerId, device.displayName);
  }

  Future<void> _startCallTo(String peerId, String displayName) async {
    if (_activeCallId != null) return;
    try {
      final callId = await nodeApi.startCall(peerId: peerId);
      if (!mounted) return;
      _activeCallId = callId;
      await Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (_) => CallScreen(
            peerId: peerId,
            displayName: displayName,
            callId: callId,
            initialPhase: CallScreenPhase.calling,
            onNavigate: _navigateToTab,
            currentTab: 1,
          ),
        ),
      );
      if (mounted) setState(() => _activeCallId = null);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text('Failed to start call: $e')));
      }
    }
  }

  Future<void> _openDmChat(
    MobileContactRow contact,
    MobileContactDevice device,
  ) async {
    await Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => DmChatScreen(
          peer: _deviceToPeer(device),
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 1,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          peerRows: _peerRows,
          contactRows: _contactRows,
        ),
      ),
    );
    // The DM chat screen takes over the event sink while open; hand it back so
    // home keeps receiving broadcast/DM events after we return.
    if (mounted) setEventSink(_handleSwarmEvent);
  }

  /// Send our device-binding intro to a device so its account holder can bind
  /// us into their account (the primary "add my second device" direction: run
  /// this on the new device, targeting the account holder already in our
  /// roster). Confirms via a snackbar; errors surface inline.
  Future<void> _sendIntro(MobileContactDevice device) =>
      _sendIntroToPeer(device.peerId, device.displayName);

  /// Shared by the Contacts per-device button and the Peer Info action (both
  /// frontends expose the same "send my identity" affordance on either surface).
  Future<void> _sendIntroToPeer(String peerId, String displayName) async {
    final messenger = ScaffoldMessenger.maybeOf(context);
    try {
      await nodeApi.sendDeviceBindingIntro(peerId: peerId);
      messenger?.showSnackBar(
        SnackBar(content: Text('Device intro sent to $displayName')),
      );
    } catch (e) {
      messenger?.showSnackBar(
        SnackBar(content: Text('Failed to send device intro: $e')),
      );
    }
  }

  void _openGroupChat(MobileGroup group) {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => GroupChatScreen(
          group: group,
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 2,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          groupRows: _groupRows,
        ),
      ),
    ).then((_) {
      // The group chat screen hands the event sink back on pop; also refresh
      // the group list so member counts reflect what was seen while open.
      if (mounted) {
        setEventSink(_handleSwarmEvent);
        _refreshGroups();
      }
    });
  }

  /// Open the share list from Settings. Discovery, detail loaders, grant
  /// editor and network actions all come from the active `NodeApi`, so this
  /// works unchanged over FRB and over the browser's JSON transport.
  void _openShares() {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ShareListScreen(
          shares: _shares,
          shareRows: _shareRows,
          notice: _shareNotice,
          onOpenShare: _openShareDetail,
          onCreateShare: _createShare,
          onDiscoverShares: _openShareDiscovery,
          onNavigate: _navigateToTab,
          currentTab: 4,
        ),
      ),
    ).then((_) {
      if (mounted) _refreshShares();
    });
  }

  /// Create an empty private share, mirroring the TUI's `c` action: no local
  /// root and no anonymous writes. Rust validates the name and resolves the
  /// owner, so both transports produce the same share; the caller's dialog
  /// surfaces any error for correction. The refreshed list shows the new row.
  Future<void> _createShare(String name) async {
    await nodeApi.createShare(
      params: CreateShareParams(
        name: name,
        kind: 'private',
        publicWrite: false,
        localRoot: null,
      ),
    );
    await _refreshShares();
  }

  /// Delete a share locally. Rust removes only the share metadata and grants;
  /// the bound folder and content-addressed blobs stay on disk. The detail
  /// route pops after this succeeds and its completion refreshes both Home and
  /// the list route's notifier.
  Future<void> _deleteShare(String shareId) => nodeApi.deleteShare(shareId);

  /// Bind or clear a share's local folder. Rust canonicalises the path; Home
  /// only refreshes the canonical list so both the list and detail routes show
  /// the row returned by the store.
  Future<MobileShare> _bindShare(String shareId, String? root) async {
    await nodeApi.bindShare(
      params: BindShareParams(shareId: shareId, localRoot: root),
    );
    return _reloadedShare(shareId);
  }

  /// Walk the already-bound folder in Rust, storing blobs and bumping the
  /// manifest revision. Snapshotting never happens in Dart.
  Future<MobileShare> _snapshotShare(String shareId, String root) async {
    await nodeApi.snapshotShare(shareId: shareId, root: root);
    return _reloadedShare(shareId);
  }

  /// Add explicit local files through Rust's canonical share path validator and
  /// manifest store. The picker is native-only; web rejects server-local paths.
  Future<ShareManifest> _addFilesToShare(
    String shareId,
    List<String> paths, {
    bool allowSymlinks = false,
  }) async {
    final manifest = await nodeApi.addFilesToShare(
      shareId: shareId,
      paths: paths,
      allowSymlinks: allowSymlinks,
    );
    await _refreshShares();
    return manifest;
  }

  Future<MobileShare> _reloadedShare(String shareId) async {
    await _refreshShares();
    final share = await nodeApi.getShare(shareId);
    if (share == null) throw StateError('share $shareId disappeared');
    return share;
  }

  /// Open peer-share discovery. Clearing here (rather than after the request)
  /// avoids wiping offers that arrive while the queue call is still in flight.
  void _openShareDiscovery() {
    _discoveredShares.value = const [];
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ValueListenableBuilder<List<String>>(
          valueListenable: _sharePeerIds,
          builder: (context, peerIds, _) => ShareDiscoveryScreen(
            peerIds: peerIds,
            offers: _discoveredShares,
            onDiscover: _discoverPeerShares,
            onAccept: _acceptDiscoveredShare,
            onNavigate: _navigateToTab,
            currentTab: 4,
          ),
        ),
      ),
    );
  }

  Future<void> _discoverPeerShares(String peerId) =>
      nodeApi.requestPeerShares(peerId);

  /// Accepting an offer only materialises a local stub; Rust still enforces
  /// ACLs when the manifest is fetched. Drop the accepted row and reload the
  /// list so the user lands back on the local share list with the new entry.
  Future<void> _acceptDiscoveredShare(DiscoveredShare discovered) async {
    await nodeApi.acceptShareOffer(offer: discovered.offer);
    _discoveredShares.value = _discoveredShares.value
        .where(
          (entry) =>
              entry.peerId != discovered.peerId ||
              entry.offer.shareId != discovered.offer.shareId,
        )
        .toList();
    await _refreshShares();
  }

  void _openShareDetail(MobileShare share) {
    final nativeFolders = !nodeApi.isRemoteTransport;
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ValueListenableBuilder<List<String>>(
          valueListenable: _sharePeerIds,
          builder: (context, peerIds, _) => ShareDetailScreen(
            share: share,
            shareRows: _shareRows,
            notice: _shareNotice,
            loadManifest: nodeApi.loadShareManifest,
            loadGrants: nodeApi.listShareGrants,
            ownUserId: _ownUserId,
            onSetVisibility: (shareId, kind, publicWrite) =>
                nodeApi.setShareVisibility(
                  shareId: shareId,
                  kind: kind,
                  publicWrite: publicWrite,
                ),
            onSetGrant: (shareId, userId, mode) => nodeApi.setShareGrant(
              shareId: shareId,
              userId: userId,
              mode: mode,
            ),
            onRemoveGrant: (shareId, userId) =>
                nodeApi.removeShareGrant(shareId: shareId, userId: userId),
            onDeleteShare: _deleteShare,
            onBindShare: nativeFolders ? _bindShare : null,
            onSnapshotShare: nativeFolders ? _snapshotShare : null,
            onAddFiles: nativeFolders ? _addFilesToShare : null,
            onUploadFile: !nativeFolders
                ? (shareId, attachment) => nodeApi.addUploadedFileToShare(
                    shareId: shareId,
                    fileId: attachment.fileId,
                    path: attachment.name,
                    mime: attachment.mime,
                  )
                : null,
            pickDirectory: nativeFolders ? pickDirectoryOverride : null,
            pickFiles: nativeFolders ? pickFilesOverride : null,
            peerIds: peerIds,
            onRequestManifest: (shareId, peerId) =>
                nodeApi.requestShareManifest(peerId: peerId, shareId: shareId),
            onReadvertise: (shareId, peerId) =>
                nodeApi.readvertiseShare(shareId: shareId, peerId: peerId),
            onReviseManifest: (shareId, removedPaths) =>
                nodeApi.reviseShareManifestForDeletion(
                  params: ReviseShareManifestForDeletionParams(
                    shareId: shareId,
                    removedPaths: removedPaths,
                  ),
                ),
            onRenameManifest: (shareId, oldPath, newPath) =>
                nodeApi.reviseShareManifestForRename(
                  params: RenameShareManifestEntryParams(
                    shareId: shareId,
                    oldPath: oldPath,
                    newPath: newPath,
                  ),
                ),
            onPublish: (peerId, baseRevision, manifest) =>
                nodeApi.publishShareSnapshot(
                  peerId: peerId,
                  baseRevision: shareRevisionToPlatformInt64(baseRevision),
                  manifest: manifest,
                ),
            onNavigate: _navigateToTab,
            currentTab: 4,
          ),
        ),
      ),
    ).then((_) {
      // A confirmed delete pops itself; refresh before the list route is
      // revealed so its notifier shows the canonical store without a stale row.
      if (mounted) _refreshShares();
    });
  }

  // A broadcast bubble's body opens the signed sender, never the relay. Own
  // rows carry no peer id and have no peer-info target.
  void _openBroadcastMessagePeerInfo(ChatMessage message) {
    final peerId = message.peerId;
    if (peerId != null) _openPeerInfoForPeerId(peerId);
  }

  // Open the info page for the sender of a broadcast message. If the peer
  // isn't in the discovered list yet, synthesize a record from what we know.
  void _openPeerInfoForPeerId(String peerId) {
    final known = _peers.where((p) => p.peerId == peerId).firstOrNull;
    final record =
        known ??
        MobilePeerRecord(
          peerId: peerId,
          firstSeen: '',
          lastSeen: '',
          nickname: null,
          localNickname: null,
          displayName: peerId,
        );
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => PeerInfoScreen(
          peer: record,
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 0,
          onCall: (p) => _startCallTo(p.peerId, p.displayName),
          onEditLocalNickname: _setPeerNickname,
          contact: _contactForPeer(peerId),
          loadQuality: nodeApi.getPeerQuality,
          loadBlocked: peerIsBlocked,
          toggleBlock: _togglePeerBlock,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          onLinkDevice: (p) => _sendIntroToPeer(p.peerId, p.displayName),
          nameOriginResolver: _resolveNameOrigin,
          peerRows: _peerRows,
          contactRows: _contactRows,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    if (_loading) {
      return const Scaffold(body: Center(child: CircularProgressIndicator()));
    }
    if (_error != null) {
      return Scaffold(
        body: Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(_error!, textAlign: TextAlign.center),
              const SizedBox(height: 16),
              FilledButton(onPressed: _init, child: const Text('Retry')),
            ],
          ),
        ),
      );
    }

    final screens = [
      BroadcastChat(
        messages: _messages,
        scrollController: _scrollController,
        serviceRunning: _serviceRunning,
        onSend: _sendBroadcast,
        sending: _broadcastSending,
        unreadCount: _unreadCount,
        onJumpToBottom: _forceScrollToBottom,
        selectionMode: _selectionMode,
        selectedIndices: _selectedIndices,
        onBubbleDoubleTap: _onBubbleDoubleTap,
        onBubbleTap: _onBubbleTap,
        onCancelSelection: _cancelSelection,
        onCopySelected: _copySelected,
        onDeleteSelected: _deleteSelected,
        onReply: _onReply,
        onEdit: _editSelected,
        replyTo: _replyTo,
        onCancelReply: _cancelReply,
        onOpenPeerInfo: _openPeerInfoForPeerId,
        onBubbleBodyTap: _openBroadcastMessagePeerInfo,
        onPickFile: _pickAndSendBroadcast,
        onOpenAttachment: _openBroadcastAttachment,
        onReact: _onReact,
        onLocationLinkError: _showError,
      ),
      ContactList(
        rows: _contacts,
        onOpenInfo: _openPeerInfo,
        onOpenDm: _openDmChat,
        onLinkDevice: _sendIntro,
        onCallDevice: _startCall,
        onEditContactNickname: _setContactNickname,
        ownUserId: _ownUserId,
        blockedPeerIds: _blockedPeerIds,
      ),
      GroupList(
        groups: _groups,
        onOpenGroup: _openGroupChat,
        onCreateGroup: _createGroup,
        onDeleteGroup: _leaveGroup,
      ),
      const LogTab(),
      Settings(
        liveStatus: _liveStatus,
        status: _statusNotifier,
        serviceRunning: _serviceRunning,
        onToggleService: _toggleService,
        onShareApk: _shareApk,
        isAndroid: isAndroid,
        peers: _peers,
        networkName: _networkName,
        onOpenPeerInfo: _openPeerInfoForPeerId,
        userId: _ownUserId,
        devices: _ownDevices,
        networkDetails: _networkNotifier,
        onOpenShares: _openShares,
        shareCount: _shares.length,
        lastPeerLookup: _lastPeerLookup,
      ),
    ];

    return Scaffold(
      body: IndexedStack(index: _tabIndex, children: screens),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _tabIndex,
        onDestinationSelected: (i) {
          setState(() => _tabIndex = i);
          // Keep notification suppression in sync with the visible chat, just
          // as `_navigateToTab` does for full-screen routes. Without this,
          // leaving/returning to Chat via the bottom nav leaves a stale focus
          // and broadcasts notify in the wrong place.
          setFocusedConversation(i == 0 ? 'broadcast' : null);
          _stopNetworkRefresh();
          if (i == 4) {
            _refreshSettingsOnOpen();
            _networkRefreshTimer = Timer.periodic(
              const Duration(seconds: 5),
              (_) => _refreshNetworkDetails(),
            );
          }
        },
        destinations: kMainTabDestinations,
      ),
    );
  }
}
