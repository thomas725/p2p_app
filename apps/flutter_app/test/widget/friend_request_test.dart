// Signed friend requests are consent-gated in Rust, but the two Flutter entry
// points still need coverage: Settings must only send an invite after a lookup,
// and the incoming dialog must forward the user's explicit decision once.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' show MobilePeerStatus;
import 'package:p2p_app_flutter/src/screens/home.dart' show promptFriendRequest;
import 'package:p2p_app_flutter/src/screens/settings.dart';

import '../helpers/fake_node_api.dart';

const _live = LiveStatus(
  connectedCount: 0,
  connectedPeerIds: [],
  listenAddresses: [],
);

void _useTallSurface(WidgetTester tester) {
  tester.view.physicalSize = const Size(1000, 4000);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
}

Widget _settings(ValueNotifier<String?> lastPeerLookup) {
  return MaterialApp(
    home: Scaffold(
      body: Settings(
        liveStatus: ValueNotifier(_live),
        status: ValueNotifier<MobilePeerStatus?>(null),
        serviceRunning: false,
        onToggleService: () {},
        onShareApk: () {},
        isAndroid: false,
        peers: const [],
        networkName: 'test',
        onOpenPeerInfo: (_) {},
        userId: null,
        devices: const [],
        lastPeerLookup: lastPeerLookup,
      ),
    ),
  );
}

/// Pump a minimal host and hand back a live context for [promptFriendRequest].
/// The dialog future itself is deliberately not awaited here: tests need it
/// open while they inspect and tap the buttons.
Future<BuildContext> _pumpDialogHost(WidgetTester tester) async {
  late BuildContext context;
  await tester.pumpWidget(
    MaterialApp(
      home: Builder(
        builder: (ctx) {
          context = ctx;
          return const SizedBox.shrink();
        },
      ),
    ),
  );
  return context;
}

void main() {
  testWidgets('Settings sends a friend request only for a looked-up peer', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;
    final lookup = ValueNotifier<String?>(null);
    addTearDown(lookup.dispose);

    await tester.pumpWidget(_settings(lookup));
    await tester.pump();
    await tester.pump();

    final button = find.byKey(const Key('friend-request-button'));
    expect(button, findsOneWidget);
    expect(tester.widget<OutlinedButton>(button).onPressed, isNull);

    lookup.value = '12D3KooWpeer';
    await tester.pump();
    expect(tester.widget<OutlinedButton>(button).onPressed, isNotNull);

    await tester.tap(button);
    await tester.pump();
    await tester.pump();

    expect(
      fake.calls.any(
        (call) =>
            call.method == 'sendFriendRequest' &&
            call.argument == '12D3KooWpeer',
      ),
      isTrue,
    );
    expect(
      lookup.value,
      isNull,
      reason: 'a sent invite cannot be submitted twice',
    );
    expect(find.text('Friend request sent to 12D3KooWpeer'), findsOneWidget);
  });

  testWidgets('Settings keeps the target when sending fails', (tester) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..networkSizeLabelOverride = ((_) async => 'Small')
      ..sendFriendRequestOverride = ((_) async => throw StateError('offline'));
    nodeApi = fake;
    final lookup = ValueNotifier<String?>('12D3KooWpeer');
    addTearDown(lookup.dispose);

    await tester.pumpWidget(_settings(lookup));
    await tester.pump();
    await tester.pump();

    await tester.tap(find.byKey(const Key('friend-request-button')));
    await tester.pump();
    await tester.pump();

    expect(lookup.value, '12D3KooWpeer');
    expect(
      find.text('Friend request failed: Bad state: offline'),
      findsOneWidget,
    );
  });

  testWidgets('friend-request dialog forwards an explicit accept', (
    tester,
  ) async {
    final decisions = <({String requestId, bool accepted})>[];
    final context = await _pumpDialogHost(tester);
    final future = promptFriendRequest(
      context,
      requestId: 'req-1',
      peerId: '12D3KooWpeer',
      displayLabel: 'Alice',
      notice:
          'Friend request from Alice (eer) — claimed account 12D3KooWaccount (unverified)',
      respond: (id, accepted) async {
        decisions.add((requestId: id, accepted: accepted));
      },
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('friend-request-dialog')), findsOneWidget);
    expect(
      find.textContaining('claimed account 12D3KooWaccount (unverified)'),
      findsOneWidget,
    );
    expect(find.textContaining('Add Alice to your contacts?'), findsOneWidget);

    await tester.tap(find.byKey(const Key('friend-request-accept')));
    await tester.pumpAndSettle();
    await future;

    expect(decisions, [(requestId: 'req-1', accepted: true)]);
  });

  testWidgets('friend-request dialog can decline without adding a contact', (
    tester,
  ) async {
    final decisions = <({String requestId, bool accepted})>[];
    final context = await _pumpDialogHost(tester);
    final future = promptFriendRequest(
      context,
      requestId: 'req-2',
      peerId: '12D3KooWpeer',
      displayLabel: 'Alice',
      notice: 'Signed request from Alice',
      respond: (id, accepted) async {
        decisions.add((requestId: id, accepted: accepted));
      },
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('friend-request-decline')));
    await tester.pumpAndSettle();
    await future;

    expect(decisions, [(requestId: 'req-2', accepted: false)]);
  });
}
