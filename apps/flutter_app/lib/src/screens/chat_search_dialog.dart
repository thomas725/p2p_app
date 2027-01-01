part of 'messages.dart';


/// Open the shared conversation-search flow.
///
/// Asks for a query with the owned text prompt, runs Rust's scoped history
/// search (scope: [groupId] wins, then [peerId], both null means the broadcast
/// chat) and lists the Rust-formatted hits. Every display string (sender
/// label, snippet, timestamp) comes from Rust; Dart only lays the rows out.
///
/// Tapping a hit closes the dialog and forwards it to [onJump] (typically
/// scrolling the chat body to that message). A blank query cancels silently;
/// a failed search surfaces a SnackBar.
Future<void> showChatSearchDialog(
  BuildContext context, {
  String? peerId,
  String? groupId,
  void Function(ChatSearchResult hit)? onJump,
}) async {
  final query = await showDialog<String>(
    context: context,
    builder: (_) => const OwnedTextPromptDialog(
      title: 'Search conversation',
      hintText: 'Text to find in this chat',
      actionLabel: 'Search',
      fieldKey: Key('chat-search-input'),
      confirmKey: Key('chat-search-confirm'),
    ),
  );
  if (query == null || query.trim().isEmpty) return;
  if (!context.mounted) return;

  final List<ChatSearchResult> hits;
  try {
    hits = await nodeApi.searchChatMessages(
      peerId: peerId,
      groupId: groupId,
      query: query,
    );
  } catch (e) {
    if (!context.mounted) return;
    ScaffoldMessenger.of(
      context,
    ).showSnackBar(SnackBar(content: Text('Search failed: $e')));
    return;
  }
  if (!context.mounted) return;

  await showDialog<void>(
    context: context,
    builder: (dialogContext) => AlertDialog(
      key: const Key('chat-search-results'),
      title: Text(hits.isEmpty ? 'No matches' : '${hits.length} matches'),
      content: SizedBox(
        width: double.maxFinite,
        child: hits.isEmpty
            ? const Padding(
                padding: EdgeInsets.symmetric(vertical: 12),
                child: Text(
                  'No messages in this conversation contain that text.',
                ),
              )
            : ListView.builder(
                shrinkWrap: true,
                itemCount: hits.length,
                itemBuilder: (_, i) {
                  final hit = hits[i];
                  return ListTile(
                    key: Key('chat-search-hit-$i'),
                    dense: true,
                    title: Text(
                      hit.snippet,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                    subtitle: Text('${hit.timestamp} · ${hit.senderLabel}'),
                    onTap: () {
                      Navigator.of(dialogContext).pop();
                      onJump?.call(hit);
                    },
                  );
                },
              ),
      ),
      actions: [
        TextButton(
          key: const Key('chat-search-close'),
          onPressed: () => Navigator.of(dialogContext).pop(),
          child: const Text('Close'),
        ),
      ],
    ),
  );
}
