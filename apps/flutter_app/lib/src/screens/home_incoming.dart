part of 'home.dart';

/// Incoming broadcast/DM persistence extracted from `_HomeScreenState`
/// (extension methods in the same library keep private call sites).
extension _HomeIncoming on _HomeScreenState {
  /// Append an incoming broadcast to the chat. `latency` is the live
  /// round-trip time the event carried (the TUI renders it inline; it is
  /// decoration only and never persisted).
  Future<void> _saveIncomingBroadcast(
    String content,
    String peerId,
    String? nickname,
    String? latency, {
    String? msgId,
    ReplyRef? replyTo,
    required bool encrypted,
    MobileAttachment? attachment,
  }) async {
    try {
      final msg = await nodeApi.saveIncomingMessage(
        content: content,
        peerId: peerId,
        isDirect: false,
        nickname: nickname,
        latency: latency,
        msgId: msgId,
        replyTo: replyTo,
        attachment: attachment,
        encrypted: encrypted,
      );
      if (mounted) {
        _appendBroadcastMessage(msg);
        _scrollToBottom();
        // Every message changes the sender's last-seen and the contact's
        // counts. Refresh after the write so Contacts matches the TUI even
        // when the envelope carries no nickname (common after first contact).
        await _refreshRoster();
      }
    } catch (e) {
      debugPrint('Failed to save incoming: $e');
    }
  }

  /// Persist an incoming DM without displaying it in the broadcast chat.
  Future<void> _persistIncomingDm(
    String content,
    String peerId,
    String? nickname,
    String? latency, {
    String? msgId,
    ReplyRef? replyTo,
    required bool encrypted,
    MobileAttachment? attachment,
  }) async {
    try {
      await nodeApi.saveIncomingMessage(
        content: content,
        peerId: peerId,
        isDirect: true,
        nickname: nickname,
        latency: latency,
        msgId: msgId,
        replyTo: replyTo,
        attachment: attachment,
        encrypted: encrypted,
      );
      // DMs update the contact's aggregate count even without a nickname.
      if (mounted) await _refreshRoster();
    } catch (e) {
      debugPrint('Failed to save incoming DM: $e');
    }
  }
}
