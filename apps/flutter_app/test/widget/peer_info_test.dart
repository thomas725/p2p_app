// Widget tests for the peer-info page's call, local-nickname and message-stats
// affordances. The screen never touches the node itself: calling goes through
// `onCall`, nickname edits through `onEditLocalNickname` and the stats come
// from the supplied contact row, so all can be exercised without a loaded Rust
// library.

import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/net_diag/quality.dart'
    show PeerQuality;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/screens/peer_info.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

PeerQuality quality({
  String peerId = 'peer-abc',
  double? rttMs = 12,
  int pingSuccesses = 12,
  int pingFailures = 0,
  double pingLoss = 0,
  String rttLabel = '12 ms',
  String lossLabel = '0% (0/12)',
}) => PeerQuality(
  peerId: peerId,
  rttMs: rttMs,
  pingSuccesses: pingSuccesses,
  pingFailures: pingFailures,
  pingLoss: pingLoss,
  rttLabel: rttLabel,
  lossLabel: lossLabel,
);

MobilePeerRecord peer({
  String id = 'peer-abc',
  String? localNickname,
  String? nickname,
  String firstSeen = '',
  String lastSeen = '',
}) => MobilePeerRecord(
  peerId: id,
  firstSeen: firstSeen,
  lastSeen: lastSeen,
  displayName: localNickname ?? nickname ?? 'Alice',
  localNickname: localNickname,
  nickname: nickname,
);

/// The contact row that owns the peer's device, carrying the aggregate stats
/// the Contacts tab shows (and the Peer Info page mirrors).
MobileContactRow contact({int dm = 3, int broadcast = 7}) => MobileContactRow(
  contactId: 'peer-abc',
  isUser: false,
  displayName: 'Alice',
  deviceCount: BigInt.one,
  deviceRows: [
    MobileContactDevice(
      peerId: 'peer-abc',
      displayName: 'Alice',
      firstSeen: '',
      lastSeen: '',
    ),
  ],
  firstSeen: '',
  lastSeen: '',
  dmCount: dm,
  broadcastSentToPeer: broadcast,
);

void main() {
  testWidgets('call button renders and invokes onCall with the peer', (
    tester,
  ) async {
    MobilePeerRecord? called;
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          onCall: (p) => called = p,
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('call-peer-info')));
    expect(called?.peerId, 'peer-abc');
  });

  testWidgets('no call button renders without onCall', (tester) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    expect(find.byKey(const Key('call-peer-info')), findsNothing);
  });

  testWidgets('link-device button renders and invokes onLinkDevice', (
    tester,
  ) async {
    MobilePeerRecord? linked;
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          onLinkDevice: (p) => linked = p,
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('link-device-peer-info')));
    expect(linked?.peerId, 'peer-abc');
  });

  testWidgets('no link-device button renders without onLinkDevice', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    expect(find.byKey(const Key('link-device-peer-info')), findsNothing);
  });

  testWidgets('no edit button renders without onEditLocalNickname', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    expect(find.byKey(const Key('edit-nickname-peer-info')), findsNothing);
  });

  testWidgets('shows generated petname origin when no nickname is known', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    expect(find.text('Generated petname'), findsOneWidget);
    expect(
      find.text('No nickname was known, so a petname was assigned locally.'),
      findsOneWidget,
    );
  });

  testWidgets('shows received nickname origin when peer announced a name', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(nickname: 'RemoteAlice'),
          serviceRunning: true,
        ),
      ),
    );
    expect(find.text('Received nickname'), findsNWidgets(2));
    expect(
      find.text('Announced by the peer. (Receipt time is not tracked.)'),
      findsOneWidget,
    );
  });

  testWidgets('uses injected nameOriginResolver (Rust-backed seam)', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          nameOriginResolver:
              ({String? localNickname, String? receivedNickname}) =>
                  const NameOrigin(label: 'Rust origin', detail: 'From Rust.'),
        ),
      ),
    );
    expect(find.text('Rust origin'), findsOneWidget);
    expect(find.text('From Rust.'), findsOneWidget);
  });

  testWidgets('editing the local nickname persists and updates the page', (
    tester,
  ) async {
    final saved = <(String, String)>[];
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          onEditLocalNickname: (p, name) async {
            saved.add((p.peerId, name));
            return null;
          },
        ),
      ),
    );

    await tester.tap(find.byKey(const Key('edit-nickname-peer-info')));
    await tester.pumpAndSettle();
    expect(find.text('Set local nickname'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'bob');
    await tester.tap(find.widgetWithText(FilledButton, 'Save'));
    await tester.pumpAndSettle();

    expect(saved.single, ('peer-abc', 'bob'));
    // The page reflects the edit without being reopened: title + display name.
    expect(find.text('Local nickname set to "bob".'), findsOneWidget);
    expect(find.text('bob'), findsWidgets);
    // Origin card title + the nickname info row both now say "Local nickname".
    expect(find.text('Local nickname'), findsNWidgets(2));
  });

  testWidgets('a rejected nickname keeps the dialog open with an error', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          onEditLocalNickname: (_, _) async => throw Exception('bad!'),
        ),
      ),
    );

    await tester.tap(find.byKey(const Key('edit-nickname-peer-info')));
    await tester.pumpAndSettle();
    // Prefilled with the current (empty) local nickname.
    await tester.enterText(find.byType(TextField), 'bad!');
    await tester.tap(find.widgetWithText(FilledButton, 'Save'));
    await tester.pumpAndSettle();

    // The error is inline (dialog stays open) so the user can correct it.
    expect(find.text('Invalid nickname: Exception: bad!'), findsOneWidget);
    expect(find.text('Set local nickname'), findsOneWidget);
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller?.text, 'bad!');
    // Nothing was applied to the page title.
    expect(find.text('Alice'), findsWidgets);
  });

  testWidgets('renders the contact stats rows when a contact is supplied', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          contact: contact(),
        ),
      ),
    );
    expect(find.text('Direct messages'), findsOneWidget);
    expect(find.text('3'), findsOneWidget);
    expect(find.text('Broadcasts sent'), findsOneWidget);
    expect(find.text('7'), findsOneWidget);
  });

  testWidgets('renders no stats rows without a contact', (tester) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    expect(find.text('Direct messages'), findsNothing);
    expect(find.text('Broadcasts sent'), findsNothing);
  });

  testWidgets('live roster rows update an open peer info page', (tester) async {
    final peerRows = ValueNotifier<List<MobilePeerRecord>>([
      peer(firstSeen: 'stale first', lastSeen: 'stale last'),
    ]);
    final contactRows = ValueNotifier<List<MobileContactRow>>([
      contact(dm: 1, broadcast: 2),
    ]);
    addTearDown(() {
      peerRows.dispose();
      contactRows.dispose();
    });

    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          peerRows: peerRows,
          contactRows: contactRows,
        ),
      ),
    );
    expect(find.text('stale first'), findsOneWidget);
    expect(find.text('1'), findsOneWidget);

    peerRows.value = [
      peer(
        localNickname: 'Renamed',
        firstSeen: 'fresh first',
        lastSeen: 'fresh last',
      ),
    ];
    contactRows.value = [contact(dm: 4, broadcast: 5)];
    await tester.pump();

    expect(find.text('Renamed'), findsWidgets);
    expect(find.text('fresh first'), findsOneWidget);
    expect(find.text('fresh last'), findsOneWidget);
    expect(find.text('4'), findsOneWidget);
    expect(find.text('5'), findsOneWidget);
    expect(find.text('stale first'), findsNothing);
  });

  testWidgets('seen timestamps render verbatim from Rust', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(
            firstSeen: '2026-11-20 10:00:00',
            lastSeen: '2026-11-21 09:00:00',
          ),
          serviceRunning: true,
        ),
      ),
    );
    expect(find.text('First seen'), findsOneWidget);
    expect(find.text('2026-11-20 10:00:00'), findsOneWidget);
    expect(find.text('Last seen'), findsOneWidget);
    expect(find.text('2026-11-21 09:00:00'), findsOneWidget);
  });

  testWidgets('unrecognized seen strings are passed through untouched', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(
            firstSeen: 'raw-first',
            lastSeen: '2026-11-21T09:00:00.123Z',
          ),
          serviceRunning: true,
        ),
      ),
    );
    expect(find.text('raw-first'), findsOneWidget);
    expect(find.text('2026-11-21T09:00:00.123Z'), findsOneWidget);
  });

  testWidgets('renders the connection-quality card with Rust labels', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          loadQuality: (peerId) async => PeerQuality(
            peerId: peerId,
            rttMs: 12,
            pingSuccesses: 12,
            pingFailures: 0,
            pingLoss: 0,
            rttLabel: '12 ms',
            lossLabel: '0% (0/12)',
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Connection quality'), findsOneWidget);
    expect(find.text('12 ms'), findsOneWidget);
    expect(find.text('0% (0/12)'), findsOneWidget);
  });

  testWidgets('connection-quality card refreshes while the page is open', (
    tester,
  ) async {
    final samples = [
      quality(),
      quality(
        rttMs: 42,
        pingSuccesses: 8,
        pingFailures: 2,
        pingLoss: 0.2,
        rttLabel: '42 ms',
        lossLabel: '20% (2/10)',
      ),
    ];
    var calls = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          loadQuality: (peerId) async {
            expect(peerId, 'peer-abc');
            final index = calls < samples.length ? calls : samples.length - 1;
            calls += 1;
            return samples[index];
          },
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(calls, 1);
    expect(find.text('12 ms'), findsOneWidget);

    await tester.pump(const Duration(seconds: 5));
    await tester.pumpAndSettle();
    expect(calls, 2);
    expect(find.text('42 ms'), findsOneWidget);
    expect(find.text('20% (2/10)'), findsOneWidget);
    expect(find.text('12 ms'), findsNothing);

    // Removing the route disposes the timer; later ticks cannot call Rust.
    await tester.pumpWidget(const SizedBox.shrink());
    final callsAtDispose = calls;
    await tester.pump(const Duration(seconds: 5));
    expect(calls, callsAtDispose);
  });

  testWidgets('a quality result arriving after dispose is ignored', (
    tester,
  ) async {
    final pending = Completer<PeerQuality>();
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          loadQuality: (_) => pending.future,
        ),
      ),
    );
    await tester.pump();
    await tester.pumpWidget(const SizedBox.shrink());
    pending.complete(quality());
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
  });

  testWidgets('renders no connection-quality card without loadQuality', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    expect(find.text('Connection quality'), findsNothing);
  });

  testWidgets('renders no block affordance without block callbacks', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('block-peer-info')), findsNothing);
    expect(find.text('Blocked'), findsNothing);
  });

  testWidgets('shows the blocked state and toggles it', (tester) async {
    final calls = <(String, String)>[];
    var blocked = false;
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          loadBlocked: (peerId) async {
            calls.add(('load', peerId));
            return blocked;
          },
          toggleBlock: (peerId) async {
            calls.add(('toggle', peerId));
            blocked = !blocked;
            return blocked;
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(calls.single, ('load', 'peer-abc'));
    expect(find.text('Blocked'), findsOneWidget);
    expect(find.text('no'), findsOneWidget);
    expect(find.byTooltip('Block peer'), findsOneWidget);

    await tester.tap(find.byKey(const Key('block-peer-info')));
    await tester.pumpAndSettle();

    expect(calls.last, ('toggle', 'peer-abc'));
    expect(find.text('yes'), findsOneWidget);
    expect(find.byTooltip('Unblock peer'), findsOneWidget);
    expect(
      find.text('Peer blocked: its traffic is now dropped.'),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('block-peer-info')));
    await tester.pumpAndSettle();
    expect(find.text('no'), findsOneWidget);
    expect(find.byTooltip('Block peer'), findsOneWidget);
  });

  testWidgets('a failed block keeps the state and shows the error', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: PeerInfoScreen(
          peer: peer(),
          serviceRunning: true,
          loadBlocked: (_) async => false,
          toggleBlock: (_) async => throw Exception('bad id'),
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('block-peer-info')));
    await tester.pumpAndSettle();

    expect(find.text('no'), findsOneWidget);
    expect(find.text('Blocklist error: Exception: bad id'), findsOneWidget);
  });

  testWidgets('shows open direct message action', (tester) async {
    await tester.pumpWidget(
      MaterialApp(home: PeerInfoScreen(peer: peer(), serviceRunning: true)),
    );
    expect(find.text('Open direct message'), findsOneWidget);
  });
}
