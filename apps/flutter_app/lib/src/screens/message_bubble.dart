part of 'messages.dart';

class MessageBubble extends StatelessWidget {
  const MessageBubble({
    super.key,
    required this.message,
    required this.isOwn,
    this.seen,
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

  /// Whether a kind-2 read receipt exists for this row (the owning screen's
  /// decoration set); `null`/`false` render no eye icon.
  final bool? seen;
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
          // Read receipt (kind-2, opt-in): the recipient viewed this outgoing
          // message. Implies delivery, so it renders beside the tick. The
          // screen owns the decoration set and passes it in.
          if (isOwn && seen == true) ...[
            const SizedBox(width: 4),
            Icon(
              Icons.visibility_outlined,
              size: 12,
              color: fg.withAlpha(150),
              semanticLabel: 'Seen',
            ),
          ],
        ],
      ),
    );
  }
}
