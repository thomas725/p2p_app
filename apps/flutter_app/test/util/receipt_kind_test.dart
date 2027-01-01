import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';

void main() {
  group('receiptKindIsSeen', () {
    test('treats DM seen kind 2 as seen', () {
      expect(receiptKindIsSeen('2'), isTrue);
    });

    test('treats group seen kind 4 as seen', () {
      expect(receiptKindIsSeen('4'), isTrue);
    });

    test('treats delivery kinds as not seen', () {
      expect(receiptKindIsSeen('0'), isFalse);
      expect(receiptKindIsSeen('1'), isFalse);
      expect(receiptKindIsSeen('3'), isFalse);
    });

    test('treats unknown or missing kind as not seen', () {
      expect(receiptKindIsSeen(null), isFalse);
      expect(receiptKindIsSeen(''), isFalse);
      expect(receiptKindIsSeen('nope'), isFalse);
    });
  });
}
