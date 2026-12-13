// Signed friend requests are consent-gated in Rust, but the two Flutter entry
// points still need coverage: Settings must only send an invite after a lookup,
// and the incoming dialog must forward the user's explicit decision once.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' show MobilePeerStatus;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart' show SwarmEventJson;
import 'package:p2p_app_flutter/src/screens/home.dart' show HomeScreen;
import 'package:p2p_app_flutter/src/screens/identity_prompts.dart'
    show promptFriendRequest;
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
    final decisions = <({String requestId, String responder, bool accepted})>[];
    final context = await _pumpDialogHost(tester);
    const notice =
        'Friend request from Alice (eer) — claimed account 12D3KooWaccount (unverified)\n\n'
        'Add Alice to your contacts?';
    final future = promptFriendRequest(
      context,
      requestId: 'req-1',
      responder: '12D3KooWAlice',
      notice: notice,
      respond: (id, responder, accepted) async {
        decisions.add((
          requestId: id,
          responder: responder,
          accepted: accepted,
        ));
      },
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('friend-request-dialog')), findsOneWidget);
    // Rust owns the whole prompt, including the consent question: Flutter must
    // render the event notice verbatim with no Dart-built label fallback.
    expect(find.text(notice), findsOneWidget);

    await tester.tap(find.byKey(const Key('friend-request-accept')));
    await tester.pumpAndSettle();
    await future;

    expect(decisions, [
      (requestId: 'req-1', responder: '12D3KooWAlice', accepted: true),
    ]);
  });

  testWidgets('friend-request dialog can decline without adding a contact', (
    tester,
  ) async {
    final decisions = <({String requestId, String responder, bool accepted})>[];
    final context = await _pumpDialogHost(tester);
    final future = promptFriendRequest(
      context,
      requestId: 'req-2',
      responder: '12D3KooWBob',
      notice: 'Signed request from Alice\n\nAdd Alice to your contacts?',
      respond: (id, responder, accepted) async {
        decisions.add((
          requestId: id,
          responder: responder,
          accepted: accepted,
        ));
      },
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('friend-request-decline')));
    await tester.pumpAndSettle();
    await future;

    expect(decisions, [
      (requestId: 'req-2', responder: '12D3KooWBob', accepted: false),
    ]);
  });

  testWidgets(
    'resolved friend-request dismisses stale dialog without response',
    (tester) async {
      final decisions =
          <({String requestId, String responder, bool accepted})>[];
      final dismissers = <String, VoidCallback>{};
      final context = await _pumpDialogHost(tester);
      final future = promptFriendRequest(
        context,
        requestId: 'req-resolved',
        responder: '12D3KooWAlice',
        notice: 'Friend request from Alice',
        respond: (id, responder, accepted) async {
          decisions.add((
            requestId: id,
            responder: responder,
            accepted: accepted,
          ));
        },
        activeDismissers: dismissers,
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('friend-request-dialog')), findsOneWidget);
      expect(dismissers.containsKey('req-resolved'), isTrue);

      dismissers.remove('req-resolved')?.call();
      await tester.pumpAndSettle();
      await future;

      expect(find.byKey(const Key('friend-request-dialog')), findsNothing);
      expect(decisions, isEmpty);
    },
  );

  testWidgets('incoming friend-request event answers with the inviter peer id', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: '12D3KooWLocalInstallShouldNotBeResponder',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'friend_request_incoming',
        peerId: '12D3KooWInviterPeer',
        requestId: 'req-incoming',
        notice: 'Friend request from Inviter\n\nAdd Inviter to your contacts?',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('friend-request-dialog')), findsOneWidget);
    await tester.tap(find.byKey(const Key('friend-request-accept')));
    await tester.pumpAndSettle();

    expect(
      fake.calls.any(
        (call) =>
            call.method == 'respondFriendRequest' &&
            call.argument == 'accepted:req-incoming@12D3KooWInviterPeer',
      ),
      isTrue,
      reason:
          'Rust matches the responder against the invite sender, not the local install',
    );
  });
}
