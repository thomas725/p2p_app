part of 'messages.dart';

class MessageChatBody extends StatefulWidget {
  const MessageChatBody({
    super.key,
    required this.messages,
    required this.scrollController,
    required this.loading,
    required this.emptyText,
    required this.selectionMode,
    required this.selectedIndices,
    required this.onBubbleDoubleTap,
    required this.onBubbleTap,
    required this.onCancelSelection,
    required this.onCopySelected,
    required this.onDeleteSelected,
    this.onReply,
    this.onEdit,
    required this.unreadCount,
    required this.onJumpToBottom,
    this.onOpenPeerInfo,
    this.onBubbleBodyTap,
    this.onOpenAttachment,
    this.onReact,
    this.onLocationLinkError,
    this.seenMsgIds,
  });

  final List<ChatMessage> messages;
  final ScrollController scrollController;
  final bool loading;
  final String emptyText;
  final bool selectionMode;
  final Set<int> selectedIndices;
  final void Function(int) onBubbleDoubleTap;
  final void Function(int) onBubbleTap;
  final VoidCallback onCancelSelection;
  final VoidCallback onCopySelected;
  final VoidCallback onDeleteSelected;

  /// Called with the selected message's index when Reply is tapped. The action
  /// is hidden unless exactly one message with a wire id is selected.
  final void Function(int)? onReply;

  /// Called when Edit is tapped. Hidden unless exactly one sent message is
  /// selected (a local-only edit); the owning screen already holds that list.
  final VoidCallback? onEdit;
  final int unreadCount;
  final VoidCallback onJumpToBottom;
  final void Function(String)? onOpenPeerInfo;

  /// Single-tap body action. The owning screen resolves the peer (message
  /// sender in broadcast/group, conversation partner in DM), so the shared
  /// bubble never guesses which id a row means. Null while selecting.
  /// Wire ids of own rows a recipient marked read (kind-2), when the owning
  /// screen tracks them (DM only today); `null` renders no seen icons.
  final Set<String>? seenMsgIds;

  final void Function(ChatMessage)? onBubbleBodyTap;
  final void Function(ChatMessage)? onOpenAttachment;

  /// Called with `(message wire id, emoji)` when a reaction chip is tapped. The
  /// owning screen applies the change through Rust and replaces just that row;
  /// rows without a wire id supply no callback (there is nothing to persist).
  final void Function(String, String)? onReact;

  /// Optional destination for a map-link launch failure (browser refused).
  final void Function(String)? onLocationLinkError;

  @override
  State<MessageChatBody> createState() => MessageChatBodyState();
}

/// Public so chat screens can hold a `GlobalKey<MessageChatBodyState>` and
/// scroll to a searched message (`jumpToMessage`).
class MessageChatBodyState extends State<MessageChatBody> {
  String? _unreadLabel;

  /// One GlobalKey per loaded message row, keyed by the DB row id so a
  /// search hit (which carries the same id) can be revealed with
  /// `Scrollable.ensureVisible`. Pruned in [build] to the live rows.
  final Map<int, GlobalKey> _bubbleKeys = {};

  /// Ids that already received their key in this build pass (see
  /// [build]: duplicate ids must not share one GlobalKey).
  final Set<int> _keyedIds = {};

  /// Scroll the conversation to the row with DB id [messageId], if loaded.
  ///
  /// Used by the search flow: a hit's `messageId` is the same row id the
  /// loaded history carries. Rows outside the loaded window are a no-op.
  void jumpToMessage(int messageId) {
    final target = _bubbleKeys[messageId]?.currentContext;
    if (target == null) return;
    Scrollable.ensureVisible(
      target,
      duration: const Duration(milliseconds: 250),
      alignment: 0.3,
    );
  }

  @override
  void initState() {
    super.initState();
    _refreshUnreadLabel();
  }

  @override
  void didUpdateWidget(covariant MessageChatBody oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.unreadCount != widget.unreadCount) {
      _refreshUnreadLabel();
    }
  }

  Future<void> _refreshUnreadLabel() async {
    final count = widget.unreadCount;
    if (count <= 0) {
      if (mounted && _unreadLabel != null) {
        setState(() => _unreadLabel = null);
      } else {
        _unreadLabel = null;
      }
      return;
    }
    try {
      final label = await nodeApi.unreadCountLabel(count: count);
      if (!mounted || widget.unreadCount != count) return;
      setState(() => _unreadLabel = label);
    } catch (_) {
      // Keep the previous label on transient errors; count > 0 still means
      // there are unread messages.
      if (!mounted || widget.unreadCount != count) return;
      if (_unreadLabel == null) {
        setState(() {});
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final messages = widget.messages;
    final selectionMode = widget.selectionMode;
    final selectedIndices = widget.selectedIndices;
    final canDelete = selectedIndices.any(
      (i) => i >= 0 && i < messages.length && messages[i].sent,
    );
    final bool singleSelected =
        selectedIndices.length == 1 &&
        selectedIndices.first >= 0 &&
        selectedIndices.first < messages.length;
    final int? replyIndex =
        singleSelected &&
            widget.onReply != null &&
            messages[selectedIndices.first].msgId?.isNotEmpty == true
        ? selectedIndices.first
        : null;
    final int? editIndex =
        singleSelected &&
            widget.onEdit != null &&
            messages[selectedIndices.first].sent
        ? selectedIndices.first
        : null;
    return Expanded(
      child: Stack(
        alignment: Alignment.bottomCenter,
        children: [
          _messagesView(),
          if (selectionMode)
            SelectionToolbar(
              count: selectedIndices.length,
              onCancel: widget.onCancelSelection,
              onCopy: widget.onCopySelected,
              canDelete: canDelete,
              onDelete: widget.onDeleteSelected,
              onReply: replyIndex == null
                  ? null
                  : () => widget.onReply!(replyIndex),
              onEdit: editIndex == null ? null : widget.onEdit,
            )
          else if (widget.unreadCount > 0 && _unreadLabel != null)
            _unreadButton(_unreadLabel!),
        ],
      ),
    );
  }

  Widget _messagesView() {
    if (widget.loading) return const Center(child: CircularProgressIndicator());
    final messages = widget.messages;
    // Drop GlobalKeys for rows that left the loaded window (history reload,
    // local delete) so the jump registry never outgrows the live list.
    final liveIds = messages.map((m) => m.id).toSet();
    _bubbleKeys.removeWhere((id, _) => !liveIds.contains(id));
    // A conversation can transiently hold two rows with the same id (a live
    // optimistic row plus its DB copy). Only the first occurrence gets a
    // GlobalKey; a repeated id must never mount one key twice.
    _keyedIds.clear();
    if (messages.isEmpty) {
      return Center(
        child: Text(
          widget.emptyText,
          style: TextStyle(color: Colors.grey[500]),
        ),
      );
    }
    return SelectionArea(
      child: SingleChildScrollView(
        controller: widget.scrollController,
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        child: Column(
          children: [
            for (int i = 0; i < messages.length; i++) _messageBubble(i),
          ],
        ),
      ),
    );
  }

  Widget _messageBubble(int i) {
    final message = widget.messages[i];
    final canReact =
        widget.onReact != null && message.msgId?.isNotEmpty == true;
    final GlobalKey? bubbleKey = _keyedIds.add(message.id)
        ? _bubbleKeys.putIfAbsent(message.id, GlobalKey.new)
        : null;
    return KeyedSubtree(
      key: bubbleKey,
      child: MessageBubble(
        message: message,
        isOwn: message.peerId == null,
        seen: message.msgId == null
            ? null
            : widget.seenMsgIds?.contains(message.msgId),
        selected: widget.selectedIndices.contains(i),
        selectionMode: widget.selectionMode,
        onDoubleTap: () => widget.onBubbleDoubleTap(i),
        onTap: () => widget.onBubbleTap(i),
        onBodyTap: !widget.selectionMode && widget.onBubbleBodyTap != null
            ? () => widget.onBubbleBodyTap!(message)
            : null,
        onOpenPeerInfo: widget.onOpenPeerInfo,
        onOpenAttachment: widget.onOpenAttachment == null
            ? null
            : () => widget.onOpenAttachment!(message),
        onReact: canReact
            ? (emoji) => widget.onReact!(message.msgId!, emoji)
            : null,
        onLocationLinkError: widget.onLocationLinkError,
      ),
    );
  }

  Widget _unreadButton(String label) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: FilledButton.icon(
        onPressed: widget.onJumpToBottom,
        icon: const Icon(Icons.arrow_downward, size: 16),
        label: Text(label, style: const TextStyle(fontSize: 12)),
        style: FilledButton.styleFrom(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
          visualDensity: VisualDensity.compact,
        ),
      ),
    );
  }
}

/// Bottom overlays shown while selection mode is active.
class SelectionToolbar extends StatelessWidget {
  const SelectionToolbar({
    super.key,
    required this.count,
    required this.onCancel,
    required this.onCopy,
    required this.canDelete,
    required this.onDelete,
    this.onReply,
    this.onEdit,
  });

  final int count;
  final VoidCallback onCancel;
  final VoidCallback onCopy;
  final bool canDelete;
  final VoidCallback onDelete;

  /// Null hides the Reply action (multi-select or a row without a wire id).
  final VoidCallback? onReply;

  /// Null hides the local Edit action (multi-select or an incoming row).
  final VoidCallback? onEdit;

  @override
  Widget build(BuildContext context) {
    return Positioned(
      bottom: 8,
      child: Card(
        elevation: 4,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            IconButton(
              key: const Key('cancel-selection'),
              onPressed: onCancel,
              icon: const Icon(Icons.close),
              tooltip: 'Cancel',
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 4),
              child: Text(
                '$count selected',
                style: const TextStyle(fontSize: 13),
              ),
            ),
            IconButton(
              onPressed: count == 0 ? null : onCopy,
              icon: const Icon(Icons.copy),
              tooltip: 'Copy',
            ),
            IconButton(
              onPressed: canDelete ? onDelete : null,
              icon: const Icon(Icons.delete_outline),
              tooltip: 'Delete sent messages on this device',
            ),
            if (onReply != null)
              IconButton(
                key: const Key('reply-action'),
                onPressed: onReply,
                icon: const Icon(Icons.reply),
                tooltip: 'Reply',
              ),
            if (onEdit != null)
              IconButton(
                key: const Key('edit-action'),
                onPressed: onEdit,
                icon: const Icon(Icons.edit_outlined),
                tooltip: 'Edit sent message on this device',
              ),
          ],
        ),
      ),
    );
  }
}

/// The bottom message-input row shared by every chat view.
