// Hand-written helpers for the US-006 reply/quote UI.
//
// Rust owns the wire snapshot (`ReplyRef`), the canonical quoted header and all
// the rules that freeze a draft (sender label, attachment body and bounded
// preview). Dart asks the node for a draft via [replyDraftFor] when the user
// picks Reply and renders the frozen strings later. The remaining helpers here
// prefer the Rust-owned FRB rules first and keep local mirrors only as
// fallbacks for FRB-less tests / cold web cache misses.

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' as mobile;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart' show shortIdTail;

/// Canonical sender label from message fields. Mirrors Rust
/// `mobile_api::message_sender_label` (nickname > Me(for own) > peer-id tail
/// > Unknown). Prefers the Rust-owned rule; kept as fallback for FRB-less tests
/// / cold web misses.
String messageSenderLabelFromParts({
  String? senderNickname,
  String? peerId,
  required bool isOwn,
}) {
  try {
    final label = nodeApi.messageSenderLabelSync(
      senderNickname: senderNickname,
      peerId: peerId,
      isOwn: isOwn,
    );
    if (label != null) return label;
  } catch (_) {}
  try {
    return mobile.messageSenderLabel(
      senderNickname: senderNickname,
      peerId: peerId,
      isOwn: isOwn,
    );
  } catch (_) {
    if (senderNickname != null) return senderNickname;
    if (isOwn) return 'Me';
    if (peerId == null) return 'Unknown';
    return shortIdTail(peerId);
  }
}

/// Mirrors Rust `reply::preview_line`: collapses whitespace to one bounded line.
///
/// Prefers the Rust-owned rule; kept as fallback when RustLib is unavailable.
String _previewLine(String value) {
  try {
    return mobile.previewLine(value: value);
  } catch (_) {
    final flat = value
        .trim()
        .split(RegExp(r'\s+'))
        .where((p) => p.isNotEmpty)
        .join(' ');
    final chars = flat.runes.toList(growable: false);
    const max = 80;
    if (chars.length <= max) return flat;
    return '${String.fromCharCodes(chars.take(max))}…';
  }
}

/// The canonical quoted header Rust prepends to a transcript line.
///
/// Prefers the Rust-owned rule; falls back to the local mirror when RustLib is
/// unavailable (e.g. widget tests).
String quotedHeader(ReplyRef reply) {
  try {
    final header = nodeApi.quotedHeaderSync(reply: reply);
    if (header != null) return header;
  } catch (_) {}
  try {
    return mobile.quotedHeader(reply: reply);
  } catch (_) {
    return '↳ ${_previewLine(reply.sender)}: ${_previewLine(reply.preview)}';
  }
}

/// Freeze [message] into an immutable reply draft. The construction rules live
/// in Rust and run through [NodeApi] on both transports, so no frontend can
/// drift from the TUI's quote capture. Returns null when the row has no stable
/// wire id (the Reply action is disabled for those rows in every chat surface).
Future<ReplyRef?> replyDraftFor(ChatMessage message) => nodeApi.replyDraft(
  msgId: message.msgId,
  senderNickname: message.senderNickname,
  peerId: message.peerId,
  content: message.content,
  attachment: message.attachment,
);
