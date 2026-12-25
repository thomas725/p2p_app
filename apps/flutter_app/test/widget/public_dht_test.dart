import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/screens/home.dart';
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

Widget _settings() {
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
      ),
    ),
  );
}

bool _switchValue(WidgetTester tester, Key key) {
  final widget = tester.widget<Switch>(
    find.descendant(of: find.byKey(key), matching: find.byType(Switch)),
  );
  return widget.value;
}

void main() {
  testWidgets('Settings changes DHT mode through NodeApi', (tester) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..dhtMode = 'public'
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(_settings());
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('dht-mode-selector')), findsOneWidget);
    await tester.tap(find.text('Off'));
    await tester.pump();
    await tester.pump();

    expect(fake.dhtMode, 'off');
    expect(
      fake.calls.map((c) => '${c.method}:${c.argument}').toList(),
      contains('setDhtMode:off'),
    );
  });

  testWidgets('Settings DHT mode failure shows the Rust-owned notice', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..dhtMode = 'public'
      ..networkSizeLabelOverride = (_) async => 'Small';
    fake.settingsDhtModeNotSavedNoticeOverride = (error) async =>
        'RUST-OWNED dht fail: $error';
    fake.setDhtModeOverride = (_) async => throw StateError('db locked');
    nodeApi = fake;

    await tester.pumpWidget(_settings());
    await tester.pump();
    await tester.pump();

    await tester.tap(find.text('Off'));
    await tester.pumpAndSettle();

    expect(
      find.text('RUST-OWNED dht fail: Bad state: db locked'),
      findsOneWidget,
    );
    expect(fake.dhtMode, 'public');
  });

  testWidgets('Settings saves an explicit DHT address allow-list', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..publicDhtChoice = 'enabled'
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(_settings());
    await tester.pump();
    await tester.pump();

    expect(
      _switchValue(tester, const Key('public-dht-any-address-toggle')),
      isTrue,
    );
    await tester.tap(find.byKey(const Key('public-dht-any-address-toggle')));
    await tester.pump();

    await tester.enterText(
      find.byKey(const Key('public-dht-addresses-field')),
      '203.0.113.7, 2001:db8::1',
    );
    await tester.tap(find.byKey(const Key('public-dht-addresses-save')));
    await tester.pump();
    await tester.pump();

    expect(fake.publicDhtAddresses, ['203.0.113.7', '2001:db8::1']);
    expect(
      fake.calls.any((call) => call.method == 'setPublicDhtAddresses'),
      isTrue,
    );
  });

  testWidgets('Settings looks up a peer by ID through NodeApi', (tester) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..publicDhtChoice = 'enabled'
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(_settings());
    await tester.pump();
    await tester.pump();

    await tester.enterText(
      find.byKey(const Key('peer-lookup-field')),
      ' 12D3KooWpeer ',
    );
    await tester.tap(find.byKey(const Key('peer-lookup-button')));
    await tester.pump();
    await tester.pump();

    expect(
      fake.calls.any(
        (call) =>
            call.method == 'lookupPeer' && call.argument == '12D3KooWpeer',
      ),
      isTrue,
    );
    expect(
      (tester
                  .widget<TextField>(find.byKey(const Key('peer-lookup-field')))
                  .controller ??
              TextEditingController())
          .text,
      isEmpty,
    );
  });

  testWidgets('first-run prompt persists the choice before node start', (
    tester,
  ) async {
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..publicDhtChoice = 'unset'
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('public-dht-consent-dialog')), findsOneWidget);
    expect(find.byKey(const Key('first-run-dht-mode')), findsOneWidget);
    expect(find.byKey(const Key('first-run-encryption-mode')), findsOneWidget);

    // Default is Off + identity-derived; continue saves choices.
    await tester.tap(find.byKey(const Key('first-run-continue')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(find.byKey(const Key('public-dht-consent-dialog')), findsNothing);
    final methods = fake.calls.map((c) => c.method).toList();
    expect(methods, contains('setDhtMode'));
  });

  testWidgets('first-run prompt shows Rust-sourced DHT labels', (tester) async {
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..publicDhtChoice = 'unset'
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('public-dht-consent-dialog')), findsOneWidget);
    expect(find.text('Off'), findsWidgets);
    expect(find.text('Public'), findsWidgets);
    expect(find.text('Private'), findsWidgets);
  });

  testWidgets('first-run prompt shows Rust-sourced DHT subtitle', (
    tester,
  ) async {
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..publicDhtChoice = 'unset'
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('public-dht-consent-dialog')), findsOneWidget);
    // Initial mode is off; subtitle comes from NodeApi (Rust-sourced).
    expect(
      find.text(
        'Off: disable DHT, relays and internet bootstrap. mDNS and direct dials still work. Applies immediately when the node is running.',
      ),
      findsOneWidget,
    );
  });

  testWidgets('first-run prompt can enable public DHT mode', (tester) async {
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()
      ..publicDhtChoice = 'unset'
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('public-dht-consent-dialog')), findsOneWidget);
    await tester.tap(find.text('Public'));
    await tester.pump();
    await tester.tap(find.byKey(const Key('first-run-continue')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(
      fake.calls.any(
        (call) => call.method == 'setDhtMode' && call.argument == 'public',
      ),
      isTrue,
    );
  });
}
