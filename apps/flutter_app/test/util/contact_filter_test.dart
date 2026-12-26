import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/util/contact_filter.dart';

import '../helpers/fake_node_api.dart';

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

    test(
      'mirrors Rust filter_contacts cases (id/name/device case-insensitive)',
      () {
        bool matches(
          String query,
          String id,
          String name,
          String peer,
          String dev,
        ) => contactFilterMatches(
          query: query,
          contactId: id,
          contactDisplayName: name,
          devicePeerIds: [peer],
          deviceDisplayNames: [dev],
        );

        expect(matches('ali', 'alice-id', 'Alice', 'peer-1', 'Laptop'), isTrue);
        expect(matches('PEER-2', 'bob-id', 'Bob', 'peer-2', 'Desk'), isTrue);
        expect(matches('desk', 'bob-id', 'Bob', 'peer-2', 'Desk'), isTrue);
        expect(matches('ali', 'bob-id', 'Bob', 'peer-2', 'Desk'), isFalse);
      },
    );

    test(
      'FakeNodeApi.filterContacts mirrors Rust cases (async NodeApi path)',
      () async {
        final api = FakeNodeApi();
        ContactFilterInput row(
          String id,
          String name,
          String peer,
          String dev,
        ) => ContactFilterInput(
          contactId: id,
          contactDisplayName: name,
          devicePeerIds: [peer],
          deviceDisplayNames: [dev],
        );
        final rows = [
          row('alice-id', 'Alice', 'peer-1', 'Laptop'),
          row('bob-id', 'Bob', 'peer-2', 'Desk'),
        ];

        final byName = await api.filterContacts(contacts: rows, query: 'ali');
        expect(byName.single.contactId, 'alice-id');

        final byPeer = await api.filterContacts(
          contacts: rows,
          query: 'PEER-2',
        );
        expect(byPeer.single.contactId, 'bob-id');

        final byDevice = await api.filterContacts(
          contacts: rows,
          query: 'desk',
        );
        expect(byDevice.single.contactId, 'bob-id');

        final empty = await api.filterContacts(contacts: rows, query: '   ');
        expect(empty.length, rows.length);
      },
    );

    test('FakeNodeApi.filterContactsSync mirrors Rust cases', () {
      final api = FakeNodeApi();
      const rows = [
        ContactFilterInput(
          contactId: 'alice-id',
          contactDisplayName: 'Alice',
          devicePeerIds: ['peer-1'],
          deviceDisplayNames: ['Laptop'],
        ),
        ContactFilterInput(
          contactId: 'bob-id',
          contactDisplayName: 'Bob',
          devicePeerIds: ['peer-2'],
          deviceDisplayNames: ['Desk'],
        ),
      ];

      expect(
        api.filterContactsSync(contacts: rows, query: 'desk')!.single.contactId,
        'bob-id',
      );
      expect(api.filterContactsSync(contacts: rows, query: '   '), rows);
      expect(api.filterContactsSync(contacts: rows, query: 'zzz'), isEmpty);
    });
  });
}
