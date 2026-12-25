import '../data/node_api.dart';

/// Rust-owned empty-chat placeholder strings, cached for sync UI use.
class ChatPlaceholders {
  static String noMessagesYet = noMessagesYetFallback();
  static String serviceNotRunning = serviceNotRunningFallback();
  static String offline = offlineFallback();
  static String noDmMessages = noDmMessagesFallback();
  static String noGroupMessages = noGroupMessagesFallback();

  static Future<void> load(NodeApi api) async {
    Future<void> loadOne(
      Future<String> Function() fetch,
      void Function(String) setValue,
    ) async {
      try {
        setValue(await fetch());
      } catch (_) {}
    }

    await Future.wait<void>([
      loadOne(api.noMessagesYetPlaceholder, (v) => noMessagesYet = v),
      loadOne(api.serviceNotRunningPlaceholder, (v) => serviceNotRunning = v),
      loadOne(api.offlineLabel, (v) => offline = v),
      loadOne(api.noDmMessagesPlaceholder, (v) => noDmMessages = v),
      loadOne(api.noGroupMessagesPlaceholder, (v) => noGroupMessages = v),
    ]);
  }
}
