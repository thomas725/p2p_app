// The disconnect event carries Rust's canonical `LastConnection` DTO (label
// resolved and timestamp minted at close time). This test drives the real Home
// event sink and checks that Settings renders that DTO through the shared
// LiveStatus notifier, even when the peer never appears in the roster.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/connected.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/screens/home.dart';

import '../helpers/fake_node_api.dart';

void main() {
  testWidgets('a disconnect event supplies Settings with the Rust label', (
    tester,
  ) async {
    // Tall enough for the "Last connection lost" row without scrolling.
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'peer_disconnected',
        peerId: '12D3KooWDepartedPeer',
        lastConnection: LastConnection(
          peerId: '12D3KooWDepartedPeer',
          label: 'Brave Otter (er9)',
          timestamp: '2026-11-28 09:41:12',
          display: '2026-11-28 09:41:12 · Brave Otter (er9)',
        ),
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    await tester.tap(find.byIcon(Icons.settings));
    await tester.pump();
    await tester.pump();

    expect(find.text('Last connection lost'), findsOneWidget);
    expect(
      find.textContaining('2026-11-28 09:41:12 · Brave Otter (er9)'),
      findsOneWidget,
    );
    expect(find.textContaining('12D3KooWDepartedPeer'), findsNothing);
  });

  testWidgets('a restart loads Rust\'s last-connection fallback', (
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
        localPeerId: 'me',
      )
      ..lastConnection = const LastConnection(
        peerId: '12D3KooWRestartedPeer',
        label: 'Calm Falcon (k2m)',
        timestamp: '2026-11-28 09:41:12',
        display: '2026-11-28 09:41:12 · Calm Falcon (k2m)',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    // Opening Settings re-reads the fallback from Rust; no disconnect event is
    // emitted after a restart, so this is the only source for the row.
    await tester.tap(find.byIcon(Icons.settings));
    await tester.pump();
    await tester.pump();

    expect(fake.calls.map((c) => c.method), contains('getLastConnection'));
    expect(find.text('Last connection lost'), findsOneWidget);
    expect(
      find.textContaining('2026-11-28 09:41:12 · Calm Falcon (k2m)'),
      findsOneWidget,
    );
  });
}
