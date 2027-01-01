part of 'messages.dart';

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

  /// Reveals the searched message row (`MessageChatBody.jumpToMessage`).
  final _chatBodyKey = GlobalKey<MessageChatBodyState>();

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
                  IconButton(
                    key: const Key('broadcast-export'),
                    icon: const Icon(Icons.file_download_outlined, size: 20),
                    tooltip: 'Export transcript',
                    color: cs.onPrimaryContainer,
                    onPressed: () =>
                        unawaited(exportConversationTranscript(nodeApi)),
                  ),
                  IconButton(
                    key: const Key('broadcast-search'),
                    icon: const Icon(Icons.search, size: 20),
                    tooltip: 'Search conversation',
                    color: cs.onPrimaryContainer,
                    onPressed: () => unawaited(
                      showChatSearchDialog(
                        context,
                        onJump: (hit) => _chatBodyKey.currentState
                            ?.jumpToMessage(hit.messageId),
                      ),
                    ),
                  ),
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
          key: _chatBodyKey,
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
