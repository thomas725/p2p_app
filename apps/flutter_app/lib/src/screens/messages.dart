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
import 'package:p2p_app_flutter/src/util/chat_export.dart';
import 'package:p2p_app_flutter/src/util/thumbnail_image.dart';

part 'messages_bubble_widgets.dart';
part 'broadcast_chat.dart';
part 'message_input_bar.dart';
part 'message_chat_body.dart';
part 'message_bubble.dart';
part 'chat_search_dialog.dart';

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

/// Whether a receipt kind means "seen/read" (DM kind 2, group kind 4).
/// Mirrors Rust receipt-kind constants; persistence/semantics stay in Rust.
bool receiptKindIsSeen(String? content) {
  final kind = int.tryParse(content ?? '');
  return kind == 2 || kind == 4;
}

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
