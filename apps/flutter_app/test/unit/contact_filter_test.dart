import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/contact_filter.dart';

void main() {
  test('empty query matches', () {
    expect(
      contactFilterMatches(
        query: '   ',
        contactId: 'u1',
        contactDisplayName: 'Alice',
        devicePeerIds: const ['p1'],
        deviceDisplayNames: const ['Phone'],
      ),
      isTrue,
    );
  });

  test('matches contact id case-insensitively', () {
    expect(
      contactFilterMatches(
        query: 'USER',
        contactId: 'user-1',
        contactDisplayName: 'Alice',
        devicePeerIds: const [],
        deviceDisplayNames: const [],
      ),
      isTrue,
    );
  });

  test('matches contact display name', () {
    expect(
      contactFilterMatches(
        query: 'ali',
        contactId: 'u1',
        contactDisplayName: 'Alice',
        devicePeerIds: const [],
        deviceDisplayNames: const [],
      ),
      isTrue,
    );
  });

  test('matches device peer id', () {
    expect(
      contactFilterMatches(
        query: 'peer-b',
        contactId: 'u1',
        contactDisplayName: 'Alice',
        devicePeerIds: const ['peer-a', 'peer-b'],
        deviceDisplayNames: const ['Phone'],
      ),
      isTrue,
    );
  });

  test('matches device display name', () {
    expect(
      contactFilterMatches(
        query: 'lapt',
        contactId: 'u1',
        contactDisplayName: 'Alice',
        devicePeerIds: const ['p1'],
        deviceDisplayNames: const ['Phone', 'Laptop'],
      ),
      isTrue,
    );
  });

  test('non-matching query returns false', () {
    expect(
      contactFilterMatches(
        query: 'zzz',
        contactId: 'u1',
        contactDisplayName: 'Alice',
        devicePeerIds: const ['p1'],
        deviceDisplayNames: const ['Phone'],
      ),
      isFalse,
    );
  });
}
