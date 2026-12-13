// Unit tests for the shared UI helpers.
//
// `shortIdTail` is the one Dart-side truncation rule: it must mirror Rust's
// `fmt::short_peer_id` (last N characters), because the TUI uses that tail form
// for every short-id label. A prefix here and a suffix there would make the two
// frontends disagree about which part of an id a user sees.

import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/util/ui_utils.dart'
    show chatTopicName, nameOrigin, shortIdTail;

void main() {
  group('shortIdTail', () {
    test('keeps an id that already fits', () {
      expect(shortIdTail('abcd1234'), 'abcd1234');
      expect(shortIdTail('short'), 'short');
      expect(shortIdTail(''), '');
    });

    test('keeps the tail of a longer id (mirrors Rust short_peer_id)', () {
      const id = '12D3KooWJ5hZ8gT7pQm4nXb2cVf6yHk';
      expect(shortIdTail(id), '2cVf6yHk');
      expect(shortIdTail(id).length, 8);
      expect(
        id.endsWith(shortIdTail(id)),
        isTrue,
        reason: 'the short form must be a suffix, not a prefix',
      );
      expect(shortIdTail(id), isNot(startsWith('12D3Koo')));
    });

    test('honours an explicit width', () {
      const id = 'abcdefghijklmnopqrstuvwxyz';
      expect(shortIdTail(id, max: 16), 'klmnopqrstuvwxyz');
      expect(shortIdTail(id, max: 12), 'opqrstuvwxyz');
      expect(shortIdTail(id, max: 4), 'wxyz');
      expect(shortIdTail('abc', max: 16), 'abc');
    });
  });

  test('chatTopicName falls back when FRB is unavailable', () {
    expect(chatTopicName(), 'test-net');
  });

  group('nameOrigin fallback', () {
    test('prefers local nickname', () {
      final origin = nameOrigin(
        localNickname: 'Local',
        receivedNickname: 'Remote',
      );
      expect(origin.label, 'Local nickname');
      expect(origin.detail, 'You set this nickname for the peer.');
    });

    test('uses received nickname when no local nickname exists', () {
      final origin = nameOrigin(receivedNickname: 'Remote');
      expect(origin.label, 'Received nickname');
      expect(
        origin.detail,
        'Announced by the peer. (Receipt time is not tracked.)',
      );
    });

    test('falls back to generated petname', () {
      final origin = nameOrigin();
      expect(origin.label, 'Generated petname');
      expect(
        origin.detail,
        'No nickname was known, so a petname was assigned locally.',
      );
    });
  });
}
