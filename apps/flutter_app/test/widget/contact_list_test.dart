// Widget tests for the Contacts tab `ContactList` table.
//
// The real sort path calls the Rust-owned `sortContacts` API, which is not
// loaded in a `flutter test` harness. The widget therefore accepts an optional
// `sortOverride`. We use a deterministic fake that replicates the Rust
// comparator's documented behaviour (sort by column honouring `ascending`,
// always tie-breaking on `contact_id`) so the widget's header-click sorting
// interaction can be asserted end to end.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/screens/contact_list.dart';

import '../helpers/fake_node_api.dart';

MobileContactRow contact({
  required String id,
  String name = '',
  int dm = 0,
  int broadcast = 0,
  String lastSeen = '',
  String firstSeen = '',
  int deviceCount = 1,
  List<MobileContactDevice>? devices,
  bool? isUser,
}) => MobileContactRow(
  contactId: id,
  isUser: isUser ?? (devices ?? const []).length > 1,
  displayName: name.isEmpty ? id : name,
  deviceCount: BigInt.from(deviceCount),
  deviceRows:
      devices ??
      [
        MobileContactDevice(
          peerId: id,
          displayName: name.isEmpty ? id : name,
          firstSeen: firstSeen,
          lastSeen: lastSeen,
        ),
      ],
  firstSeen: firstSeen,
  lastSeen: lastSeen,
  dmCount: dm,
  broadcastSentToPeer: broadcast,
);

// Deterministic fake of the Rust `sortContacts` (mobile_api.rs). Mirrors the
// real comparator exactly: column `0`/unknown = lowercase display name, `1` DM
// count, `2` broadcast count, `3` last-seen, `4` first-seen (via strict
// `%Y-%m-%dT%H:%M:%S`-or-space parse with 0 on failure), each with an ascending
// `contact_id` tie-break. A descending sort reverses the WHOLE ordering — the
// tie-break included — matching Rust `ord.reverse()`.
int _parseSeenMs(String s) {
  final m = RegExp(
    r'^(\d{4})-(\d{2})-(\d{2})[T ](\d{2}):(\d{2}):(\d{2})$',
  ).firstMatch(s);
  if (m == null) return 0;
  final p = [for (var i = 1; i <= 6; i++) int.parse(m.group(i)!)];
  return DateTime.utc(
    p[0],
    p[1],
    p[2],
    p[3],
    p[4],
    p[5],
  ).millisecondsSinceEpoch;
}

List<ContactSortInput> _sortLikeRust(
  List<ContactSortInput> rows,
  int column,
  bool ascending,
) {
  int tie(ContactSortInput a, ContactSortInput b) =>
      a.contactId.compareTo(b.contactId);
  int cmp(ContactSortInput a, ContactSortInput b) {
    final v = switch (column) {
      1 => a.dmCount.compareTo(b.dmCount),
      2 => a.broadcastSentToPeer.compareTo(b.broadcastSentToPeer),
      3 => _parseSeenMs(a.lastSeen).compareTo(_parseSeenMs(b.lastSeen)),
      4 => _parseSeenMs(a.firstSeen).compareTo(_parseSeenMs(b.firstSeen)),
      _ => a.displayName.toLowerCase().compareTo(b.displayName.toLowerCase()),
    };
    final combined = v != 0 ? v : tie(a, b);
    return ascending ? combined : -combined;
  }

  final out = [...rows]..sort(cmp);
  return out;
}

Widget _app({
  required List<MobileContactRow> rows,
  SortContactsFn? sortOverride,
  void Function(MobileContactRow, MobileContactDevice)? onOpenInfo,
  void Function(MobileContactRow, MobileContactDevice)? onOpenDm,
  void Function(MobileContactDevice)? onLinkDevice,
  void Function(MobileContactDevice)? onCallDevice,
  Future<void> Function(MobileContactRow, String?)? onEditContactNickname,
  String? ownUserId,
  Set<String> blockedPeerIds = const <String>{},
}) => MaterialApp(
  home: Scaffold(
    body: ContactList(
      rows: rows,
      onOpenInfo: onOpenInfo ?? (_, _) {},
      onOpenDm: onOpenDm ?? (_, _) {},
      onLinkDevice: onLinkDevice,
      onCallDevice: onCallDevice,
      onEditContactNickname: onEditContactNickname,
      ownUserId: ownUserId,
      blockedPeerIds: blockedPeerIds,
      sortOverride: sortOverride,
    ),
  ),
);

// Read the display-name text per row in top-to-bottom order. `DataTable`
// renders cells as `TableCell`s (not `DataCell` elements), so we locate the name
// `Text`s by their data and sort by vertical screen position.
List<String?> _displayNames(WidgetTester tester) {
  final names = <String?>[];
  for (final name in const ['Alpha', 'Zulu', 'Same', 'Multi']) {
    if (find.text(name).evaluate().isNotEmpty) {
      names.add(name);
    }
  }
  // Reorder by the widget's y-position so we capture row order.
  names.sort((a, b) {
    final ay = tester.getTopLeft(find.text(a!)).dy;
    final by = tester.getTopLeft(find.text(b!)).dy;
    return ay.compareTo(by);
  });
  return names;
}

void main() {
  testWidgets(
    'Broadcast column shows sent-to-peer (broadcastSentToPeer) values',
    (tester) async {
      final rows = [
        contact(id: 'aaa', name: 'Alpha'),
        contact(id: 'bbb', name: 'Beta', broadcast: 5),
      ];
      await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
      await tester.pump();

      expect(find.text('Alpha'), findsOneWidget);
      expect(find.text('Beta'), findsOneWidget);
      // The Broadcast column reflects broadcastSentToPeer (5), not inbound.
      expect(find.text('5'), findsWidgets);
    },
  );

  testWidgets('shows Rust-owned section labels', (tester) async {
    final previousNodeApi = nodeApi;
    nodeApi = FakeNodeApi();
    addTearDown(() => nodeApi = previousNodeApi);
    final rows = [
      contact(id: 'u1', name: 'Alice', isUser: true, deviceCount: 1),
      contact(id: 'p1', name: 'Peer', isUser: false, deviceCount: 1),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();
    await tester.pump();

    expect(find.text('Friends (1)'), findsOneWidget);
    expect(find.text('Discovered peers (1)'), findsOneWidget);
  });

  testWidgets('clicking Name header sorts ascending then toggles descending', (
    tester,
  ) async {
    final rows = [
      contact(id: 'beta', name: 'Zulu'),
      contact(id: 'alpha', name: 'Alpha'),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    // Default column is Last Seen with `_ascending = false` (descending); both
    // contacts have empty last-seen, so the tie-break (contact_id, descending)
    // puts Zulu first.
    expect(_displayNames(tester), ['Zulu', 'Alpha']);

    // Click the Name header -> sorts ascending by display name (Alpha, Zulu).
    await tester.tap(find.text('Name'));
    await tester.pump();
    expect(_displayNames(tester), ['Alpha', 'Zulu']);

    // Click it again -> toggles descending (Zulu, Alpha).
    await tester.tap(find.text('Name'));
    await tester.pump();
    expect(_displayNames(tester), ['Zulu', 'Alpha']);
  });

  testWidgets(
    'equal names tie-break by contact_id and header click toggles order',
    (tester) async {
      // Record every sort invocation the widget makes, so we can assert both
      // the column/ascending wiring on header clicks and that contact_id
      // deterministically breaks ties among equal-name rows (mirroring Rust
      // `sortContacts`).
      final calls = <(int, bool, List<String>)>[];
      List<ContactSortInput> recordingSort(
        List<ContactSortInput> rows,
        int column,
        bool ascending,
      ) {
        final out = _sortLikeRust(rows, column, ascending);
        calls.add((column, ascending, [for (final r in out) r.contactId]));
        return out;
      }

      final rows = [
        contact(id: 'ccc', name: 'Same'),
        contact(id: 'aaa', name: 'Same'),
        contact(id: 'bbb', name: 'Same'),
      ];
      await tester.pumpWidget(_app(rows: rows, sortOverride: recordingSort));
      await tester.pump();

      // First click on Name sorts ascending (column 0, ascending true); all
      // names equal, so order is the contact_id tie-break: aaa, bbb, ccc.
      // (Records compare Lists by identity, so assert the tuple fields and the
      // list by elements.)
      await tester.tap(find.text('Name'));
      await tester.pump();
      expect(calls.last.$1, 0);
      expect(calls.last.$2, isTrue);
      expect(calls.last.$3, ['aaa', 'bbb', 'ccc']);

      // Second click toggles to descending (column 0, ascending false).
      await tester.tap(find.text('Name'));
      await tester.pump();
      expect(calls.last.$1, 0);
      expect(calls.last.$2, isFalse);
      // Descending reverses the WHOLE ordering (tie-break included), mirroring
      // Rust `ord.reverse()`: equal-name ties now sort contact_id descending.
      expect(calls.last.$3, ['ccc', 'bbb', 'aaa']);

      // All three same-named contacts still render (no rows dropped by sort).
      expect(find.text('Same'), findsNWidgets(3));
    },
  );

  testWidgets('Last-seen column sorts by parsed timestamp with 0-on-failure', (
    tester,
  ) async {
    final rows = [
      contact(id: 'zulu', name: 'Zulu', lastSeen: '2026-08-03 10:00:00'),
      contact(id: 'alpha', name: 'Alpha', lastSeen: '2026-08-01 10:00:00'),
      contact(id: 'same', name: 'Same', lastSeen: 'junk'),
    ];
    final calls = <(int, bool, List<String>)>[];
    List<ContactSortInput> recordingSort(
      List<ContactSortInput> rows,
      int column,
      bool ascending,
    ) {
      final out = _sortLikeRust(rows, column, ascending);
      calls.add((column, ascending, [for (final r in out) r.contactId]));
      return out;
    }

    await tester.pumpWidget(_app(rows: rows, sortOverride: recordingSort));
    await tester.pump();

    // Default state: Last Seen, descending. 2026-08-03 > 08-01 > 0 (junk).
    expect(calls.first.$3, ['zulu', 'alpha', 'same']);

    await tester.tap(find.text('Last Seen'));
    await tester.pump();
    expect(calls.last.$1, 3);
    expect(calls.last.$2, isTrue);
    expect(calls.last.$3, ['same', 'alpha', 'zulu']);

    await tester.tap(find.text('Last Seen'));
    await tester.pump();
    expect(calls.last.$1, 3);
    expect(calls.last.$2, isFalse);
    expect(calls.last.$3, ['zulu', 'alpha', 'same']);
  });

  testWidgets('seen timestamps render verbatim from Rust', (tester) async {
    final rows = [
      contact(
        id: 'alpha',
        name: 'Alpha',
        firstSeen: '2026-08-01 10:00:00',
        lastSeen: '2026-08-28 15:26:41',
      ),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    // Rust already formats these for display; Dart must not parse or reformat.
    expect(find.text('2026-08-28 15:26:41'), findsOneWidget);
    expect(find.text('2026-08-01 10:00:00'), findsOneWidget);
  });

  testWidgets('unrecognized seen strings are passed through untouched', (
    tester,
  ) async {
    final rows = [
      contact(
        id: 'alpha',
        name: 'Alpha',
        firstSeen: 'raw-first',
        lastSeen: '2026-08-28T15:26:41.123Z',
      ),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    expect(find.text('raw-first'), findsOneWidget);
    expect(find.text('2026-08-28T15:26:41.123Z'), findsOneWidget);
  });

  testWidgets('multi-device contact shows a device-count ×N suffix', (
    tester,
  ) async {
    final rows = [
      contact(id: 'multi', name: 'Multi', deviceCount: 3),
      contact(id: 'single', name: 'Solo'),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    expect(find.text('Multi \u00d73'), findsOneWidget);
    expect(find.text('Solo'), findsOneWidget);
  });

  testWidgets(
    'expanding a multi-device contact reveals device sub-rows with dashes; '
    'collapsing hides them again',
    (tester) async {
      final rows = [
        contact(
          id: 'multi',
          name: 'Multi',
          dm: 3,
          broadcast: 2,
          lastSeen: '2026-08-28 15:26:41',
          firstSeen: '2026-08-01 10:00:00',
          deviceCount: 2,
          devices: [
            MobileContactDevice(
              peerId: 'multi-laptop',
              displayName: 'Laptop',
              firstSeen: '2026-08-01 10:00:00',
              lastSeen: '2026-08-28 15:26:41',
            ),
            MobileContactDevice(
              peerId: 'multi-phone',
              displayName: 'Phone',
              firstSeen: '2026-08-02 10:00:00',
              lastSeen: '2026-08-28 15:26:42',
            ),
          ],
        ),
        contact(id: 'single', name: 'Solo'),
      ];
      await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
      await tester.pump();

      // Collapsed: the contact row keeps its counts and its ×N suffix; device
      // sub-rows are not rendered at all.
      expect(find.text('Multi \u00d72'), findsOneWidget);
      expect(find.text('Laptop'), findsNothing);
      expect(find.text('Phone'), findsNothing);
      expect(find.text('3'), findsOneWidget);
      expect(find.text('2'), findsOneWidget);

      // Expand via the chevron button.
      await tester.tap(find.byKey(const Key('expand-multi')));
      await tester.pump();
      expect(find.text('Laptop'), findsOneWidget);
      expect(find.text('Phone'), findsOneWidget);
      // Per-device DM/broadcast stats aren't aggregated: both device rows show
      // the dash placeholder in both stat columns (2 × 2).
      expect(find.text('\u2013'), findsNWidgets(4));
      // Device rows render their own seen times.
      expect(find.text('2026-08-28 15:26:42'), findsOneWidget);

      // Collapse again removes the sub-rows.
      await tester.tap(find.byKey(const Key('expand-multi')));
      await tester.pump();
      expect(find.text('Laptop'), findsNothing);
      expect(find.text('Phone'), findsNothing);
    },
  );

  testWidgets('contact-row actions act on the best device; device-row actions '
      'act on the exact device', (tester) async {
    final rows = [
      contact(
        id: 'multi',
        name: 'Multi',
        deviceCount: 2,
        devices: [
          MobileContactDevice(
            peerId: 'multi-laptop',
            displayName: 'Laptop',
            firstSeen: '',
            lastSeen: '',
          ),
          MobileContactDevice(
            peerId: 'multi-phone',
            displayName: 'Phone',
            firstSeen: '',
            lastSeen: '',
          ),
        ],
      ),
    ];
    final openedInfo = <String>[];
    final openedDm = <String>[];
    final openedLink = <String>[];
    final openedCall = <String>[];
    await tester.pumpWidget(
      _app(
        rows: rows,
        sortOverride: _sortLikeRust,
        onOpenInfo: (c, d) => openedInfo.add(d.peerId),
        onOpenDm: (c, d) => openedDm.add(d.peerId),
        onLinkDevice: (d) => openedLink.add(d.peerId),
        onCallDevice: (d) => openedCall.add(d.peerId),
      ),
    );
    await tester.pump();

    // Expand via the chevron (visible at the left edge before we scroll the
    // horizontal table over to reach the action buttons).
    await tester.tap(find.byKey(const Key('expand-multi')));
    await tester.pump();

    // Contact-row buttons resolve to the best device (deviceRows.first).
    await tester.ensureVisible(find.byKey(const Key('info-multi.best')));
    await tester.tap(find.byKey(const Key('info-multi.best')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('dm-multi.best')));
    await tester.pump();
    expect(openedInfo, ['multi-laptop']);
    expect(openedDm, ['multi-laptop']);

    // The Phone sub-row's buttons act on that exact device.
    await tester.ensureVisible(find.byKey(const Key('info-multi-phone')));
    await tester.tap(find.byKey(const Key('info-multi-phone')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('dm-multi-phone')));
    await tester.pump();
    expect(openedInfo, ['multi-laptop', 'multi-phone']);
    expect(openedDm, ['multi-laptop', 'multi-phone']);

    // The link action is device-scoped the same way: the contact row targets
    // the best device, the Phone sub-row targets the exact device.
    await tester.ensureVisible(find.byKey(const Key('link-multi.best')));
    await tester.tap(find.byKey(const Key('link-multi.best')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('link-multi-phone')));
    await tester.pump();
    expect(openedLink, ['multi-laptop', 'multi-phone']);

    // The call action is device-scoped identically to info/dm/link.
    await tester.ensureVisible(find.byKey(const Key('call-multi.best')));
    await tester.tap(find.byKey(const Key('call-multi.best')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('call-multi-phone')));
    await tester.pump();
    expect(openedCall, ['multi-laptop', 'multi-phone']);
  });

  testWidgets('no link button renders without onLinkDevice', (tester) async {
    await tester.pumpWidget(
      _app(
        rows: [contact(id: 'solo', name: 'Solo')],
        sortOverride: _sortLikeRust,
      ),
    );
    await tester.pump();
    expect(find.byKey(const Key('link-solo')), findsNothing);
  });

  testWidgets('no call button renders without onCallDevice', (tester) async {
    await tester.pumpWidget(
      _app(
        rows: [contact(id: 'solo', name: 'Solo')],
        sortOverride: _sortLikeRust,
      ),
    );
    await tester.pump();
    expect(find.byKey(const Key('call-solo')), findsNothing);
  });

  // ── Owner-side contact nickname ──────────────────────────────────────────

  List<MobileContactRow> nicknameRows() => [
    contact(
      id: 'user',
      name: 'Alice',
      isUser: true,
      deviceCount: 2,
      devices: [
        MobileContactDevice(
          peerId: 'user-laptop',
          displayName: 'Laptop',
          firstSeen: '',
          lastSeen: '',
        ),
        MobileContactDevice(
          peerId: 'user-phone',
          displayName: 'Phone',
          firstSeen: '',
          lastSeen: '',
        ),
      ],
    ),
    contact(id: 'device', name: 'Solo', isUser: false),
  ];

  testWidgets(
    'nickname button renders only for user contacts with a callback',
    (tester) async {
      Future<void> onEdit(MobileContactRow c, String? n) async {}
      await tester.pumpWidget(
        _app(
          rows: nicknameRows(),
          sortOverride: _sortLikeRust,
          onEditContactNickname: onEdit,
        ),
      );
      await tester.pump();

      expect(
        find.byKey(const Key('edit-contact-nickname-user')),
        findsOneWidget,
      );
      expect(
        find.byKey(const Key('edit-contact-nickname-device')),
        findsNothing,
      );

      // Device sub-rows don't add more nickname buttons: the override is on the
      // contact (user), not on any one device.
      await tester.tap(find.byKey(const Key('expand-user')));
      await tester.pump();
      expect(
        find.byKey(const Key('edit-contact-nickname-user')),
        findsOneWidget,
      );

      // Without the injected callback, no nickname action is rendered at all.
      await tester.pumpWidget(
        _app(rows: nicknameRows(), sortOverride: _sortLikeRust),
      );
      await tester.pump();
      expect(find.byKey(const Key('edit-contact-nickname-user')), findsNothing);
    },
  );

  testWidgets('a single-device user contact still gets the nickname action', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        rows: [contact(id: 'solo-user', name: 'Solo User', isUser: true)],
        sortOverride: _sortLikeRust,
        onEditContactNickname: (c, n) async {},
      ),
    );
    await tester.pump();

    expect(
      find.byKey(const Key('edit-contact-nickname-solo-user')),
      findsOneWidget,
    );
  });

  testWidgets('the nickname action skips this install\'s own user row', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        rows: [
          contact(id: 'me', name: 'Own User', isUser: true),
          contact(id: 'alice', name: 'Alice', isUser: true),
        ],
        sortOverride: _sortLikeRust,
        onEditContactNickname: (c, n) async {},
        ownUserId: 'me',
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('edit-contact-nickname-me')), findsNothing);
    expect(
      find.byKey(const Key('edit-contact-nickname-alice')),
      findsOneWidget,
    );
  });

  testWidgets('tapping the nickname action opens the dialog', (tester) async {
    final writes = <(String, String?)>[];
    await tester.pumpWidget(
      _app(
        rows: nicknameRows(),
        sortOverride: _sortLikeRust,
        onEditContactNickname: (c, n) async => writes.add((c.contactId, n)),
      ),
    );
    await tester.pump();
    await tester.ensureVisible(
      find.byKey(const Key('edit-contact-nickname-user')),
    );
    await tester.tap(find.byKey(const Key('edit-contact-nickname-user')));
    await tester.pumpAndSettle();

    expect(find.text('Set contact nickname'), findsOneWidget);
    expect(find.byKey(const Key('contact-nickname-field')), findsOneWidget);
    expect(find.byKey(const Key('contact-nickname-save')), findsOneWidget);
    expect(find.byKey(const Key('contact-nickname-clear')), findsOneWidget);
    expect(find.byKey(const Key('contact-nickname-cancel')), findsOneWidget);
    expect(writes, isEmpty);
  });

  testWidgets('Save writes trimmed text and closes the dialog', (tester) async {
    final writes = <(String, String?)>[];
    await tester.pumpWidget(
      _app(
        rows: nicknameRows(),
        sortOverride: _sortLikeRust,
        onEditContactNickname: (c, n) async => writes.add((c.contactId, n)),
      ),
    );
    await tester.pump();
    await tester.ensureVisible(
      find.byKey(const Key('edit-contact-nickname-user')),
    );
    await tester.tap(find.byKey(const Key('edit-contact-nickname-user')));
    await tester.pumpAndSettle();

    await tester.enterText(
      find.byKey(const Key('contact-nickname-field')),
      '  Bob-1  ',
    );
    await tester.tap(find.byKey(const Key('contact-nickname-save')));
    await tester.pumpAndSettle();

    expect(writes, [('user', 'Bob-1')]);
    expect(find.text('Set contact nickname'), findsNothing);
  });

  testWidgets('empty Save and Clear both write null', (tester) async {
    for (final action in ['save', 'clear']) {
      final writes = <(String, String?)>[];
      await tester.pumpWidget(
        _app(
          rows: nicknameRows(),
          sortOverride: _sortLikeRust,
          onEditContactNickname: (c, n) async => writes.add((c.contactId, n)),
        ),
      );
      await tester.pump();
      await tester.ensureVisible(
        find.byKey(const Key('edit-contact-nickname-user')),
      );
      await tester.tap(find.byKey(const Key('edit-contact-nickname-user')));
      await tester.pumpAndSettle();

      if (action == 'save') {
        await tester.enterText(
          find.byKey(const Key('contact-nickname-field')),
          '   ',
        );
      } else {
        // Clear ignores whatever was typed and asks Rust to remove the override.
        await tester.enterText(
          find.byKey(const Key('contact-nickname-field')),
          'Bob',
        );
      }
      await tester.tap(find.byKey(Key('contact-nickname-$action')));
      await tester.pumpAndSettle();

      expect(writes, [('user', null)]);
      expect(find.text('Set contact nickname'), findsNothing);
    }
  });

  testWidgets('Cancel closes the dialog without writing', (tester) async {
    final writes = <(String, String?)>[];
    await tester.pumpWidget(
      _app(
        rows: nicknameRows(),
        sortOverride: _sortLikeRust,
        onEditContactNickname: (c, n) async => writes.add((c.contactId, n)),
      ),
    );
    await tester.pump();
    await tester.ensureVisible(
      find.byKey(const Key('edit-contact-nickname-user')),
    );
    await tester.tap(find.byKey(const Key('edit-contact-nickname-user')));
    await tester.pumpAndSettle();

    await tester.enterText(
      find.byKey(const Key('contact-nickname-field')),
      'Bob',
    );
    await tester.tap(find.byKey(const Key('contact-nickname-cancel')));
    await tester.pumpAndSettle();

    expect(writes, isEmpty);
    expect(find.text('Set contact nickname'), findsNothing);
  });

  testWidgets(
    'a rejected nickname surfaces an error and keeps the dialog open',
    (tester) async {
      await tester.pumpWidget(
        _app(
          rows: nicknameRows(),
          sortOverride: _sortLikeRust,
          onEditContactNickname: (c, n) async =>
              throw Exception('bad nickname'),
        ),
      );
      await tester.pump();
      await tester.ensureVisible(
        find.byKey(const Key('edit-contact-nickname-user')),
      );
      await tester.tap(find.byKey(const Key('edit-contact-nickname-user')));
      await tester.pumpAndSettle();

      await tester.enterText(
        find.byKey(const Key('contact-nickname-field')),
        'Bob',
      );
      await tester.tap(find.byKey(const Key('contact-nickname-save')));
      await tester.pumpAndSettle();

      expect(find.text('Set contact nickname'), findsOneWidget);
      expect(
        find.text('Invalid nickname: Exception: bad nickname'),
        findsOneWidget,
      );
      // The rejected text stays in the field for correction.
      final field = tester.widget<TextField>(
        find.byKey(const Key('contact-nickname-field')),
      );
      expect(field.controller?.text, 'Bob');
    },
  );

  // ── Search affordance ───────────────────────────────────────────────────

  testWidgets('search filters by display name and restores on clear', (
    tester,
  ) async {
    final rows = [
      contact(id: 'aaa', name: 'Alpha'),
      contact(id: 'bbb', name: 'Beta'),
      contact(id: 'ccc', name: 'Gamma'),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    expect(find.text('Contacts (3)'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('contacts-search')), 'be');
    await tester.pump();
    await tester.pump();

    expect(find.text('Beta'), findsOneWidget);
    expect(find.text('Alpha'), findsNothing);
    expect(find.text('Gamma'), findsNothing);
    // The header shows the filtered/total count.
    expect(find.text('Contacts (1/3)'), findsOneWidget);

    // The clear button restores the full list.
    await tester.tap(find.byKey(const Key('contacts-search-clear')));
    await tester.pump();
    await tester.pump();
    expect(find.text('Alpha'), findsOneWidget);
    expect(find.text('Beta'), findsOneWidget);
    expect(find.text('Gamma'), findsOneWidget);
    expect(find.text('Contacts (3)'), findsOneWidget);
  });

  testWidgets('search keeps friend/discovered section split', (tester) async {
    final rows = [
      contact(id: 'friend-1', name: 'Alice', isUser: true),
      contact(id: 'disc-1', name: 'Bob', isUser: false),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    await tester.enterText(find.byKey(const Key('contacts-search')), 'bob');
    await tester.pump();
    await tester.pump();

    expect(find.text('Contacts (1/2)'), findsOneWidget);
    expect(find.text('Friends (0)'), findsOneWidget);
    expect(find.text('No friends yet.'), findsOneWidget);
    expect(find.text('Discovered peers (1)'), findsOneWidget);
    expect(find.text('Bob'), findsOneWidget);
    expect(find.text('Alice'), findsNothing);
  });

  testWidgets('search matches contact id and device name, case-insensitively', (
    tester,
  ) async {
    final rows = [
      contact(
        id: 'multi',
        name: 'Multi',
        deviceCount: 2,
        devices: [
          MobileContactDevice(
            peerId: 'multi-laptop',
            displayName: 'Laptop',
            firstSeen: '',
            lastSeen: '',
          ),
          MobileContactDevice(
            peerId: 'multi-phone',
            displayName: 'Phone',
            firstSeen: '',
            lastSeen: '',
          ),
        ],
      ),
      contact(id: 'solo', name: 'Solo'),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    // A device-name hit keeps the owning contact row.
    await tester.enterText(find.byKey(const Key('contacts-search')), 'PHONE');
    await tester.pump();
    await tester.pump();
    expect(find.text('Multi \u00d72'), findsOneWidget);
    expect(find.text('Solo'), findsNothing);

    // A contact-id hit does the same.
    await tester.enterText(find.byKey(const Key('contacts-search')), 'solo');
    await tester.pump();
    await tester.pump();
    expect(find.text('Solo'), findsOneWidget);
    expect(find.text('Multi \u00d72'), findsNothing);
  });

  testWidgets(
    'search filters before the Rust sort (no rows invented or lost)',
    (tester) async {
      // Record what the widget hands to the Rust sort: it must be exactly the
      // filtered subset, so the sort never sees (or returns) a hidden contact.
      final seen = <List<String>>[];
      List<ContactSortInput> recordingSort(
        List<ContactSortInput> rows,
        int column,
        bool ascending,
      ) {
        seen.add([for (final r in rows) r.contactId]);
        return _sortLikeRust(rows, column, ascending);
      }

      final rows = [
        contact(id: 'alpha', name: 'Alpha'),
        contact(id: 'beta', name: 'Beta'),
      ];
      await tester.pumpWidget(_app(rows: rows, sortOverride: recordingSort));
      await tester.pump();
      expect(seen.last, ['alpha', 'beta']);

      await tester.enterText(find.byKey(const Key('contacts-search')), 'alpha');
      await tester.pump();
      await tester.pump();
      expect(seen.last, ['alpha']);
    },
  );

  testWidgets('no-match search shows an empty hint and keeps the total', (
    tester,
  ) async {
    final rows = [contact(id: 'alpha', name: 'Alpha')];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    await tester.enterText(find.byKey(const Key('contacts-search')), 'zzz');
    await tester.pump();
    await tester.pump();

    expect(find.text('No contacts match.'), findsOneWidget);
    expect(find.text('Contacts (0/1)'), findsOneWidget);
  });

  testWidgets('search clear button restores the full list', (tester) async {
    final rows = [
      contact(id: 'alpha', name: 'Alpha', lastSeen: '2026-01-01 00:00:00'),
      contact(id: 'beta', name: 'Beta', lastSeen: '2026-01-02 00:00:00'),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    await tester.enterText(find.byKey(const Key('contacts-search')), 'alpha');
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 50));

    expect(find.text('Alpha'), findsWidgets);
    expect(find.text('Beta'), findsNothing);

    await tester.tap(find.byKey(const Key('contacts-search-clear')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 50));

    expect(find.text('Alpha'), findsWidgets);
    expect(find.text('Beta'), findsWidgets);
  });

  testWidgets('search uses nodeApi.filterContacts when available', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    final previous = nodeApi;
    nodeApi = fake;
    addTearDown(() {
      nodeApi = previous;
    });

    final rows = [
      contact(id: 'aaa', name: 'Alpha'),
      contact(id: 'bbb', name: 'Beta'),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    await tester.enterText(find.byKey(const Key('contacts-search')), 'be');
    await tester.pump();
    await tester.pump();

    expect(find.text('Beta'), findsOneWidget);
    expect(find.text('Alpha'), findsNothing);
    expect(fake.calls.where((c) => c.method == 'filterContacts').length, 1);
  });

  _muteMarkerTests();
}

// ── Muted markers (US-054) ─────────────────────────────────────────────

List<MobileContactRow> _muteRows() => [
  contact(
    id: 'multi',
    name: 'Multi',
    deviceCount: 2,
    devices: [
      MobileContactDevice(
        peerId: 'multi-laptop',
        displayName: 'Laptop',
        firstSeen: '',
        lastSeen: '',
      ),
      MobileContactDevice(
        peerId: 'multi-phone',
        displayName: 'Phone',
        firstSeen: '',
        lastSeen: '',
      ),
    ],
  ),
];

void _muteMarkerTests() {
  testWidgets('a fully muted contact marks the contact row only', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        rows: _muteRows(),
        sortOverride: _sortLikeRust,
        blockedPeerIds: {'multi-laptop', 'multi-phone'},
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('muted-contact-multi')), findsOneWidget);
    // Device sub-rows aren't expanded, so no device marker is on screen.
    expect(find.byKey(const Key('muted-multi-laptop')), findsNothing);
    // Muted contacts stay listed.
    expect(find.text('Multi \u00d72'), findsOneWidget);
  });

  testWidgets('a partially muted contact marks only the blocked device row', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        rows: _muteRows(),
        sortOverride: _sortLikeRust,
        blockedPeerIds: {'multi-phone'},
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('muted-contact-multi')), findsNothing);
    await tester.tap(find.byKey(const Key('expand-multi')));
    await tester.pump();

    expect(find.byKey(const Key('muted-multi-phone')), findsOneWidget);
    expect(find.byKey(const Key('muted-multi-laptop')), findsNothing);
  });

  testWidgets('an unmuted roster renders no markers', (tester) async {
    await tester.pumpWidget(
      _app(rows: _muteRows(), sortOverride: _sortLikeRust),
    );
    await tester.pump();
    expect(find.byIcon(Icons.block), findsNothing);
  });

  testWidgets('shows Friends, Friend requests, and Discovered sections', (
    tester,
  ) async {
    final rows = [
      contact(id: 'friend-1', name: 'Alice', isUser: true),
      contact(id: 'disc-1', name: 'Bob', isUser: false),
    ];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    expect(find.text('Friends (1)'), findsOneWidget);
    expect(find.text('Friend requests (0)'), findsOneWidget);
    expect(find.text('Discovered peers (1)'), findsOneWidget);
    expect(find.text('Alice'), findsOneWidget);
    expect(find.text('Bob'), findsOneWidget);
  });

  testWidgets('shows empty-state labels for empty sections', (tester) async {
    final rows = [contact(id: 'friend-1', name: 'Alice', isUser: true)];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    expect(find.text('No pending friend requests.'), findsOneWidget);
    expect(find.text('No discovered peers.'), findsOneWidget);
  });

  testWidgets('tapping discovered peer DM in sectioned list opens that peer', (
    tester,
  ) async {
    final rows = [
      contact(id: 'friend-1', name: 'Alice', isUser: true),
      contact(id: 'disc-1', name: 'Bob', isUser: false),
    ];
    final openedDm = <String>[];
    await tester.pumpWidget(
      _app(
        rows: rows,
        sortOverride: _sortLikeRust,
        onOpenDm: (_, d) => openedDm.add(d.peerId),
      ),
    );
    await tester.pump();

    await tester.ensureVisible(find.byKey(const Key('dm-disc-1.best')));
    await tester.tap(find.byKey(const Key('dm-disc-1.best')));
    await tester.pump();

    expect(openedDm, ['disc-1']);
  });

  testWidgets('shows no friends placeholder when only discovered peers exist', (
    tester,
  ) async {
    final rows = [contact(id: 'disc-1', name: 'Bob', isUser: false)];
    await tester.pumpWidget(_app(rows: rows, sortOverride: _sortLikeRust));
    await tester.pump();

    expect(find.text('No friends yet.'), findsOneWidget);
    expect(find.text('Discovered peers (1)'), findsOneWidget);
    expect(find.text('Bob'), findsOneWidget);
  });

  testWidgets('shows global empty state when roster is empty', (tester) async {
    await tester.pumpWidget(_app(rows: const [], sortOverride: _sortLikeRust));
    await tester.pump();

    expect(find.text('No contacts yet.'), findsOneWidget);
  });

  testWidgets('shows Rust-provided empty contacts placeholder', (tester) async {
    final previous = nodeApi;
    final fake = FakeNodeApi();
    fake.contactsEmptyPlaceholderOverride = ({required bool searchActive}) =>
        Future.value(searchActive ? 'No match here' : 'No people here yet');
    fake.contactsEmptyPlaceholderSyncOverride =
        ({required bool searchActive}) =>
            searchActive ? 'No match here' : 'No people here yet';
    nodeApi = fake;
    addTearDown(() {
      nodeApi = previous;
    });

    await tester.pumpWidget(_app(rows: const [], sortOverride: _sortLikeRust));
    await tester.pump();
    await tester.pump();

    expect(find.text('No people here yet'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('contacts-search')), 'zzzz');
    await tester.pump();
    await tester.pump();

    expect(find.text('No match here'), findsOneWidget);
  });
}
