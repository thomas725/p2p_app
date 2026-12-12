import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/contact_filter.dart';

void main() {
  group('contactFilterMatches', () {
    test('empty query matches', () {
      expect(
        contactFilterMatches(
          query: '   ',
          contactId: 'id',
          contactDisplayName: 'Name',
          devicePeerIds: const [],
          deviceDisplayNames: const [],
        ),
        isTrue,
      );
    });

    test('matches contact id case-insensitively', () {
      expect(
        contactFilterMatches(
          query: 'ABC',
          contactId: 'xxABCyy',
          contactDisplayName: 'Name',
          devicePeerIds: const [],
          deviceDisplayNames: const [],
        ),
        isTrue,
      );
    });

    test('matches display name', () {
      expect(
        contactFilterMatches(
          query: 'ali',
          contactId: 'id',
          contactDisplayName: 'Alice',
          devicePeerIds: const [],
          deviceDisplayNames: const [],
        ),
        isTrue,
      );
    });

    test('matches device peer id and device name', () {
      expect(
        contactFilterMatches(
          query: 'peer-42',
          contactId: 'id',
          contactDisplayName: 'Name',
          devicePeerIds: const ['peer-42'],
          deviceDisplayNames: const ['Laptop'],
        ),
        isTrue,
      );
      expect(
        contactFilterMatches(
          query: 'lap',
          contactId: 'id',
          contactDisplayName: 'Name',
          devicePeerIds: const ['peer-42'],
          deviceDisplayNames: const ['Laptop'],
        ),
        isTrue,
      );
    });

    test('returns false when nothing matches', () {
      expect(
        contactFilterMatches(
          query: 'zzz',
          contactId: 'id',
          contactDisplayName: 'Alice',
          devicePeerIds: const ['peer-1'],
          deviceDisplayNames: const ['Laptop'],
        ),
        isFalse,
      );
    });
  });
}
