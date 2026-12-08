import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';

import '../helpers/fake_node_api.dart';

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
        messageSenderLabelFromParts(
          senderNickname: 'Alice',
          peerId: 'peer-12345678',
          isOwn: false,
        ),
        'Alice',
      );
    });

    test('falls back to short peer id tail for unknown peer', () {
      expect(
        messageSenderLabelFromParts(
          senderNickname: null,
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        '90abcdef',
      );
    });

    test('falls back to Me for own message without nickname', () {
      expect(
        messageSenderLabelFromParts(
          senderNickname: null,
          peerId: null,
          isOwn: true,
        ),
        'Me',
      );
    });

    test('keeps explicit empty nickname (presence semantics)', () {
      expect(
        messageSenderLabelFromParts(
          senderNickname: '',
          peerId: '1234567890abcdef',
          isOwn: false,
        ),
        '',
      );
    });

    test('matches the Rust-owned NodeApi rule for every case', () async {
      final api = FakeNodeApi();
      final cases = <({String? senderNickname, String? peerId, bool isOwn})>[
        (senderNickname: 'Alice', peerId: '1234567890abcdef', isOwn: false),
        (senderNickname: null, peerId: '1234567890abcdef', isOwn: false),
        (senderNickname: null, peerId: null, isOwn: true),
        // Own row with a peer id still prefers "Me" over the tail.
        (senderNickname: null, peerId: '1234567890abcdef', isOwn: true),
        (senderNickname: null, peerId: null, isOwn: false),
        (senderNickname: '', peerId: '1234567890abcdef', isOwn: false),
      ];
      for (final c in cases) {
        expect(
          messageSenderLabelFromParts(
            senderNickname: c.senderNickname,
            peerId: c.peerId,
            isOwn: c.isOwn,
          ),
          await api.messageSenderLabel(
            senderNickname: c.senderNickname,
            peerId: c.peerId,
            isOwn: c.isOwn,
          ),
          reason:
              'peerId=${c.peerId} nickname=${c.senderNickname} isOwn=${c.isOwn}',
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
