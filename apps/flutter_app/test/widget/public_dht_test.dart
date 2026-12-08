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
  testWidgets('Settings toggles public discovery through NodeApi', (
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

    expect(_switchValue(tester, const Key('public-dht-toggle')), isTrue);
    await tester.tap(find.byKey(const Key('public-dht-toggle')));
    await tester.pump();
    await tester.pump();

    expect(_switchValue(tester, const Key('public-dht-toggle')), isFalse);
    expect(fake.publicDhtChoice, 'disabled');
    expect(
      fake.calls.any(
        (call) =>
            call.method == 'setPublicDhtEnabled' && call.argument == false,
      ),
      isTrue,
    );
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
    expect(find.text('Enable public discovery'), findsOneWidget);
    expect(find.text('Keep local only'), findsOneWidget);

    await tester.tap(find.byKey(const Key('public-dht-consent-local')));
    await tester.pump();
    await tester.pump();

    expect(fake.publicDhtChoice, 'disabled');
    expect(
      fake.calls.any(
        (call) =>
            call.method == 'setPublicDhtEnabled' && call.argument == false,
      ),
      isTrue,
    );
  });
}
