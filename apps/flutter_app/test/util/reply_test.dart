import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';

import '../helpers/fake_node_api.dart';

ChatMessage _msg({
  required String? peerId,
  required bool sent,
  String? senderNickname,
}) {
  return ChatMessage(
    id: 1,
    content: 'hi',
    peerId: peerId,
    origin: ChatMessageOrigin(isBroadcast: false, sent: sent),
    targetPeer: null,
    msgId: 'm1',
    replyTo: null,
    sentAt: null,
    createdAt: 'now',
    senderNickname: senderNickname,
    attachment: null,
    encrypted: false,
    confirmed: false,
    edited: false,
    latency: null,
    reactions: const [],
  );
}

void main() {
  group('quotedHeader', () {
    test('formats a normal reply header', () {
      const reply = ReplyRef(msgId: 'm1', sender: 'Alice', preview: 'hello');
      expect(quotedHeader(reply), '↳ Alice: hello');
    });

    test('collapses whitespace and newlines to a single line', () {
      const reply = ReplyRef(
        msgId: 'm1',
        sender: 'Ali  ce',
        preview: 'hello\nworld\tthere',
      );
      expect(quotedHeader(reply), '↳ Ali ce: hello world there');
    });

    test('truncates long sender/preview like Rust preview_line', () {
      final long = 'x' * 90;
      final reply = ReplyRef(msgId: 'm1', sender: long, preview: long);
      final header = quotedHeader(reply);
      expect(header, startsWith('↳ ${'x' * 80}…: ${'x' * 80}…'));
      expect(header.contains('\n'), isFalse);
    });

    test('NodeApi quotedHeader matches canonical formatting', () async {
      final api = FakeNodeApi();
      const reply = ReplyRef(
        msgId: 'm1',
        sender: ' Alice  ',
        preview: '  hello\nworld  ',
      );
      expect(await api.quotedHeader(reply: reply), quotedHeader(reply));
    });

    test('NodeApi quotedHeaderSync mirrors canonical formatting', () {
      final api = FakeNodeApi();
      const reply = ReplyRef(
        msgId: 'm1',
        sender: ' Alice  ',
        preview: '  hello\nworld  ',
      );
      expect(api.quotedHeaderSync(reply: reply), quotedHeader(reply));
    });
  });

  group('messageSenderLabel', () {
    test('messageSenderLabelFromParts matches the primitive rule', () {
      expect(
        messageSenderLabelFromParts(
          senderNickname: 'Alice',
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        'Alice',
      );
      expect(
        messageSenderLabelFromParts(
          senderNickname: null,
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        '90abcdef',
      );
      expect(
        messageSenderLabelFromParts(
          senderNickname: null,
          peerId: '1234567890abcdef',
          isOwn: true,
        ),
        'Me',
      );
      expect(
        messageSenderLabelFromParts(
          senderNickname: null,
          peerId: null,
          isOwn: false,
        ),
        'Unknown',
      );
    });

    test('prefers sender nickname', () {
      expect(
        messageSenderLabel(
          _msg(peerId: 'peer-12345678', sent: false, senderNickname: 'Alice'),
        ),
        'Alice',
      );
    });

    test('falls back to short peer id tail for unknown peer', () {
      expect(
        messageSenderLabel(
          _msg(peerId: '1234567890abcdef', sent: false, senderNickname: null),
        ),
        '90abcdef',
      );
    });

    test('falls back to Me for own message without nickname', () {
      expect(
        messageSenderLabel(
          _msg(peerId: null, sent: true, senderNickname: null),
        ),
        'Me',
      );
    });

    test('keeps explicit empty nickname (presence semantics)', () {
      expect(
        messageSenderLabel(
          _msg(peerId: '1234567890abcdef', sent: false, senderNickname: ''),
        ),
        '',
      );
    });

    test('matches the Rust-owned NodeApi rule for every case', () async {
      final api = FakeNodeApi();
      final cases = <({ChatMessage message, bool? isOwn})>[
        (
          message: _msg(
            peerId: '1234567890abcdef',
            sent: false,
            senderNickname: 'Alice',
          ),
          isOwn: null,
        ),
        (
          message: _msg(
            peerId: '1234567890abcdef',
            sent: false,
            senderNickname: null,
          ),
          isOwn: null,
        ),
        (
          message: _msg(peerId: null, sent: true, senderNickname: null),
          isOwn: null,
        ),
        // Own row with a peer id still prefers "Me" over the tail.
        (
          message: _msg(
            peerId: '1234567890abcdef',
            sent: true,
            senderNickname: null,
          ),
          isOwn: true,
        ),
        (
          message: _msg(peerId: null, sent: false, senderNickname: null),
          isOwn: false,
        ),
        (
          message: _msg(
            peerId: '1234567890abcdef',
            sent: false,
            senderNickname: '',
          ),
          isOwn: null,
        ),
      ];
      for (final c in cases) {
        final own = c.isOwn ?? c.message.peerId == null;
        expect(
          messageSenderLabel(c.message, isOwn: c.isOwn),
          await api.messageSenderLabel(
            senderNickname: c.message.senderNickname,
            peerId: c.message.peerId,
            isOwn: own,
          ),
          reason:
              'peerId=${c.message.peerId} nickname=${c.message.senderNickname} isOwn=${c.isOwn}',
        );
      }
    });
  });

  group('NodeApi.messageSenderLabel', () {
    test('matches canonical Rust-owned rule', () async {
      final api = FakeNodeApi();
      expect(
        await api.messageSenderLabel(
          senderNickname: 'Alice',
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        'Alice',
      );
      expect(
        await api.messageSenderLabel(
          senderNickname: null,
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        '90abcdef',
      );
      // Own rows prefer "Me" over peer tail.
      expect(
        await api.messageSenderLabel(
          senderNickname: null,
          peerId: '1234567890abcdef',
          isOwn: true,
        ),
        'Me',
      );
      expect(
        await api.messageSenderLabel(
          senderNickname: null,
          peerId: null,
          isOwn: true,
        ),
        'Me',
      );
      expect(
        await api.messageSenderLabel(
          senderNickname: null,
          peerId: null,
          isOwn: false,
        ),
        'Unknown',
      );
    });

    test('NodeApi messageSenderLabelSync matches canonical rule', () {
      final api = FakeNodeApi();
      expect(
        api.messageSenderLabelSync(
          senderNickname: 'Alice',
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        'Alice',
      );
      expect(
        api.messageSenderLabelSync(
          senderNickname: null,
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        '90abcdef',
      );
      expect(
        api.messageSenderLabelSync(
          senderNickname: null,
          peerId: '1234567890abcdef',
          isOwn: true,
        ),
        'Me',
      );
      expect(
        api.messageSenderLabelSync(
          senderNickname: null,
          peerId: null,
          isOwn: true,
        ),
        'Me',
      );
      expect(
        api.messageSenderLabelSync(
          senderNickname: null,
          peerId: null,
          isOwn: false,
        ),
        'Unknown',
      );
    });
  });
}
