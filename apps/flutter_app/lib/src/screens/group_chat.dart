import 'dart:async';

import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/data/chat_message_ext.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';
import 'package:p2p_app_flutter/src/screens/nav_bar.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart';
import 'package:p2p_app_flutter/src/util/chat_placeholders.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';
import 'package:p2p_app_flutter/src/util/event_bus.dart';
import 'package:p2p_app_flutter/src/util/chat_export.dart';
import 'package:p2p_app_flutter/src/util/notifications.dart'
    show ConversationFocusGuard, pushFocusedConversation;

/// Full-screen group chat (history + live incoming group messages while open),
/// with selection/copy and an unread "jump to latest" banner. Incoming messages
/// are persisted by the Rust swarm handler, so the DB stays the source of
/// truth and we reload history on each `group_message` event for this group.
class GroupChatScreen extends StatefulWidget {
  const GroupChatScreen({
    super.key,
    required this.group,
    required this.serviceRunning,
    this.onNavigate,
    this.currentTab = 2,
    this.onOpenPeerInfo,
    this.groupRows,
  });
  final MobileGroup group;
  final bool serviceRunning;
  final void Function(int)? onNavigate;
  final int currentTab;

  /// Opens a message sender's Peer Info when their name or bubble body is
  /// tapped — the Flutter mirror of the TUI's "message click opens the
  /// sender's Peer Info" rule. Optional so widget tests can pump without a host
  /// callback; when absent, senders are plain (non-interactive) controls.
  final void Function(String)? onOpenPeerInfo;

  /// Optional live Home group list. Home refreshes it on incoming group
  /// messages, so an open chat shows the current name and member count without
  /// being rebuilt. The constructor snapshot remains the fallback for
  /// standalone embeds and widget tests.
  final ValueListenable<List<MobileGroup>>? groupRows;

  @override
  State<GroupChatScreen> createState() => _GroupChatScreenState();
}

class _GroupChatScreenState extends State<GroupChatScreen>
    with MessageChatMixin<GroupChatScreen> {
  final List<ChatMessage> _messages = [];
  final _controller = TextEditingController();
  final _scrollController = ScrollController();

  /// Reveals the searched message row (`MessageChatBody.jumpToMessage`).
  final _chatBodyKey = GlobalKey<MessageChatBodyState>();
  bool _loading = true;

  /// Incremented per initial history load so a reply arriving after the fetch
  /// started cannot clobber messages received live in the meantime.
  int _historyGeneration = 0;

  /// Wire message ids this peer has marked read (kind-4 seen receipts).
  final Set<String> _seenMsgIds = {};

  /// Frozen quote for the next group message we send; independent of selection.
  ReplyRef? _replyTo;

  /// A later reply (or a cancel) invalidates any draft still being built, so a
  /// slow Rust draft cannot overwrite the newer choice.
  int _replyGeneration = 0;

  /// One save at a time: the button stays disabled until the round trip ends.
  bool _sending = false;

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

  String get _groupId => widget.group.groupId;

  /// Resolve the same group id from Home's live list so a refresh while the
  /// chat is open updates its header. The constructor snapshot is the fallback.
  MobileGroup get _group {
    final rows = widget.groupRows?.value;
    if (rows != null) {
      for (final group in rows) {
        if (group.groupId == widget.group.groupId) return group;
      }
    }
    return widget.group;
  }

  int get _memberCount => _group.memberCount.toInt();

  // Sink installed while this screen is open; restored on dispose so the view
  // underneath keeps receiving events.
  void Function(SwarmEventJson)? _previousSink;
  late final ConversationFocusGuard _focusGuard;

  @override
  void initState() {
    super.initState();
    _previousSink = pushEventSink(_handleGroupEvent);
    _focusGuard = pushFocusedConversation('group:${widget.group.groupId}');
    _scrollController.addListener(_onScroll);
    _loadHistory();
  }

  @override
  void dispose() {
    _focusGuard.release();
    _scrollController.removeListener(_onScroll);
    _controller.dispose();
    _scrollController.dispose();
    setEventSink(_previousSink);
    super.dispose();
  }

  void _onScroll() {
    if (!_scrollController.hasClients) return;
    onListScroll(_scrollController.position);
  }

  /// Adapter so group messages render through the shared [MessageBubble].
  ChatMessage _toChatMessage(MobileGroupMessage m) => ChatMessage(
    id: m.id,
    content: m.content,
    peerId: m.peerId,
    origin: ChatMessageOrigin(isBroadcast: false, sent: m.sent),
    edited: m.edited,
    msgId: m.msgId,
    replyTo: m.replyTo,
    sentAt: m.sentAt,
    createdAt: m.createdAt,
    senderNickname: m.senderNickname,
    attachment: m.attachment,
    // Group messages are never end-to-end encrypted (multi-recipient).
    encrypted: false,
    // Group delivery/read receipts (kinds 3/4): any member's ack ticks it.
    confirmed: m.confirmed,
    // …and the group wire format carries no latency either.
    latency: null,
    reactions: m.reactions,
  );

  /// A bubble body opens the signed sender of that row (never the group itself).
  /// Own rows carry no sender id, so their bodies have no peer-info target.
  void _openMessageSenderPeerInfo(ChatMessage message) {
    final peerId = message.peerId;
    if (peerId != null) widget.onOpenPeerInfo?.call(peerId);
  }

  /// Send the opt-in group read receipt (kind 4) for the newest inbound row.
  /// Fire-and-forget: Rust refuses while the privacy toggle is off.
  Future<void> _markGroupRead() async {
    String? newestInboundId;
    for (final m in _messages.reversed) {
      if (!m.origin.sent && m.msgId != null) {
        newestInboundId = m.msgId;
        break;
      }
    }
    if (newestInboundId == null) return;
    try {
      await nodeApi.markGroupSeen(groupId: _groupId, msgId: newestInboundId);
    } catch (_) {
      // A missing node never breaks viewing the group.
    }
  }

  Future<void> _loadHistory() async {
    final generation = ++_historyGeneration;
    try {
      final msgs = await nodeApi.loadGroupMessages(
        groupId: _groupId,
        limit: 200,
      );
      if (!mounted || generation != _historyGeneration) return;
      setState(() {
        // Preserve rows appended live while the fetch was in flight.
        final historyIds = msgs.map((m) => m.id).toSet();
        final live = _messages
            .where((m) => !historyIds.contains(m.id))
            .toList();
        _messages
          ..clear()
          ..addAll(msgs.map(_toChatMessage))
          ..addAll(live);
        _loading = false;
      });
      unawaited(_loadSeenIds());
      unawaited(_markGroupRead());
      scrollToBottom(_scrollController);
    } catch (_) {
      if (!mounted || generation != _historyGeneration) return;
      setState(() => _loading = false);
    }
  }

  /// Serializes reloads: a concurrent [loadGroupMessages] run while one is
  /// already in flight would recompute `added` against stale messages and
  /// double-count unread (or lose messages) — an event burst can fire several
  /// of these back-to-back.
  bool _reloadInFlight = false;

  /// An event arrived while a reload was in flight. Its DB row may postdate the
  /// in-flight snapshot, so we must run one more reload rather than drop it.
  bool _reloadPending = false;

  /// Reload history and reflect only the messages we did not already have, so
  /// live incoming messages accumulate without dropping our own optimistic
  /// copies.
  Future<void> _reloadForIncoming() async {
    if (_reloadInFlight) {
      _reloadPending = true;
      return;
    }
    _reloadInFlight = true;
    try {
      final knownIds = {for (final m in _messages) m.id};
      final msgs = await nodeApi.loadGroupMessages(
        groupId: _groupId,
        limit: 200,
      );
      if (!mounted) return;
      final added = msgs.where((m) => !knownIds.contains(m.id)).toList();
      // The DB snapshot was taken before this fetch started. Keep any row we
      // appended live in the meantime (typically our own just-sent message),
      // mirroring the initial-history merge in [_loadHistory].
      final snapshotIds = {for (final m in msgs) m.id};
      final live = _messages.where((m) => !snapshotIds.contains(m.id)).toList();
      setState(() {
        _messages
          ..clear()
          ..addAll(msgs.map(_toChatMessage))
          ..addAll(live);
        // Our own row can land during the fetch; never count it as unread.
        final incoming = added.where((m) => !m.sent);
        if (incoming.isNotEmpty && !atBottom) unreadCount += incoming.length;
      });
      unawaited(_loadSeenIds());
      scrollToBottom(_scrollController);
    } catch (_) {
    } finally {
      _reloadInFlight = false;
      // An event that landed while we were fetching may postdate the snapshot
      // we just applied. Run one more reload instead of dropping it.
      if (_reloadPending) {
        _reloadPending = false;
        if (mounted) unawaited(_reloadForIncoming());
      }
    }
  }

  /// Refresh chips for a live reaction event (US-008) on any matching row.
  Future<void> _applyReaction(String msgId) async {
    await applyReactionEvent(_messages, msgId);
    if (mounted) setState(() {});
  }

  /// Toggle a reaction from a chip tap, applying the canonical returned chips.
  /// The wire id survives a reload/reorder during the async Rust call; the row
  /// is resolved again before the result is applied.
  Future<void> _onReact(String msgId, String emoji) async {
    await toggleReaction(_messages, msgId, emoji);
    if (mounted) setState(() {});
  }

  /// Flip the delivery tick on the message a receipt acknowledged.
  void _markConfirmed(String msgId) {
    final idx = confirmedMessageIndex(_messages, msgId);
    if (idx < 0 || _messages[idx].confirmed) return;
    setState(() => _messages[idx] = _messages[idx].withConfirmed(true));
  }

  /// Mark a message as read (kind-2/4 seen). A read implies delivery.
  void _markSeen(String msgId) {
    final idx = confirmedMessageIndex(_messages, msgId);
    if (idx < 0 || _seenMsgIds.contains(msgId)) return;
    setState(() {
      _seenMsgIds.add(msgId);
      _messages[idx] = _messages[idx].withConfirmed(true);
    });
  }

  /// Load read-receipt ids for this group's sent rows in one batched round trip.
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

  void _handleGroupEvent(SwarmEventJson event) {
    if (!mounted) return;
    if (event.eventType == 'reaction') {
      // Rust owns the aggregated chips; apply them to any row with the wire id
      // and forward so other open chat views see the same change.
      if (event.msgId != null) {
        unawaited(_applyReaction(event.msgId!));
      }
      _previousSink?.call(event);
      return;
    }
    if (event.eventType == 'receipt') {
      final kind = int.tryParse(event.content ?? '');
      if (event.msgId != null && (kind == 2 || kind == 4)) {
        _markSeen(event.msgId!);
      } else if (event.msgId != null) {
        _markConfirmed(event.msgId!);
      }
      _previousSink?.call(event);
      return;
    }
    if (event.eventType != 'group_message') {
      _previousSink?.call(event);
      return;
    }
    if (event.groupId == _groupId && event.content != null) {
      unawaited(_reloadForIncoming());
      // Home only refreshes the group list on this event (member counts stay
      // fresh), so forwarding it is safe and keeps the summary in sync.
      _previousSink?.call(event);
    } else {
      // A message for a different group (or a status-only event): let the
      // view underneath refresh group summaries, which keeps member counts
      // fresh while this screen is open.
      _previousSink?.call(event);
    }
  }

  Future<void> _send() async {
    if (_sending) return;
    final rawText = _controller.text;
    final text = rawText.trim();
    if (text.isEmpty) return;
    final reply = _replyTo;
    setState(() => _sending = true);
    try {
      final msg = await nodeApi.saveOutgoingGroup(
        groupId: _groupId,
        content: text,
        replyTo: reply,
      );
      if (!mounted) return;
      setState(() {
        if (_controller.text == rawText) _controller.clear();
        _messages.add(_toChatMessage(msg));
        if (identical(_replyTo, reply)) _replyTo = null;
      });
      forceJumpToBottom(_scrollController);
    } catch (e) {
      final notice = await resolveNotice(
        () => nodeApi.groupSendFailedNotice(error: e.toString()),
        fallback: 'Failed to send group message: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  /// Pick a file and send it as an attachment-only group message (files lane
  /// §12). Native picks send by path; web picks upload the picked bytes.
  Future<void> _pickAndSend() async {
    if (_sending) return;
    setState(() => _sending = true);
    try {
      final picked = await pickFileOverride();
      if (!mounted || picked == null) return;
      final reply = _replyTo;
      final msg = await nodeApi.saveOutgoingGroup(
        groupId: _groupId,
        content: '',
        attachmentPath: picked.path,
        attachmentBytes: picked.bytes,
        attachmentName: picked.name,
        replyTo: reply,
      );
      if (!mounted) return;
      setState(() {
        _messages.add(_toChatMessage(msg));
        if (identical(_replyTo, reply)) _replyTo = null;
      });
      forceJumpToBottom(_scrollController);
    } catch (e) {
      final notice = await resolveNotice(
        () => nodeApi.groupAttachmentSendFailedNotice(error: e.toString()),
        fallback: 'Failed to send group attachment: $e',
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

  @override
  Widget build(BuildContext context) {
    final rows = widget.groupRows;
    if (rows == null) return _buildScreen(context);
    return ListenableBuilder(
      listenable: rows,
      builder: (context, _) => _buildScreen(context),
    );
  }

  Widget _title(MobileGroup group) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(group.displayName),
        Text(
          _memberCount == 1 ? '1 member' : '$_memberCount members',
          style: Theme.of(context).textTheme.bodySmall,
        ),
      ],
    );
  }

  List<Widget> _actions() {
    return [
      IconButton(
        key: const Key('group-search'),
        icon: const Icon(Icons.search),
        tooltip: 'Search conversation',
        onPressed: () => unawaited(
          showChatSearchDialog(
            context,
            groupId: _groupId,
            onJump: (hit) =>
                _chatBodyKey.currentState?.jumpToMessage(hit.messageId),
          ),
        ),
      ),
      IconButton(
        key: const Key('group-export'),
        icon: const Icon(Icons.file_download_outlined),
        tooltip: 'Export transcript',
        onPressed: () =>
            unawaited(exportConversationTranscript(nodeApi, groupId: _groupId)),
      ),
      Padding(
        padding: const EdgeInsets.only(right: 16),
        child: Center(
          child: Text(
            shortIdTail(_groupId),
            style: const TextStyle(fontSize: 11, fontFamily: 'monospace'),
          ),
        ),
      ),
    ];
  }

  Widget _buildScreen(BuildContext context) {
    final group = _group;
    return Scaffold(
      appBar: AppBar(title: _title(group), actions: _actions()),
      bottomNavigationBar: MainTabNavBar(
        currentIndex: widget.currentTab,
        onSelect: (i) {
          Navigator.pop(context);
          widget.onNavigate?.call(i);
        },
      ),
      body: Column(
        children: [
          MessageChatBody(
            key: _chatBodyKey,
            messages: _messages,
            seenMsgIds: _seenMsgIds,
            scrollController: _scrollController,
            loading: _loading,
            emptyText: ChatPlaceholders.noGroupMessages,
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
            onDeleteSelected: () => deleteSelection(_messages, isGroup: true),
            onReply: _onReply,
            onEdit: () => editSelection(_messages, isGroup: true),
            unreadCount: unreadCount,
            onJumpToBottom: () => forceJumpToBottom(_scrollController),
            onOpenPeerInfo: widget.onOpenPeerInfo,
            onBubbleBodyTap: _openMessageSenderPeerInfo,
            onOpenAttachment: _openAttachment,
            onReact: _onReact,
          ),
          MessageInputBar(
            controller: _controller,
            enabled: widget.serviceRunning,
            hintText: widget.serviceRunning
                ? 'Message ${group.displayName}...'
                : ChatPlaceholders.offline,
            onSend: _send,
            onPickFile: _pickAndSend,
            replyTo: _replyTo,
            onCancelReply: _cancelReply,
            sending: _sending,
          ),
        ],
      ),
    );
  }
}
