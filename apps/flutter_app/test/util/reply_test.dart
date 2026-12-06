import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';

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
  });
}
