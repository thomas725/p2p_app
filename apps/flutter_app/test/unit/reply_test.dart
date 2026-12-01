// Unit tests for the shared reply-display helpers.
//
// `messageSenderLabel` is the one Dart-side sender-label rule: nickname first,
// then the short peer-id *tail* (mirroring Rust's `fmt::short_peer_id` and
// `mobile_api::reply_sender_label`), with `Me` only for our own rows. The TUI
// prints `[tail8]` in the same situation, so the two frontends agree about
// which part of an id a user sees.

import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';

ChatMessage _message({String? peerId, String? senderNickname}) => ChatMessage(
  id: 1,
  content: 'hello',
  peerId: peerId,
  origin: ChatMessageOrigin(isBroadcast: true, sent: peerId == null),
  createdAt: '2026-01-01 10:00:00',
  senderNickname: senderNickname,
  encrypted: false,
  confirmed: false,
  edited: false,
  reactions: const [],
);

void main() {
  group('messageSenderLabel', () {
    test('prefers the resolved nickname in every direction', () {
      expect(
        messageSenderLabel(_message(peerId: 'peer-1', senderNickname: 'Alice')),
        'Alice',
      );
      expect(
        messageSenderLabel(_message(senderNickname: 'Me Myself'), isOwn: true),
        'Me Myself',
      );
    });

    test('falls back to the short id tail for an unnamed peer', () {
      const peerId = '12D3KooWJ5hZ8gT7pQm4nXb2cVf6yHk';
      final label = messageSenderLabel(_message(peerId: peerId));
      expect(label, '2cVf6yHk');
      expect(label.length, 8);
      expect(
        peerId.endsWith(label),
        isTrue,
        reason: 'the sender label must be a suffix, like the TUI tag',
      );
    });

    test('keeps a peer id that already fits', () {
      expect(messageSenderLabel(_message(peerId: 'short')), 'short');
    });

    test('uses Me for our own rows', () {
      expect(messageSenderLabel(_message()), 'Me');
      // A widget that tracks ownership separately can say so even when the row
      // carries a peer id (e.g. an outgoing DM).
      expect(messageSenderLabel(_message(peerId: 'peer-1'), isOwn: true), 'Me');
    });

    test('reports Unknown when ownership and the peer id are both absent', () {
      expect(messageSenderLabel(_message(), isOwn: false), 'Unknown');
    });
  });
}
