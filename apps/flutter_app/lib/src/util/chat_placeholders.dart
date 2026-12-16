import '../data/node_api.dart';

/// Rust-owned empty-chat placeholder strings, cached for sync UI use.
class ChatPlaceholders {
  static String noMessagesYet = 'No messages yet. Send one!';
  static String noDmMessages = 'No messages with this peer.';
  static String noGroupMessages = 'No messages in this group yet.';

  static Future<void> load(NodeApi api) async {
    try {
      noMessagesYet = await api.noMessagesYetPlaceholder();
    } catch (_) {}
    try {
      noDmMessages = await api.noDmMessagesPlaceholder();
    } catch (_) {}
    try {
      noGroupMessages = await api.noGroupMessagesPlaceholder();
    } catch (_) {}
  }
}
