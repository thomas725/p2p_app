import '../data/node_api.dart';

/// Rust-owned empty-chat placeholder strings.
///
/// Prefers NodeApi sync values (FRB direct / HTTP memoized) and falls back to
/// the local Dart mirror only on a cold remote miss.
class ChatPlaceholders {
  static String get noMessagesYet =>
      nodeApi.noMessagesYetPlaceholderSync() ?? noMessagesYetFallback();
  static String get serviceNotRunning =>
      nodeApi.serviceNotRunningPlaceholderSync() ?? serviceNotRunningFallback();
  static String get offline => nodeApi.offlineLabelSync() ?? offlineFallback();
  static String get noDmMessages =>
      nodeApi.noDmMessagesPlaceholderSync() ?? noDmMessagesFallback();
  static String get noGroupMessages =>
      nodeApi.noGroupMessagesPlaceholderSync() ?? noGroupMessagesFallback();
}
