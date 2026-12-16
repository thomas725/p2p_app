import '../data/node_api.dart';

/// Rust-owned empty-chat placeholder strings, cached for sync UI use.
class ChatPlaceholders {
  static String noMessagesYet = 'No messages yet. Send one!';
  static String serviceNotRunning = 'Start the service to chat.';
  static String offline = 'Offline';
  static String noDmMessages = 'No messages with this peer.';
  static String noGroupMessages = 'No messages in this group yet.';

  static Future<void> load(NodeApi api) async {
    await Future.wait<void>([
      () async {
        try {
          noMessagesYet = await api.noMessagesYetPlaceholder();
        } catch (_) {}
      }(),
      () async {
        try {
          serviceNotRunning = await api.serviceNotRunningPlaceholder();
        } catch (_) {}
      }(),
      () async {
        try {
          offline = await api.offlineLabel();
        } catch (_) {}
      }(),
      () async {
        try {
          noDmMessages = await api.noDmMessagesPlaceholder();
        } catch (_) {}
      }(),
      () async {
        try {
          noGroupMessages = await api.noGroupMessagesPlaceholder();
        } catch (_) {}
      }(),
    ]);
  }
}
