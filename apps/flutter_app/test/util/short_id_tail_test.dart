import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

void main() {
  group('shortIdTail', () {
    test('returns last max chars', () {
      expect(shortIdTail('0123456789abcdef', max: 8), '89abcdef');
      expect(shortIdTail('0123456789abcdef', max: 3), 'def');
    });

    test('returns full id when short enough', () {
      expect(shortIdTail('abc', max: 8), 'abc');
      expect(shortIdTail('', max: 8), '');
    });
  });
}
