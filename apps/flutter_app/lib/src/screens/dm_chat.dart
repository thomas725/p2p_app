import 'dart:async';

import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/data/chat_message_ext.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' hide shortIdTail;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';
import 'package:p2p_app_flutter/src/screens/nav_bar.dart';
import 'package:p2p_app_flutter/src/screens/location_share.dart';
import 'package:p2p_app_flutter/src/screens/location_track.dart';
import 'package:p2p_app_flutter/src/screens/peer_info.dart';
import 'package:p2p_app_flutter/src/util/blocklist.dart';
import 'package:p2p_app_flutter/src/util/event_bus.dart';
import 'package:p2p_app_flutter/src/util/location.dart' show LocationAdapter;
import 'package:p2p_app_flutter/src/util/location_device.dart'
    show createLocationAdapter;
import 'package:p2p_app_flutter/src/util/location_session.dart'
    show LocationSessionController, LocationShareConfig;
import 'package:p2p_app_flutter/src/util/notifications.dart'
    show ConversationFocusGuard, pushFocusedConversation;
import 'package:p2p_app_flutter/src/util/attachments.dart';
import 'package:p2p_app_flutter/src/util/chat_placeholders.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';
import 'package:p2p_app_flutter/src/util/chat_export.dart';

part 'dm_chat_location.dart';

/// How long an incoming "is typing" indicator stays visible without a refresh.
const _typingTtl = Duration(seconds: 3);

/// Minimum gap between outgoing "started typing" signals in one conversation.
const _typingThrottle = Duration(milliseconds: 700);

/// Full-screen DM chat for a single peer (history + live incoming DMs while
/// open), with selection/copy and an unread "jump to latest" banner.
class DmChatScreen extends StatefulWidget {
  const DmChatScreen({
    super.key,
    required this.peer,
    required this.serviceRunning,
    this.onNavigate,
    this.currentTab = 1,
    this.onOpenPeerInfo,
    this.locationAdapterFactory,
    this.peerRows,
    this.contactRows,
  });
  final MobilePeerRecord peer;
  final bool serviceRunning;
  final void Function(int)? onNavigate;
  final int currentTab;

  /// Opens a sender's Peer Info when a message's sender name is tapped — the
  /// Flutter mirror of the TUI's "message click opens the sender's Peer Info"
  /// rule. Optional so widget tests can pump without FFI; when absent the DM
  /// screen pushes its own Peer Info page for the conversation partner.
  final void Function(String)? onOpenPeerInfo;

  /// Injectable device adapter seam. Production uses the platform adapter;
  /// widget tests supply a fake so no plugin channel is touched.
  final LocationAdapter Function()? locationAdapterFactory;

  /// Optional live Home roster. The DM partner is keyed by its stable device id,
  /// so an open chat shows the current display name after a roster refresh.
  /// The constructor snapshot remains the fallback for standalone embeds.
  final ValueListenable<List<MobilePeerRecord>>? peerRows;

  /// Home's live contact rows, forwarded when this screen pushes its own Peer
  /// Info (standalone embeds with no host callback keep the snapshot fallback).
  final ValueListenable<List<MobileContactRow>>? contactRows;

  @override
  State<DmChatScreen> createState() => _DmChatScreenState();
}

class _DmChatScreenState extends State<DmChatScreen>
    with MessageChatMixin<DmChatScreen> {
  final List<ChatMessage> _messages = [];

  /// The conversation partner's public broadcasts, shown above the DM thread
  /// as context. Mirrors the TUI's `Broadcast from …` pane. Loaded from
  /// the same DB-backed broadcast feed the home tab shows, filtered by sender;
  /// live events from this peer are added in memory only (home still owns
  /// persistence via the forwarded event sink).
  final List<ChatMessage> _broadcasts = [];
  final _broadcastScrollController = ScrollController();
  int _liveBroadcastId = -1;

  final _controller = TextEditingController();
  final _scrollController = ScrollController();

  /// Reveals the searched message row (`MessageChatBody.jumpToMessage`).
  final _chatBodyKey = GlobalKey<MessageChatBodyState>();
  bool _loading = true;

  /// Wire ids of our own sent rows a recipient marked read (kind-2).
  final Set<String> _seenMsgIds = {};

  /// Incremented for every history load. A reply that arrives after an earlier
  /// load was kicked off is stale: applying it would clobber messages received
  /// live while the fetch was in flight.
  int _historyGeneration = 0;

  /// Live typing state for this conversation (US-009). Incoming signals are
  /// frontend-only and expire locally; nothing is persisted.
  bool _peerTyping = false;
  Timer? _typingTimer;
  DateTime? _lastTypingStart;

  /// Frozen quote for the next DM we send; independent of selection mode.
  ReplyRef? _replyTo;

  /// Replies are built asynchronously in Rust. A later reply (or a cancel)
  /// invalidates any earlier draft still being built, so a slow draft cannot
  /// overwrite the newer one.
  int _replyGeneration = 0;

  /// One save at a time: the button stays disabled until the round trip ends,
  /// so a double tap cannot persist the same body twice.
  bool _sending = false;

  /// One live location session at a time. The dialog only returns a config;
  /// this screen owns the controller so leaving the DM ends the session.
  LocationSessionController? _locationSession;
  LocationAdapter? _sessionAdapter;
  int _locationSequence = 0;
  String? _locationError;

  void _mutate(VoidCallback fn) => setState(fn);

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

  String get _peerId => widget.peer.peerId;
  String get _label => _peer.displayName;

  /// Resolve the conversation partner from Home's live roster by stable peer
  /// id. A refresh while the chat is open updates its header and context pane;
  /// the constructor snapshot stays the fallback for standalone embeds.
  MobilePeerRecord get _peer => _resolvePeer(_peerId);

  /// Peer Info and broadcast bubbles can name another sender even though this
  /// DM is with [_peerId]. Resolve that id from the same live roster; synthesize
  /// a minimal record only when the sender is not in the roster yet.
  MobilePeerRecord _resolvePeer(String peerId) {
    final rows = widget.peerRows?.value;
    if (rows != null) {
      for (final row in rows) {
        if (row.peerId == peerId) return row;
      }
    }
    if (peerId == _peerId) return widget.peer;
    return MobilePeerRecord(
      peerId: peerId,
      firstSeen: '',
      lastSeen: '',
      displayName: peerId,
    );
  }

  // Sink installed while this screen is open; restored on dispose so the view
  // underneath keeps receiving events (e.g. when opened from Peer info).
  void Function(SwarmEventJson)? _previousSink;
  late final ConversationFocusGuard _focusGuard;

  @override
  void initState() {
    super.initState();
    _previousSink = pushEventSink(_handleDmEvent);
    _focusGuard = pushFocusedConversation('dm:${widget.peer.peerId}');
    _scrollController.addListener(_onScroll);
    _loadHistory();
  }

  @override
  void dispose() {
    _focusGuard.release();
    _locationSession?.dispose();
    _typingTimer?.cancel();
    if (_lastTypingStart != null) {
      unawaited(_emitTyping(false));
    }
    _scrollController.removeListener(_onScroll);
    _controller.dispose();
    _scrollController.dispose();
    _broadcastScrollController.dispose();
    setEventSink(_previousSink);
    super.dispose();
  }

  void _onScroll() {
    if (!_scrollController.hasClients) return;
    onListScroll(_scrollController.position);
  }

  Future<void> _loadHistory() async {
    final generation = ++_historyGeneration;
    try {
      final msgs = await nodeApi.loadDmMessages(peerId: _peerId, limit: 200);
      if (!mounted || generation != _historyGeneration) return;
      setState(() {
        // A live DM can be appended while the fetch is in flight. Merge by id
        // so those rows are not wiped by the older history snapshot.
        final historyIds = msgs.map((m) => m.id).toSet();
        final live = _messages
            .where((m) => !historyIds.contains(m.id))
            .toList();
        _messages
          ..clear()
          ..addAll(msgs)
          ..addAll(live);
        _loading = false;
      });
      unawaited(_loadSeenIds());
      // Opening the conversation reads its newest inbound row.
      unawaited(_markConversationRead());
      scrollToBottom(_scrollController);
    } catch (_) {
      if (!mounted || generation != _historyGeneration) return;
      setState(() => _loading = false);
    }
    // The TUI's Direct tab shows the peer's public broadcasts above the DM
    // thread as context. Load that slice from the same DB-backed feed the home
    // tab shows; a failure here must never blank the DM thread.
    unawaited(_loadPeerBroadcasts(generation));
  }

  /// Load this peer's broadcasts for the context pane. Filter by sender here
  /// (Dart) rather than adding a dedicated FRB binding: `loadBroadcastMessages`
  /// is already the canonical loader and the filter mirrors the TUI's in-memory
  /// `state.messages` filter in `render_dm_content`.
  Future<void> _loadPeerBroadcasts(int generation) async {
    try {
      final all = await nodeApi.loadBroadcastMessages(limit: 200);
      if (!mounted || generation != _historyGeneration) return;
      final mine = all
          .where((m) => m.isBroadcast && m.peerId == _peerId)
          .toList();
      setState(() {
        // Preserve broadcasts that arrived live while the fetch was in flight
        // (dedup by wire id, the same key the DB rows carry).
        final loadedIds = mine.map((m) => m.msgId).whereType<String>().toSet();
        final live = _broadcasts
            .where((m) => m.msgId == null || !loadedIds.contains(m.msgId))
            .toList();
        _broadcasts
          ..clear()
          ..addAll(mine)
          ..addAll(live);
      });
      _scrollBroadcastsToBottom();
    } catch (e) {
      debugPrint('Failed to load peer broadcasts: $e');
    }
  }

  /// Jump the read-only broadcast pane to its newest row after the framework
  /// has laid out the freshly loaded list.
  void _scrollBroadcastsToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_broadcastScrollController.hasClients) {
        _broadcastScrollController.jumpTo(
          _broadcastScrollController.position.maxScrollExtent,
        );
      }
    });
  }

  /// Mirror a live broadcast from this peer into the context pane. The event is
  /// still forwarded to the home sink (which persists it); this in-memory copy
  /// is a display decoration only — like the TUI's live message list — so it is
  /// never written to the DB here and cannot double-persist.
  void _appendLiveBroadcast(SwarmEventJson event) {
    final msg = ChatMessage(
      id: _liveBroadcastId--,
      content: event.content ?? '',
      peerId: event.peerId,
      origin: const ChatMessageOrigin(isBroadcast: true, sent: false),
      msgId: event.msgId,
      replyTo: event.replyTo,
      attachment: event.attachment,
      createdAt: '',
      senderNickname: event.nickname,
      encrypted: event.encrypted,
      confirmed: false,
      edited: false,
      latency: event.latency,
      reactions: const [],
    );
    setState(() {
      if (msg.msgId == null || !_broadcasts.any((m) => m.msgId == msg.msgId)) {
        _broadcasts.add(msg);
      }
    });
    _scrollBroadcastsToBottom();
  }

  /// Send a transient typing state, throttling repeated "start" signals while
  /// always forwarding an explicit "stop".
  Future<void> _emitTyping(bool isTyping) async {
    if (!widget.serviceRunning) return;
    final now = DateTime.now();
    if (isTyping &&
        _lastTypingStart != null &&
        now.difference(_lastTypingStart!) < _typingThrottle) {
      return;
    }
    _lastTypingStart = isTyping ? now : null;
    try {
      await nodeApi.sendTyping(peerId: _peerId, isTyping: isTyping);
    } catch (e) {
      debugPrint('Typing signal failed: $e');
    }
  }

  void _onComposerChanged(String text) {
    unawaited(_emitTyping(text.trim().isNotEmpty));
  }

  void _applyTypingEvent(SwarmEventJson event) {
    final typing = event.content == 'start';
    _typingTimer?.cancel();
    setState(() => _peerTyping = typing);
    if (typing) {
      _typingTimer = Timer(_typingTtl, () {
        if (mounted) setState(() => _peerTyping = false);
      });
    }
  }

  void _handleDmEvent(SwarmEventJson event) {
    if (!mounted) return;
    if (event.eventType == 'reaction') {
      // The event carries only the wire id; Rust owns the aggregated chips.
      // Apply to this conversation, then forward so the broadcast view (and a
      // group screen underneath) can update any rows with the same id too.
      if (event.msgId != null) {
        unawaited(_applyReaction(event.msgId!));
      }
      _previousSink?.call(event);
      return;
    }
    if (event.eventType == 'typing') {
      if (event.peerId == _peerId) {
        _applyTypingEvent(event);
      } else {
        _previousSink?.call(event);
      }
      return;
    }
    if (event.eventType == 'receipt') {
      // The peer acknowledged one of our DMs (or someone acknowledged a
      // broadcast). A kind-2 receipt ("seen", the opt-in read receipt) marks
      // the row read instead of re-ticking delivery; anything else confirms.
      final kind = int.tryParse(event.content ?? '');
      if (event.msgId != null && kind == 2) {
        _markSeen(event.msgId!);
      } else if (event.msgId != null) {
        _markConfirmed(event.msgId!);
      }
      _previousSink?.call(event);
      return;
    }
    if (event.eventType == 'broadcast' &&
        event.content != null &&
        event.peerId == _peerId) {
      // Mirror this peer's public broadcast into the context pane, then hand
      // the event to home so it stays the single owner of persistence (and the
      // broadcast tab stays current). Never persist here: `save_message_with_meta`
      // is a plain INSERT, so persisting twice would duplicate the row.
      _appendLiveBroadcast(event);
      _previousSink?.call(event);
      return;
    }
    if (event.eventType == 'peer_disconnected' && event.peerId == _peerId) {
      // TUI clears typing immediately when the peer drops; without this the
      // stale 3-second TTL keeps "typing…" visible after the disconnect.
      _typingTimer?.cancel();
      setState(() => _peerTyping = false);
      _previousSink?.call(event);
      return;
    }
    final isOwnDm = event.eventType == 'dm' && event.peerId == _peerId;
    if (!isOwnDm) {
      // Not this peer's DM (or another event type): pass it to the sink we
      // replaced so the view underneath keeps persisting/processing it. DMs
      // from any other peer would otherwise be dropped forever.
      _previousSink?.call(event);
      return;
    }
    // A real DM means the peer stopped typing; mirror the TUI which clears the
    // typing indicator when an incoming DM is applied.
    if (_peerTyping) {
      _typingTimer?.cancel();
      setState(() => _peerTyping = false);
    }
    if (event.content != null) {
      unawaited(_persistIncomingDm(event));
    }
  }

  /// Flip the delivery tick on the message a `receipt` acknowledged. A no-op
  /// when the id belongs to a message this screen doesn't show.
  void _markConfirmed(String msgId) {
    final idx = confirmedMessageIndex(_messages, msgId);
    if (idx < 0 || _messages[idx].confirmed) return;
    setState(() => _messages[idx] = _messages[idx].withConfirmed(true));
  }

  /// Load the kind-2 (read) receipt ids for this conversation's sent rows in
  /// one batched round trip, so a reload restores the seen decorations.
  Future<void> _loadSeenIds() async {
    try {
      final sentIds = _messages
          .where((m) => m.origin.sent && m.msgId != null)
          .map((m) => m.msgId!)
          .toList(growable: false);
      if (sentIds.isEmpty) return;
      final seen = await nodeApi
          .dmSeenMessageIds(msgIds: sentIds)
          .catchError((Object _) => const <String>[]);
      if (!mounted || seen.isEmpty) return;
      setState(() {
        _seenMsgIds.addAll(seen);
        // A read implies delivery; mirror the live path in case a transport
        // returned un-decorated rows for seen ids.
        for (var i = 0; i < _messages.length; i++) {
          final id = _messages[i].msgId;
          if (id != null && seen.contains(id) && !_messages[i].confirmed) {
            _messages[i] = _messages[i].withConfirmed(true);
          }
        }
      });
    } catch (e) {
      debugPrint('Failed to load seen receipts: $e');
    }
  }

  /// Send the read receipt for the newest inbound (peer-sent) row, if any.
  /// Fire-and-forget: the privacy toggle in Settings decides whether Rust
  /// actually queues a receipt.
  Future<void> _markConversationRead() async {
    ChatMessage? newestInbound;
    for (final m in _messages.reversed) {
      if (!m.origin.sent && m.msgId != null) {
        newestInbound = m;
        break;
      }
    }
    if (newestInbound == null) return;
    try {
      await nodeApi.markDmSeen(peerId: _peerId, msgId: newestInbound.msgId!);
    } catch (_) {
      // A missing node or a busy queue never breaks viewing the chat.
    }
  }

  /// Mark the message a kind-2 receipt reported as read. A no-op when the id
  /// belongs to a message this screen doesn't show or is already seen; a read
  /// implies delivery, so the confirmed tick flips in the same copy.
  void _markSeen(String msgId) {
    final idx = confirmedMessageIndex(_messages, msgId);
    if (idx < 0 || _seenMsgIds.contains(msgId)) return;
    setState(() {
      _seenMsgIds.add(msgId);
      _messages[idx] = _messages[idx].withConfirmed(true);
    });
  }

  /// Refresh the chips for a live reaction event (US-008) on any row with the
  /// matching wire id. No-op for ids this screen does not display.
  Future<void> _applyReaction(String msgId) async {
    // The read-only broadcast pane can show the same wire id as the DM thread
    // (a message replied to in both), so refresh both lists like the TUI does.
    await applyReactionEvent(_messages, msgId);
    await applyReactionEvent(_broadcasts, msgId);
    if (mounted) setState(() {});
  }

  /// Toggle a reaction from a chip tap, applying the canonical returned chips
  /// to just that row (US-008). The wire id survives a reload/reorder during the
  /// async Rust call; the row is resolved again before the result is applied.
  Future<void> _onReact(String msgId, String emoji) async {
    await toggleReaction(_messages, msgId, emoji);
    if (mounted) setState(() {});
  }

  Future<void> _persistIncomingDm(SwarmEventJson event) async {
    try {
      final msg = await nodeApi.saveIncomingMessage(
        content: event.content!,
        peerId: event.peerId!,
        isDirect: true,
        nickname: event.nickname,
        latency: event.latency,
        msgId: event.msgId,
        replyTo: event.replyTo,
        attachment: event.attachment,
        encrypted: event.encrypted,
      );
      if (!mounted) return;
      setState(() {
        _messages.add(msg);
        if (!atBottom) unreadCount++;
      });
      scrollToBottom(_scrollController);
      // The conversation is on screen, so the newest inbound row is read.
      // Rust refuses (returns false) while the privacy toggle is off.
      if (msg.msgId != null) {
        unawaited(nodeApi.markDmSeen(peerId: _peerId, msgId: msg.msgId!));
      }
    } catch (e) {
      debugPrint('Failed to persist incoming DM: $e');
    }
  }

  Future<void> _send() async {
    if (_sending) return;
    final rawText = _controller.text;
    final text = rawText.trim();
    if (text.isEmpty) return;
    final reply = _replyTo;
    // Disable the send actions before the first await so a double tap cannot
    // start a second save. The field stays editable; a follow-up typed while
    // this save is pending must survive the round trip.
    setState(() => _sending = true);
    unawaited(_emitTyping(false));
    try {
      final msg = await nodeApi.saveOutgoingDm(
        peerId: _peerId,
        content: text,
        replyTo: reply,
      );
      if (!mounted) return;
      setState(() {
        if (_controller.text == rawText) _controller.clear();
        _messages.add(msg);
        // Only drop the quote that was actually sent. The user may have
        // replaced or cancelled it while this save was in flight.
        if (identical(_replyTo, reply)) _replyTo = null;
      });
      forceJumpToBottom(_scrollController);
    } catch (e) {
      final notice = await resolveNotice(
        () => nodeApi.dmSendFailedNotice(error: e.toString()),
        fallback: 'Failed to send DM: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  /// Pick a file and send it as an attachment-only DM (files lane §12).
  /// Native picks send by path; web picks upload the picked bytes.
  Future<void> _pickAndSend() async {
    if (_sending) return;
    setState(() => _sending = true);
    try {
      final picked = await pickFileOverride();
      if (!mounted || picked == null) return;
      unawaited(_emitTyping(false));
      final reply = _replyTo;
      final msg = await nodeApi.saveOutgoingDm(
        peerId: _peerId,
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
      forceJumpToBottom(_scrollController);
    } catch (e) {
      final notice = await resolveNotice(
        () => nodeApi.dmAttachmentSendFailedNotice(error: e.toString()),
        fallback: 'Failed to send DM attachment: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  /// Resolve and open a received attachment's stored blob.
  Future<void> _openAttachment(ChatMessage msg) async {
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

  void _showSnack(String message) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..clearSnackBars()
      ..showSnackBar(
        SnackBar(content: Text(message), duration: const Duration(seconds: 2)),
      );
  }

  /// Open the tapped message sender's Peer Info. The host (HomeScreen) usually
  /// supplies [DmChatScreen.onOpenPeerInfo] so the info page gets the full
  /// roster/contact context; standalone use (widget tests) falls back to a
  /// local push for this DM's partner.
  void _openPeerInfo(String peerId) {
    final callback = widget.onOpenPeerInfo;
    if (callback != null) {
      callback(peerId);
      return;
    }
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => PeerInfoScreen(
          peer: _resolvePeer(peerId),
          serviceRunning: widget.serviceRunning,
          onNavigate: widget.onNavigate,
          currentTab: widget.currentTab,
          loadQuality: nodeApi.getPeerQuality,
          loadBlocked: peerIsBlocked,
          toggleBlock: togglePeerBlock,
          peerRows: widget.peerRows,
          contactRows: widget.contactRows,
        ),
      ),
    );
  }

  /// Read-only context pane showing the conversation partner's public
  /// broadcasts, mirroring the TUI Direct tab's "Broadcast from …" pane. No
  /// selection, reply/edit/react, or composer — those belong to the DM thread.
  Widget _buildBroadcastPane() {
    final cs = Theme.of(context).colorScheme;
    return Column(
      key: const Key('dm-broadcast-pane'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Container(
          color: cs.secondaryContainer,
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
          child: Text(
            'Broadcast from ${_peer.displayName}',
            key: const Key('dm-broadcast-header'),
            style: TextStyle(
              fontSize: 12,
              fontWeight: FontWeight.bold,
              color: cs.onSecondaryContainer,
            ),
          ),
        ),
        Expanded(
          child: ListView.builder(
            controller: _broadcastScrollController,
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
            itemCount: _broadcasts.length,
            itemBuilder: (context, i) => MessageBubble(
              message: _broadcasts[i],
              isOwn: false,
              onOpenPeerInfo: _openPeerInfo,
            ),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final rows = widget.peerRows;
    if (rows == null) return _buildScreen(context);
    return ListenableBuilder(
      listenable: rows,
      builder: (context, _) => _buildScreen(context),
    );
  }

  Widget _buildScreen(BuildContext context) {
    final peer = _peer;
    return Scaffold(
      appBar: AppBar(title: _title(peer), actions: _actions()),
      bottomNavigationBar: MainTabNavBar(
        currentIndex: widget.currentTab,
        onSelect: (i) {
          Navigator.pop(context);
          widget.onNavigate?.call(i);
        },
      ),
      body: Column(
        children: [
          if (_locationError != null) _locationErrorBanner(),
          if (_broadcasts.isNotEmpty)
            Expanded(flex: 1, child: _buildBroadcastPane()),
          MessageChatBody(
            key: _chatBodyKey,
            messages: _messages,
            seenMsgIds: _seenMsgIds,
            scrollController: _scrollController,
            loading: _loading,
            emptyText: ChatPlaceholders.noDmMessages,
            selectionMode: selectionMode,
            selectedIndices: selectedIndices,
            onBubbleDoubleTap: onBubbleDoubleTap,
            onBubbleTap: onBubbleTap,
            onCancelSelection: cancelSelection,
            onCopySelected: () async {
              try {
                await copySelection(_messages);
              } finally {
                cancelSelection();
              }
            },
            onDeleteSelected: () => deleteSelection(_messages, isGroup: false),
            onReply: _onReply,
            onEdit: () => editSelection(_messages, isGroup: false),
            unreadCount: unreadCount,
            onJumpToBottom: () => forceJumpToBottom(_scrollController),
            onOpenPeerInfo: _openPeerInfo,
            onBubbleBodyTap: (_) => _openPeerInfo(_peerId),
            onOpenAttachment: _openAttachment,
            onReact: _onReact,
            onLocationLinkError: _onLocationLinkError,
          ),
          MessageInputBar(
            controller: _controller,
            enabled: widget.serviceRunning,
            hintText: widget.serviceRunning
                ? 'Message $_label...'
                : ChatPlaceholders.offline,
            onSend: _send,
            onPickFile: _pickAndSend,
            onChanged: _onComposerChanged,
            replyTo: _replyTo,
            onCancelReply: _cancelReply,
            sending: _sending,
          ),
        ],
      ),
    );
  }

  List<Widget> _actions() {
    return [
      IconButton(
        key: const Key('dm-search'),
        icon: const Icon(Icons.search),
        tooltip: 'Search conversation',
        onPressed: () => unawaited(
          showChatSearchDialog(
            context,
            peerId: _peerId,
            onJump: (hit) =>
                _chatBodyKey.currentState?.jumpToMessage(hit.messageId),
          ),
        ),
      ),
      IconButton(
        key: const Key('dm-export'),
        icon: const Icon(Icons.file_download_outlined),
        tooltip: 'Export transcript',
        onPressed: () =>
            unawaited(exportConversationTranscript(nodeApi, peerId: _peerId)),
      ),
      IconButton(
        key: const Key('dm-location'),
        icon: const Icon(Icons.location_on_outlined),
        tooltip: 'Share location',
        onPressed: () => unawaited(_openLocationShare()),
      ),
      IconButton(
        key: const Key('dm-location-track'),
        icon: const Icon(Icons.route_outlined),
        tooltip: 'Location track',
        onPressed: _openLocationTrack,
      ),
      if (_locationSession?.active ?? false)
        IconButton(
          key: const Key('location-session-stop'),
          icon: const Icon(Icons.stop_circle_outlined),
          tooltip: 'Stop sharing location',
          onPressed: () => unawaited(_stopLocation()),
        ),
      IconButton(
        icon: const Icon(Icons.info_outline),
        tooltip: 'Peer info',
        key: const Key('dm-peer-info'),
        onPressed: () => _openPeerInfo(_peerId),
      ),
      Padding(
        padding: const EdgeInsets.only(right: 16),
        child: Center(
          child: Text(
            shortIdTail(_peerId),
            style: const TextStyle(fontSize: 11, fontFamily: 'monospace'),
          ),
        ),
      ),
    ];
  }

  Widget _title(MobilePeerRecord peer) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Text(peer.displayName),
        if (_peerTyping)
          const Text(
            'typing…',
            key: Key('peer-typing'),
            style: TextStyle(fontSize: 11, fontStyle: FontStyle.italic),
          ),
        if (_locationSession?.active ?? false)
          Text(
            'Sharing location · sample $_locationSequence',
            key: const Key('location-sharing-status'),
            style: const TextStyle(fontSize: 11),
          ),
      ],
    );
  }

  Widget _locationErrorBanner() {
    final cs = Theme.of(context).colorScheme;
    return Container(
      width: double.infinity,
      color: cs.errorContainer,
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
      child: Row(
        children: [
          Expanded(
            child: Text(
              _locationError!,
              key: const Key('location-session-error'),
              style: TextStyle(color: cs.onErrorContainer, fontSize: 12),
            ),
          ),
          IconButton(
            onPressed: () => setState(() => _locationError = null),
            icon: const Icon(Icons.close, size: 16),
            tooltip: 'Dismiss',
            visualDensity: VisualDensity.compact,
          ),
        ],
      ),
    );
  }
}
