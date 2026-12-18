import 'dart:async' show unawaited;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'package:p2p_app_flutter/src/data/chat_message_ext.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reactions.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart'
    show openRemoteUrlOverride;
import 'package:p2p_app_flutter/src/util/reply.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';
import 'package:p2p_app_flutter/src/util/text_prompt_dialog.dart';
import 'package:p2p_app_flutter/src/util/chat_placeholders.dart';

// ────────────────────────────────────────────────────────────────────────────
// Shared chat-list behavior (at-bottom tracking, unread counting, selection)
// ────────────────────────────────────────────────────────────────────────────

/// Return true when the scroll position is at (or past) the bottom, using the
/// same Rust `is_at_bottom` definition every chat view shares.
Future<bool> chatScrollAtBottom(ScrollPosition pos) => nodeApi.isAtBottom(
  scrollOffset: pos.pixels.round(),
  total: pos.maxScrollExtent.round(),
  visible: 80,
);

String _senderLabel({
  String? senderNickname,
  String? peerId,
  required bool isOwn,
}) {
  try {
    final rust = nodeApi.messageSenderLabelSync(
      senderNickname: senderNickname,
      peerId: peerId,
      isOwn: isOwn,
    );
    if (rust != null) return rust;
  } catch (_) {
    // RustLib may be unavailable (e.g. widget tests); fall back to the
    // canonical Dart mirror of the rule.
  }
  return messageSenderLabelFromParts(
    senderNickname: senderNickname,
    peerId: peerId,
    isOwn: isOwn,
  );
}

String _quotedHeader(ReplyRef reply) {
  try {
    final rust = nodeApi.quotedHeaderSync(reply: reply);
    if (rust != null) return rust;
  } catch (_) {
    // RustLib may be unavailable (e.g. widget tests); fall back to the
    // canonical Dart mirror.
  }
  return quotedHeader(reply);
}

/// Selection + at-bottom + unread state shared by the full-screen DM and group
/// chat tabs. The broadcast tab (_HomeScreenState) owns equivalent state so it
/// can survive IndexedStack tab switches and does not use this mixin.
mixin MessageChatMixin<T extends StatefulWidget> on State<T> {
  bool atBottom = true;
  int unreadCount = 0;
  bool selectionMode = false;
  final Set<int> selectedIndices = {};

  Future<void> onListScroll(ScrollPosition pos) async {
    final reachedBottom = await chatScrollAtBottom(pos);
    if (!mounted || reachedBottom == atBottom) return;
    setState(() {
      atBottom = reachedBottom;
      if (atBottom) unreadCount = 0;
    });
  }

  void onBubbleDoubleTap(int index) {
    setState(() {
      selectionMode = true;
      selectedIndices.add(index);
    });
  }

  void onBubbleTap(int index) {
    if (!selectionMode) return;
    setState(() {
      if (selectedIndices.contains(index)) {
        selectedIndices.remove(index);
        if (selectedIndices.isEmpty) selectionMode = false;
      } else {
        selectedIndices.add(index);
      }
    });
  }

  void cancelSelection() {
    setState(() {
      selectionMode = false;
      selectedIndices.clear();
    });
  }

  /// Follow the tail on the next frame when the user is at the bottom.
  void scrollToBottom(ScrollController controller) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (controller.hasClients && atBottom) {
        controller.jumpTo(controller.position.maxScrollExtent);
      }
    });
  }

  /// Jump to the bottom unconditionally, marking everything read.
  void forceJumpToBottom(ScrollController controller) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (controller.hasClients) {
        controller.jumpTo(controller.position.maxScrollExtent);
        setState(() {
          atBottom = true;
          unreadCount = 0;
        });
      }
    });
  }

  /// Build the clipboard transcript and show the copied snackbar; resolves
  /// with the number of messages copied. Side effects: clipboard + snackbar.
  Future<int> copySelection(List<ChatMessage> messages) {
    return _copyMessages(context, messages, selectedIndices);
  }

  /// Delete the selected outgoing rows locally, then drop the same ids from the
  /// screen's in-memory history. [messages] is the screen-owned mutable list.
  Future<void> deleteSelection(
    List<ChatMessage> messages, {
    required bool isGroup,
  }) async {
    final deleted = await deleteSelectedMessages(
      context,
      messages,
      selectedIndices,
      isGroup: isGroup,
    );
    if (!mounted) return;
    setState(() {
      messages.removeWhere((m) => deleted.contains(m.id));
      selectionMode = false;
      selectedIndices.clear();
    });
  }

  /// Replace the body of the single selected sent message locally, then update
  /// the screen-owned list so the new text and edit marker appear immediately.
  Future<void> editSelection(
    List<ChatMessage> messages, {
    required bool isGroup,
  }) async {
    final edited = await editSelectedMessage(
      context,
      messages,
      selectedIndices,
      isGroup: isGroup,
    );
    if (!mounted || edited == null) return;
    setState(() {
      final idx = messages.indexWhere((m) => m.id == edited.id);
      if (idx >= 0) messages[idx] = edited;
      selectionMode = false;
      selectedIndices.clear();
    });
  }
}

/// Copy a set of selected messages to the clipboard and confirm with a
/// snackbar. Shared by the broadcast tab (which owns its selection state) and
/// the DM/group screens.
Future<int> copySelectedMessages(
  BuildContext context,
  List<ChatMessage> messages,
  Set<int> selectedIndices,
) {
  return _copyMessages(context, messages, selectedIndices);
}

/// Locally delete the selected messages we sent and return their DB ids so the
/// calling screen can drop the same rows from its in-memory history.
///
/// Only rows with [ChatMessage.sent] are eligible: incoming messages stay on
/// this device. The confirmation makes the local-only scope explicit — no
/// retraction is sent, so other peers keep their copies.
Future<List<int>> deleteSelectedMessages(
  BuildContext context,
  List<ChatMessage> messages,
  Set<int> selectedIndices, {
  required bool isGroup,
}) async {
  final sorted = selectedIndices.toList()..sort();
  final own = [
    for (final i in sorted)
      if (i >= 0 && i < messages.length && messages[i].sent) messages[i],
  ];
  if (own.isEmpty) return const <int>[];

  // Capture the messenger before the async confirmation. The dialog itself is
  // opened synchronously, so no BuildContext crosses an await.
  final messenger = ScaffoldMessenger.of(context);
  final count = own.length;
  final colors = Theme.of(context).colorScheme;
  final title = await resolveNotice(
    () => nodeApi.deleteMessageConfirmTitle(count: count),
    fallback: count == 1 ? 'Delete message?' : 'Delete $count messages?',
  );
  final body = await resolveNotice(
    nodeApi.deleteMessageConfirmBody,
    fallback:
        'This hides the message only on this device. Other people keep '
        'their copies; no retraction is sent.',
  );
  final confirmLabel = await resolveNotice(
    nodeApi.deleteMessageConfirmButton,
    fallback: 'Delete',
  );
  final cancelLabel = await resolveNotice(
    nodeApi.deleteMessageCancelButton,
    fallback: 'Cancel',
  );
  if (!context.mounted) return const <int>[];
  final confirmed = await showDialog<bool>(
    context: context,
    builder: (dialogContext) {
      return AlertDialog(
        title: Text(title),
        content: Text(body),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialogContext, false),
            child: Text(cancelLabel),
          ),
          FilledButton(
            style: FilledButton.styleFrom(backgroundColor: colors.error),
            onPressed: () => Navigator.pop(dialogContext, true),
            child: Text(confirmLabel),
          ),
        ],
      );
    },
  );
  if (confirmed != true) return const <int>[];

  final deleted = <int>[];
  var failed = 0;
  for (final msg in own) {
    try {
      await nodeApi.deleteMessage(messageId: msg.id, isGroup: isGroup);
      deleted.add(msg.id);
    } catch (_) {
      failed++;
    }
  }

  final noun = deleted.length == 1 ? 'message' : 'messages';
  var fallback = 'Deleted ${deleted.length} sent $noun on this device';
  if (failed != 0) {
    fallback = '$fallback; $failed failed';
  }
  final summary = await resolveNotice(
    () => nodeApi.messageDeleteSummaryNotice(
      deleted: deleted.length,
      failed: failed,
    ),
    fallback: fallback,
  );
  if (messenger.mounted) {
    messenger.showSnackBar(
      SnackBar(content: Text(summary), duration: const Duration(seconds: 3)),
    );
  }
  return deleted;
}

/// Locally replace the body of the one selected message we sent, returning the
/// rebuilt row so the calling screen can update its in-memory history. Only a
/// single sent row is eligible. The dialog makes the device-only scope plain:
/// no edit is sent, so other peers keep the original body.
Future<ChatMessage?> editSelectedMessage(
  BuildContext context,
  List<ChatMessage> messages,
  Set<int> selectedIndices, {
  required bool isGroup,
}) async {
  if (selectedIndices.length != 1) return null;
  final index = selectedIndices.first;
  if (index < 0 || index >= messages.length) return null;
  final original = messages[index];
  if (!original.sent) return null;

  final messenger = ScaffoldMessenger.of(context);
  final content = await showDialog<String>(
    context: context,
    builder: (_) => OwnedTextPromptDialog(
      title: 'Edit sent message?',
      description:
          'This changes the message only on this device. Other people '
          'keep the original; no edit is sent.',
      labelText: 'Message',
      hintText: '',
      initialText: original.content,
      fieldKey: const Key('edit-message-field'),
      maxLines: 4,
      minLines: 1,
      actionLabel: 'Save',
      allowEmptySubmit: true,
    ),
  );
  if (content == null) return null;
  if (content.isEmpty) {
    final notice = await resolveNotice(
      nodeApi.messageBodyEmptyNotice,
      fallback: 'Message body cannot be empty',
    );
    if (messenger.mounted) {
      messenger.showSnackBar(SnackBar(content: Text(notice)));
    }
    return null;
  }
  try {
    await nodeApi.editMessage(
      messageId: original.id,
      isGroup: isGroup,
      content: content,
    );
    return original.withEditedBody(content);
  } catch (e) {
    final notice = await resolveNotice(
      () => nodeApi.messageEditFailedNotice(error: e.toString()),
      fallback: 'Could not edit message: $e',
    );
    if (messenger.mounted) {
      messenger.showSnackBar(SnackBar(content: Text(notice)));
    }
    return null;
  }
}

Future<int> _copyMessages(
  BuildContext context,
  List<ChatMessage> messages,
  Set<int> selectedIndices,
) async {
  // Capture before the awaits below (context must not cross async gaps).
  final messenger = ScaffoldMessenger.of(context);
  try {
    final sorted = selectedIndices.toList()..sort();
    final buf = StringBuffer();
    for (var i = 0; i < sorted.length; i++) {
      final msg = messages[sorted[i]];
      final isOwn = msg.peerId == null;
      final time =
          msg.sentAt ??
          nodeApi.formatTimeHhmmSync(dt: msg.createdAt) ??
          await nodeApi.formatTimeHhmm(dt: msg.createdAt);
      final block = await nodeApi.formatClipboardMessage(
        senderNickname: msg.senderNickname,
        peerId: msg.peerId,
        isOwn: isOwn,
        content: msg.content,
        edited: msg.edited,
        timestamp: time,
        reply: msg.replyTo,
        attachmentName: msg.attachment?.name,
        attachmentSize: msg.attachment?.size.toInt(),
      );
      buf.writeln(block);
      if (i < sorted.length - 1) buf.writeln();
    }
    Clipboard.setData(ClipboardData(text: buf.toString()));
    final copiedNotice = await nodeApi.messagesCopiedNotice(
      count: sorted.length,
    );
    if (messenger.mounted) {
      messenger.showSnackBar(
        SnackBar(
          content: Text(copiedNotice),
          duration: const Duration(seconds: 2),
        ),
      );
    }
    return sorted.length;
  } catch (_) {
    final notice = await resolveNotice(
      nodeApi.messagesCopyFailedNotice,
      fallback: 'Failed to copy messages',
    );
    if (messenger.mounted) {
      messenger.showSnackBar(SnackBar(content: Text(notice)));
    }
    return 0;
  }
}

// ────────────────────────────────────────────────────────────────────────────
// Shared chat UI: scrollable body (with overlays) + input bar
// ────────────────────────────────────────────────────────────────────────────

/// Index of the outgoing message a `receipt` acknowledges, or -1 when the id
/// is unknown here. Incoming rows persist wire ids too, so an echoed id must
/// never flip the delivery tick of an inbound message (mirrors Rust's
/// `mark_confirmed`).
int confirmedMessageIndex(List<ChatMessage> messages, String msgId) =>
    messages.indexWhere((m) => m.sent && m.msgId == msgId);

/// Toggle [emoji] on the row with [msgId] through Rust and replace it with the
/// returned canonical chips. The owning [messages] list is mutated in place so
/// the caller can `setState`. The wire id is the stable target: an in-flight
/// arrival, reorder or deletion can move/remove the original row, so the index
/// is resolved again after Rust answers (and a removed message is a no-op).
Future<void> toggleReaction(
  List<ChatMessage> messages,
  String? msgId,
  String emoji,
) async {
  if (msgId == null || msgId.isEmpty) return;
  final summaries = await nodeApi.toggleReaction(msgId: msgId, emoji: emoji);
  final index = messages.indexWhere((message) => message.msgId == msgId);
  if (index >= 0) {
    messages[index] = messages[index].withReactions(summaries);
  }
}

/// Apply fresh chips from a live `reaction` event (US-008) to every row with the
/// matching wire id. Mirrors the TUI's `msg_id`-keyed in-memory chip map: the
/// event carries only the id, and Rust is the single source of the summary.
Future<void> applyReactionEvent(
  List<ChatMessage> messages,
  String msgId,
) async {
  final summaries = await nodeApi.getReactions(msgId: msgId);
  for (var i = 0; i < messages.length; i++) {
    if (messages[i].msgId == msgId) {
      messages[i] = messages[i].withReactions(summaries);
    }
  }
}

/// The scrollable message list with its overlays — tap-selection toolbar or the
/// unread "jump to latest" banner — shared by the broadcast tab, DM chat, and
/// group chat.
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
  final void Function(ChatMessage)? onBubbleBodyTap;
  final void Function(ChatMessage)? onOpenAttachment;

  /// Called with `(message wire id, emoji)` when a reaction chip is tapped. The
  /// owning screen applies the change through Rust and replaces just that row;
  /// rows without a wire id supply no callback (there is nothing to persist).
  final void Function(String, String)? onReact;

  /// Optional destination for a map-link launch failure (browser refused).
  final void Function(String)? onLocationLinkError;

  @override
  State<MessageChatBody> createState() => _MessageChatBodyState();
}

class _MessageChatBodyState extends State<MessageChatBody> {
  String? _unreadLabel;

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
    return MessageBubble(
      message: message,
      isOwn: message.peerId == null,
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
class MessageInputBar extends StatefulWidget {
  const MessageInputBar({
    super.key,
    required this.controller,
    required this.enabled,
    required this.hintText,
    required this.onSend,
    this.onPickFile,
    this.onChanged,
    this.replyTo,
    this.onCancelReply,
    this.sending = false,
  });

  final TextEditingController controller;
  final bool enabled;
  final String hintText;
  final VoidCallback onSend;
  final VoidCallback? onPickFile;

  /// While a save is in flight the composer stays editable (so a follow-up can
  /// be typed) but neither send action may start a second save.
  final bool sending;

  /// Notified on every composer edit; DM screens use it to send transient
  /// typing signals (US-009).
  final ValueChanged<String>? onChanged;

  /// Frozen quote shown above the field until the user sends or cancels it.
  final ReplyRef? replyTo;
  final VoidCallback? onCancelReply;

  @override
  State<MessageInputBar> createState() => _MessageInputBarState();
}

class _MessageInputBarState extends State<MessageInputBar> {
  late final FocusNode _focusNode = FocusNode(onKeyEvent: _onKeyEvent);

  @override
  void dispose() {
    _focusNode.dispose();
    super.dispose();
  }

  KeyEventResult _onKeyEvent(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent && event is! KeyRepeatEvent) {
      return KeyEventResult.ignored;
    }
    final key = event.logicalKey;
    if (key != LogicalKeyboardKey.enter &&
        key != LogicalKeyboardKey.numpadEnter) {
      return KeyEventResult.ignored;
    }
    final pressed = HardwareKeyboard.instance;
    final shift = pressed.isShiftPressed;
    final ctrl = pressed.isControlPressed || pressed.isMetaPressed;

    if (ctrl) {
      _trySend();
      return KeyEventResult.handled;
    }
    if (shift) {
      _insertNewline();
      return KeyEventResult.handled;
    }
    // Plain Enter: send a single-line draft, but insert a newline when the
    // composer already contains multiple lines.
    if (widget.controller.text.contains('\n')) {
      _insertNewline();
      return KeyEventResult.handled;
    }
    _trySend();
    return KeyEventResult.handled;
  }

  void _trySend() {
    if (!widget.enabled || widget.sending) return;
    widget.onSend();
  }

  void _insertNewline() {
    final controller = widget.controller;
    final selection = controller.selection;
    final text = controller.text;
    final start = selection.start >= 0 ? selection.start : text.length;
    final end = selection.end >= 0 ? selection.end : text.length;
    final newText = text.replaceRange(start, end, '\n');
    controller.value = TextEditingValue(
      text: newText,
      selection: TextSelection.collapsed(offset: start + 1),
    );
    widget.onChanged?.call(newText);
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (widget.replyTo != null)
              Container(
                key: const Key('reply-draft'),
                margin: const EdgeInsets.only(bottom: 6),
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                decoration: BoxDecoration(
                  color: cs.surfaceContainerHighest,
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: cs.outlineVariant),
                ),
                child: Row(
                  children: [
                    Icon(Icons.reply, size: 16, color: cs.onSurfaceVariant),
                    const SizedBox(width: 6),
                    Expanded(
                      child: Text(
                        _quotedHeader(widget.replyTo!),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 12,
                          color: cs.onSurfaceVariant,
                        ),
                      ),
                    ),
                    IconButton(
                      key: const Key('reply-cancel'),
                      onPressed: widget.onCancelReply,
                      icon: const Icon(Icons.close, size: 16),
                      tooltip: 'Cancel reply',
                      visualDensity: VisualDensity.compact,
                    ),
                  ],
                ),
              ),
            Row(
              children: [
                Expanded(
                  // Multiline composer. Enter sends a single-line draft;
                  // Shift+Enter inserts a newline; Ctrl/Cmd+Enter always sends;
                  // plain Enter inserts a newline once the draft is multiline.
                  child: TextField(
                    controller: widget.controller,
                    focusNode: _focusNode,
                    keyboardType: TextInputType.multiline,
                    textInputAction: TextInputAction.newline,
                    minLines: 1,
                    maxLines: null,
                    decoration: InputDecoration(
                      hintText: widget.hintText,
                      border: const OutlineInputBorder(),
                      isDense: true,
                      enabled: widget.enabled,
                    ),
                    onChanged: widget.onChanged,
                  ),
                ),
                const SizedBox(width: 8),
                if (widget.onPickFile != null)
                  IconButton(
                    onPressed: widget.enabled && !widget.sending
                        ? widget.onPickFile
                        : null,
                    icon: const Icon(Icons.attach_file),
                    tooltip: 'Attach a file',
                  ),
                IconButton.filled(
                  onPressed: widget.enabled && !widget.sending
                      ? widget.onSend
                      : null,
                  icon: const Icon(Icons.send),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

// ────────────────────────────────────────────────────────────────────────────
// Broadcast tab
// ────────────────────────────────────────────────────────────────────────────

/// Broadcast chat tab (peer-to-peer public messages), with selection/copy and
/// an unread "jump to latest" banner. Lives in the home IndexedStack, so the
/// shell owns the message/selection state and provides it through the widget.
class BroadcastChat extends StatefulWidget {
  const BroadcastChat({
    super.key,
    required this.messages,
    required this.scrollController,
    required this.serviceRunning,
    required this.onSend,
    required this.unreadCount,
    required this.onJumpToBottom,
    required this.selectionMode,
    required this.selectedIndices,
    required this.onBubbleDoubleTap,
    required this.onBubbleTap,
    required this.onCancelSelection,
    required this.onCopySelected,
    required this.onDeleteSelected,
    required this.onOpenPeerInfo,
    this.onBubbleBodyTap,
    this.onReply,
    this.onEdit,
    this.replyTo,
    this.onCancelReply,
    this.onPickFile,
    this.sending = false,
    this.onOpenAttachment,
    this.onReact,
    this.onLocationLinkError,
  });

  final List<ChatMessage> messages;
  final ScrollController scrollController;
  final bool serviceRunning;
  final Future<bool> Function(String) onSend;
  final int unreadCount;
  final VoidCallback onJumpToBottom;
  final bool selectionMode;
  final Set<int> selectedIndices;
  final void Function(int) onBubbleDoubleTap;
  final void Function(int) onBubbleTap;
  final VoidCallback onCancelSelection;
  final VoidCallback onCopySelected;
  final VoidCallback onDeleteSelected;
  final void Function(String) onOpenPeerInfo;
  final void Function(int)? onReply;
  final VoidCallback? onEdit;
  final ReplyRef? replyTo;
  final VoidCallback? onCancelReply;
  final VoidCallback? onPickFile;

  /// True while Home has a broadcast save in flight. The field stays editable,
  /// but neither send affordance may start a second save.
  final bool sending;
  final void Function(ChatMessage)? onOpenAttachment;

  /// Opens the sender's Peer Info on a single bubble-body tap. The host owns
  /// peer resolution; the shared body supplies only the message row.
  final void Function(ChatMessage)? onBubbleBodyTap;
  final void Function(String, String)? onReact;
  final void Function(String)? onLocationLinkError;

  @override
  State<BroadcastChat> createState() => _BroadcastChatState();
}

class _BroadcastChatState extends State<BroadcastChat> {
  final _controller = TextEditingController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _send() async {
    if (widget.sending) return;
    final rawText = _controller.text;
    final text = rawText.trim();
    if (text.isEmpty) return;
    final sent = await widget.onSend(text);
    // The save reports success so a failed send never loses the draft. Compare
    // the exact text again: the field stays editable while the save is pending,
    // and a follow-up typed in that window must survive completion.
    if (sent && mounted && _controller.text == rawText) {
      _controller.clear();
    }
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Column(
      children: [
        Container(
          color: cs.primaryContainer,
          child: SafeArea(
            bottom: false,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
              child: Row(
                children: [
                  const Icon(Icons.public, size: 20),
                  const SizedBox(width: 8),
                  Text(
                    'Broadcast',
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      color: cs.onPrimaryContainer,
                    ),
                  ),
                  const Spacer(),
                  if (!widget.serviceRunning)
                    Text(
                      ChatPlaceholders.offline,
                      style: const TextStyle(
                        fontSize: 12,
                        color: Colors.orange,
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
        MessageChatBody(
          messages: widget.messages,
          scrollController: widget.scrollController,
          loading: false,
          emptyText: widget.serviceRunning
              ? ChatPlaceholders.noMessagesYet
              : ChatPlaceholders.serviceNotRunning,
          selectionMode: widget.selectionMode,
          selectedIndices: widget.selectedIndices,
          onBubbleDoubleTap: widget.onBubbleDoubleTap,
          onBubbleTap: widget.onBubbleTap,
          onCancelSelection: widget.onCancelSelection,
          onCopySelected: widget.onCopySelected,
          onDeleteSelected: widget.onDeleteSelected,
          onReply: widget.onReply,
          onEdit: widget.onEdit,
          unreadCount: widget.unreadCount,
          onJumpToBottom: widget.onJumpToBottom,
          onOpenPeerInfo: widget.onOpenPeerInfo,
          onBubbleBodyTap: widget.onBubbleBodyTap,
          onOpenAttachment: widget.onOpenAttachment,
          onReact: widget.onReact,
          onLocationLinkError: widget.onLocationLinkError,
        ),
        MessageInputBar(
          controller: _controller,
          enabled: widget.serviceRunning,
          hintText: widget.serviceRunning
              ? 'Broadcast...'
              : ChatPlaceholders.offline,
          onSend: _send,
          onPickFile: widget.onPickFile,
          sending: widget.sending,
          replyTo: widget.replyTo,
          onCancelReply: widget.onCancelReply,
        ),
      ],
    );
  }
}

/// Owns the custom-reaction dialog's controller and in-flight flag.
///
/// The controller must live until the dialog route is gone: disposing it as
/// soon as `showDialog` completes is too early, because the text field still
/// rebuilds during the route's exit transition. A second submit (Enter while
/// validation is pending) must never fire the Rust-bound toggle twice.
class _CustomReactionDialog extends StatefulWidget {
  const _CustomReactionDialog();

  @override
  State<_CustomReactionDialog> createState() => _CustomReactionDialogState();
}

class _CustomReactionDialogState extends State<_CustomReactionDialog> {
  final _controller = TextEditingController();
  String? _error;
  bool _submitting = false;

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final raw = _controller.text.trim();
    if (raw.isEmpty || _submitting) return;
    // Ignore further Add taps / Enter submissions while validation is in flight.
    setState(() => _submitting = true);
    try {
      final valid = await nodeApi.validateEmoji(emoji: raw);
      if (!mounted) return;
      if (valid) {
        Navigator.pop(context, raw);
        return;
      }
      setState(() {
        _error = 'Enter 1–32 characters';
        _submitting = false;
      });
    } catch (_) {
      if (mounted) setState(() => _submitting = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Custom reaction'),
      content: TextField(
        controller: _controller,
        autofocus: true,
        decoration: InputDecoration(
          hintText: 'Emoji or short token',
          errorText: _error,
        ),
        onSubmitted: (_) => _submit(),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          onPressed: _submitting ? null : _submit,
          child: const Text('Add'),
        ),
      ],
    );
  }
}

/// A single message bubble: peer name (tappable to open peer info), content,
/// a live round-trip latency (incoming messages only), and a timestamp.
/// Double-tap enters selection mode; tapping toggles the bubble's selection,
/// or opens the conversation's peer when the host supplies a body action.
class MessageBubble extends StatelessWidget {
  const MessageBubble({
    super.key,
    required this.message,
    required this.isOwn,
    this.selected = false,
    this.selectionMode = false,
    this.onDoubleTap,
    this.onTap,
    this.onBodyTap,
    this.onOpenPeerInfo,
    this.onOpenAttachment,
    this.onReact,
    this.onLocationLinkError,
  });
  final ChatMessage message;
  final bool isOwn;
  final bool selected;
  final bool selectionMode;
  final VoidCallback? onDoubleTap;
  final VoidCallback? onTap;

  /// Single-tap body action. Nested sender/link/chip controls win their own
  /// taps, and selection mode supplies [onTap] instead.
  final VoidCallback? onBodyTap;
  final void Function(String)? onOpenPeerInfo;
  final VoidCallback? onOpenAttachment;
  final void Function(String)? onReact;
  final void Function(String)? onLocationLinkError;

  /// Menu value for the "Custom…" entry. The NUL prefix means no valid reaction
  /// token (which Rust validates as trimmed, non-empty text) can collide with it.
  static const String _customReaction = '\u0000custom';

  /// Show the Rust-owned quick-reaction palette plus a "Custom…" entry and
  /// forward the chosen token to the owning screen. Custom tokens are validated
  /// by Rust before they reach [react], so Dart never duplicates the rule or the
  /// emoji list. Kept here so every bubble gets the same affordance without the
  /// three chat screens duplicating a menu.
  Future<void> _pickReaction(
    BuildContext context,
    RelativeRect position,
    void Function(String) react,
  ) async {
    final palette = await nodeApi.quickReactions();
    if (!context.mounted) return;
    final choice = await showMenu<String>(
      context: context,
      position: position,
      items: [
        for (final token in palette)
          PopupMenuItem<String>(
            value: token,
            child: Text(token, style: const TextStyle(fontSize: 18)),
          ),
        const PopupMenuItem<String>(
          value: _customReaction,
          child: Text('Custom…'),
        ),
      ],
    );
    if (choice == null) return;
    if (choice != _customReaction) {
      react(choice);
      return;
    }
    if (!context.mounted) return;
    await _showCustomReactionDialog(context, react);
  }

  /// Prompt for an arbitrary reaction token, validate it through the Rust
  /// single source of truth, and forward the trimmed token on success.
  Future<void> _showCustomReactionDialog(
    BuildContext context,
    void Function(String) react,
  ) async {
    final token = await showDialog<String>(
      context: context,
      builder: (_) => const _CustomReactionDialog(),
    );
    if (token != null && context.mounted) react(token);
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final bg = isOwn ? cs.primaryContainer : cs.surfaceContainerHighest;
    final fg = isOwn ? cs.onPrimaryContainer : cs.onSurface;

    final senderName = _senderLabel(
      senderNickname: message.senderNickname,
      peerId: message.peerId,
      isOwn: isOwn,
    );
    // Tapping the sender name opens the peer info page (unless selecting).
    final onOpenPeerInfo =
        (!isOwn && !selectionMode && this.onOpenPeerInfo != null)
        ? () => this.onOpenPeerInfo!(message.peerId!)
        : null;

    return Align(
      alignment: isOwn ? Alignment.centerRight : Alignment.centerLeft,
      child: GestureDetector(
        onDoubleTap: onDoubleTap,
        onTap: onBodyTap ?? onTap,
        child: Container(
          margin: const EdgeInsets.symmetric(vertical: 3),
          constraints: BoxConstraints(
            maxWidth: MediaQuery.of(context).size.width * 0.75,
          ),
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          decoration: BoxDecoration(
            color: selected ? cs.primary.withAlpha(40) : bg,
            borderRadius: BorderRadius.circular(12),
            border: selected ? Border.all(color: cs.primary, width: 2) : null,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (!isOwn) _senderHeader(senderName, cs, fg, onOpenPeerInfo),
              if (message.replyTo != null) _replyHeader(message.replyTo!, fg),
              ..._bodyContent(fg),
              if ((message.reactions.isNotEmpty || onReact != null) &&
                  !selectionMode &&
                  message.msgId != null)
                _reactionStrip(context, fg),
              _metaRow(cs, fg),
            ],
          ),
        ),
      ),
    );
  }

  List<Widget> _bodyContent(Color fg) {
    return [
      if (message.content.isNotEmpty)
        Text(message.content, style: TextStyle(fontSize: 14, color: fg)),
      if (message.attachment != null)
        _AttachmentChip(
          attachment: message.attachment!,
          color: fg.withAlpha(200),
          onOpen: (selectionMode || onOpenAttachment == null)
              ? null
              : onOpenAttachment,
        ),
      if (message.content.isNotEmpty)
        _LocationLink(
          content: message.content,
          color: fg,
          enabled: !selectionMode,
          onError: onLocationLinkError,
        ),
    ];
  }

  Widget _reactionStrip(BuildContext context, Color fg) {
    final react = onReact;
    return Padding(
      key: const Key('reaction-chips'),
      padding: const EdgeInsets.only(top: 4),
      child: Wrap(
        spacing: 4,
        runSpacing: 2,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          for (final reaction in message.reactions)
            _ReactionChip(
              reaction: reaction,
              foreground: fg,
              onTap: react == null ? null : () => react(reaction.emoji),
            ),
          if (react != null) _addReactionButton(context, fg),
        ],
      ),
    );
  }

  Widget _addReactionButton(BuildContext context, Color fg) {
    return Builder(
      builder: (buttonContext) {
        return InkWell(
          key: const Key('add-reaction'),
          onTap: () {
            final box = buttonContext.findRenderObject() as RenderBox?;
            final overlay =
                Overlay.of(context).context.findRenderObject() as RenderBox?;
            final RelativeRect position;
            if (box != null && overlay != null) {
              final anchor = box.localToGlobal(Offset.zero, ancestor: overlay);
              position = RelativeRect.fromRect(
                Rect.fromLTWH(
                  anchor.dx,
                  anchor.dy,
                  box.size.width,
                  box.size.height,
                ),
                Offset.zero & overlay.size,
              );
            } else {
              position = const RelativeRect.fromLTRB(0, 0, 0, 0);
            }
            _pickReaction(context, position, onReact!);
          },
          borderRadius: BorderRadius.circular(10),
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
            decoration: BoxDecoration(
              color: fg.withAlpha(18),
              borderRadius: BorderRadius.circular(10),
              border: Border.all(color: fg.withAlpha(70)),
            ),
            child: Icon(
              Icons.add_reaction_outlined,
              size: 14,
              color: fg.withAlpha(160),
              semanticLabel: 'Add reaction',
            ),
          ),
        );
      },
    );
  }

  Widget _senderHeader(
    String senderName,
    ColorScheme cs,
    Color fg,
    VoidCallback? onOpen,
  ) {
    final label = Padding(
      padding: const EdgeInsets.only(bottom: 2),
      child: Text(
        senderName,
        style: _senderNameStyle(cs, fg, clickable: onOpen != null),
      ),
    );
    if (onOpen == null) return label;
    return GestureDetector(onTap: onOpen, child: label);
  }

  Widget _replyHeader(ReplyRef reply, Color fg) {
    return Padding(
      key: const Key('quote-header'),
      padding: const EdgeInsets.only(bottom: 4),
      child: Text(
        _quotedHeader(reply),
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: TextStyle(fontSize: 11, color: fg.withAlpha(150)),
      ),
    );
  }

  TextStyle _senderNameStyle(
    ColorScheme cs,
    Color fg, {
    required bool clickable,
  }) {
    return TextStyle(
      fontSize: 11,
      fontWeight: FontWeight.bold,
      color: clickable ? cs.primary : fg.withAlpha(180),
      decoration: clickable ? TextDecoration.underline : TextDecoration.none,
    );
  }

  Widget _metaRow(ColorScheme cs, Color fg) {
    return Padding(
      padding: const EdgeInsets.only(top: 2),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          // Lock marker for a DM that arrived sealed end to end (US-042). It
          // is in the metadata row so the body stays identical to the TUI's
          // `[e2e] `-prefixed line.
          if (message.encrypted) ...[
            Icon(
              Icons.lock,
              size: 12,
              color: cs.primary,
              semanticLabel: 'End-to-end encrypted',
            ),
            const SizedBox(width: 6),
          ],
          // Local-edit marker (US-005). The TUI appends the same canonical text
          // to the transcript line.
          if (message.edited) ...[
            Text(
              nodeApi.editedMarkerSync() ?? '(edited)',
              key: const Key('edited-marker'),
              style: const TextStyle(fontSize: 11),
            ),
            const SizedBox(width: 6),
          ],
          // Round-trip latency of a live incoming message, printed before the
          // time just as the TUI prefixes it onto the line.
          if (message.latency != null) ...[
            Text(
              message.latency!,
              style: TextStyle(fontSize: 11, color: fg.withAlpha(130)),
            ),
            const SizedBox(width: 6),
          ],
          _MessageTime(
            sentAt: message.sentAt,
            createdAt: message.createdAt,
            color: fg.withAlpha(130),
          ),
          // Delivery tick: a recipient acknowledged this outgoing message
          // (mirrors the TUI's confirmed prefix).
          if (isOwn && message.confirmed) ...[
            const SizedBox(width: 4),
            Icon(
              Icons.done_all,
              size: 12,
              color: fg.withAlpha(150),
              semanticLabel: 'Delivered',
            ),
          ],
        ],
      ),
    );
  }
}

/// Optional map link for a canonical location DM. Detection goes through Rust
/// so Dart never parses the body (and a fake without the override simply shows
/// no chip). The chip is inert while the bubble is in selection mode.
class _LocationLink extends StatefulWidget {
  const _LocationLink({
    required this.content,
    required this.color,
    required this.enabled,
    this.onError,
  });

  final String content;
  final Color color;
  final bool enabled;
  final void Function(String)? onError;

  @override
  State<_LocationLink> createState() => _LocationLinkState();
}

class _LocationLinkState extends State<_LocationLink> {
  String? _url;

  @override
  void initState() {
    super.initState();
    _detect();
  }

  @override
  void didUpdateWidget(covariant _LocationLink oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.content != widget.content) {
      _url = null;
      _detect();
    }
  }

  Future<void> _detect() async {
    try {
      final url = await nodeApi.locationMessageUrl(content: widget.content);
      if (!mounted) return;
      if (url != null) setState(() => _url = url);
    } catch (_) {
      // Ordinary chat text (and test doubles with no override) has no map link.
    }
  }

  Future<void> _open() async {
    final url = _url;
    if (url == null || !widget.enabled) return;
    final error = await openRemoteUrlOverride(url);
    if (error != null) widget.onError?.call(error);
  }

  @override
  Widget build(BuildContext context) {
    final url = _url;
    if (url == null) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: InkWell(
        key: const Key('location-map-link'),
        onTap: widget.enabled ? () => unawaited(_open()) : null,
        borderRadius: BorderRadius.circular(6),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.map_outlined, size: 14, color: widget.color),
            const SizedBox(width: 6),
            Text(
              'Open map',
              style: TextStyle(fontSize: 12, color: widget.color),
            ),
          ],
        ),
      ),
    );
  }
}

/// The file-attachment chip (files lane §12) shown inside a bubble: a
/// tappable `[file] name (size)` summary that opens the stored blob. The size
/// text is Rust's [MobileAttachment.sizeLabel], so both frontends format bytes
/// identically.
class _AttachmentChip extends StatelessWidget {
  const _AttachmentChip({
    required this.attachment,
    required this.color,
    this.onOpen,
  });

  final MobileAttachment attachment;
  final Color color;
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: onOpen,
      child: Container(
        margin: const EdgeInsets.only(top: 4),
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
        decoration: BoxDecoration(
          color: color.withAlpha(25),
          borderRadius: BorderRadius.circular(6),
          border: Border.all(color: color.withAlpha(90)),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              Icons.insert_drive_file,
              size: 14,
              color: onOpen != null
                  ? Theme.of(context).colorScheme.primary
                  : color,
            ),
            const SizedBox(width: 6),
            Flexible(
              child: Text(
                attachment.chip,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 12,
                  color: onOpen != null
                      ? Theme.of(context).colorScheme.primary
                      : color,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// One aggregated reaction chip (US-008). The emoji/count/`mine` fields come
/// straight from Rust's [ReactionSummary]; the chip is tappable to toggle this
/// install's reaction and is visually marked when we are among the reactors.
class _ReactionChip extends StatelessWidget {
  const _ReactionChip({
    required this.reaction,
    required this.foreground,
    this.onTap,
  });

  final ReactionSummary reaction;
  final Color foreground;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final active = reaction.mine;
    final color = active ? cs.primary : foreground.withAlpha(150);
    return Semantics(
      label: '${reaction.emoji} ${reaction.count}',
      button: onTap != null,
      child: InkWell(
        key: Key('reaction-${reaction.emoji}'),
        onTap: onTap,
        borderRadius: BorderRadius.circular(10),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
          decoration: BoxDecoration(
            color: active ? cs.primary.withAlpha(30) : foreground.withAlpha(18),
            borderRadius: BorderRadius.circular(10),
            border: Border.all(
              color: active ? cs.primary : foreground.withAlpha(70),
            ),
          ),
          child: Text(
            '${reaction.emoji} ${reaction.count}',
            style: TextStyle(
              fontSize: 12,
              fontWeight: active ? FontWeight.bold : FontWeight.normal,
              color: color,
            ),
          ),
        ),
      ),
    );
  }
}

/// Bubble timestamp: `sentAt` when the message carries one, else Rust's
/// canonical `format_time_hhmm`. The in-process transport resolves
/// synchronously; the remote (web) transport memoizes Rust's answers, so only
/// a cold miss shows the raw timestamp for a frame before the formatted one.
class _MessageTime extends StatefulWidget {
  const _MessageTime({
    required this.sentAt,
    required this.createdAt,
    required this.color,
  });

  final String? sentAt;
  final String createdAt;
  final Color color;

  @override
  State<_MessageTime> createState() => _MessageTimeState();
}

class _MessageTimeState extends State<_MessageTime> {
  Future<String>? _future;
  String? _resolved;

  @override
  void initState() {
    super.initState();
    _resolve();
  }

  @override
  void didUpdateWidget(covariant _MessageTime oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.createdAt != widget.createdAt ||
        oldWidget.sentAt != widget.sentAt) {
      _future = null;
      _resolved = null;
      _resolve();
    }
  }

  void _resolve() {
    final sentAt = widget.sentAt;
    if (sentAt != null) {
      _resolved = sentAt;
      return;
    }
    final sync = nodeApi.formatTimeHhmmSync(dt: widget.createdAt);
    if (sync != null) {
      _resolved = sync;
      return;
    }
    _future ??= nodeApi.formatTimeHhmm(dt: widget.createdAt);
  }

  @override
  Widget build(BuildContext context) {
    final resolved = _resolved;
    final style = TextStyle(fontSize: 10, color: widget.color);
    if (resolved != null) return Text(resolved, style: style);
    return FutureBuilder<String>(
      future: _future,
      builder: (context, snapshot) => Text(
        // Rust's raw timestamp until its formatted answer lands.
        snapshot.data ?? widget.createdAt,
        style: style,
      ),
    );
  }
}
