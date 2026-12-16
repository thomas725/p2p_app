// Widget coverage for the Settings manual-dial card (US-053).
//
// Rust owns multiaddr parsing, the blocklist guard and the actual dial; this
// pins the thin Dart adapter: it forwards the typed address verbatim and
// surfaces a rejected address instead of swallowing it in a debug log.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/screens/settings.dart';

import '../helpers/fake_node_api.dart';

const _live = LiveStatus(
  connectedCount: 0,
  connectedPeerIds: [],
  listenAddresses: [],
);

Widget _app() => MaterialApp(
  home: Scaffold(
    body: Settings(
      liveStatus: ValueNotifier(_live),
      status: ValueNotifier(null),
      serviceRunning: false,
      onToggleService: () {},
      onShareApk: () {},
      isAndroid: false,
      peers: const [],
      networkName: 'test',
      onOpenPeerInfo: (_) {},
      userId: null,
      devices: const [],
    ),
  ),
);

/// Tall viewport so the dial card below the fold is laid out and tappable.
void _useTallSurface(WidgetTester tester) {
  tester.view.physicalSize = const Size(1000, 4000);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
}

Future<void> _openDialAndSubmit(WidgetTester tester, String address) async {
  await tester.tap(find.text('Connect to address'));
  await tester.pumpAndSettle();
  await tester.enterText(find.byKey(const Key('dial-peer-address')), address);
  await tester.tap(find.byKey(const Key('dial-peer-confirm')));
  await tester.pumpAndSettle();
}

void main() {
  late FakeNodeApi fake;

  setUp(() {
    fake = FakeNodeApi()..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;
  });

  testWidgets('forwards the typed multiaddr to the Rust dial lane', (
    tester,
  ) async {
    _useTallSurface(tester);

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await _openDialAndSubmit(tester, '/ip4/203.0.113.9/tcp/4001');

    expect(fake.calls.where((call) => call.method == 'dialPeer'), hasLength(1));
    expect(
      fake.calls.singleWhere((call) => call.method == 'dialPeer').argument,
      '/ip4/203.0.113.9/tcp/4001',
    );
    expect(find.textContaining('Dialing'), findsOneWidget);
  });

  testWidgets('an empty address never reaches the dial lane', (tester) async {
    _useTallSurface(tester);

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.text('Connect to address'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('dial-peer-confirm')));
    await tester.pumpAndSettle();

    expect(fake.calls.where((call) => call.method == 'dialPeer'), isEmpty);
    // The prompt stays open so the user can correct the empty field.
    expect(find.byKey(const Key('dial-peer-address')), findsOneWidget);
  });

  testWidgets('shows a rejected address instead of swallowing it', (
    tester,
  ) async {
    _useTallSurface(tester);
    fake.dialPeerOverride = (_) => throw StateError('invalid multiaddr');
    fake.dialPeerFailedNoticeOverride =
        ({required String address, required String error}) async =>
            'RUST-OWNED dial fail: $address: $error';

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await _openDialAndSubmit(tester, 'not-a-multiaddr');

    expect(
      find.text(
        'RUST-OWNED dial fail: not-a-multiaddr: Bad state: invalid multiaddr',
      ),
      findsOneWidget,
    );
  });

  testWidgets('lookup failure shows the Rust-owned notice', (tester) async {
    _useTallSurface(tester);
    fake.lookupPeerOverride = (_) async => throw StateError('no route');
    fake.peerLookupFailedNoticeOverride = (error) async =>
        'RUST-OWNED lookup fail: $error';

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('peer-lookup-field')),
      '12D3KooWpeer',
    );
    await tester.tap(find.byKey(const Key('peer-lookup-button')));
    await tester.pumpAndSettle();

    expect(
      find.text('RUST-OWNED lookup fail: Bad state: no route'),
      findsOneWidget,
    );
  });

  testWidgets('empty lookup shows the Rust-owned enter-peer-id notice', (
    tester,
  ) async {
    _useTallSurface(tester);
    fake.enterPeerIdToLookupNoticeOverride = () async =>
        'RUST-OWNED: enter a peer id';

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('peer-lookup-button')));
    await tester.pumpAndSettle();

    expect(find.text('RUST-OWNED: enter a peer id'), findsOneWidget);
    expect(fake.calls.where((call) => call.method == 'lookupPeer'), isEmpty);
  });
}
