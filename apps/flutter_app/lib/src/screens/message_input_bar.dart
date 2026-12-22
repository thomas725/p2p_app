part of 'messages.dart';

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
