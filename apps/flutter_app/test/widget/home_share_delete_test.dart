// The File shares detail route is shared by FRB and browser transports. This
// test drives the real Home wiring with FakeNodeApi and checks that a confirmed
// delete goes through NodeApi, then refreshes the already-open list route.

import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/api.dart' show MobileShare;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' show MobilePeerStatus;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart' show SwarmEventJson;
import 'package:p2p_app_flutter/src/screens/home.dart';
import 'package:p2p_app_flutter/src/util/event_bus.dart';

import '../helpers/fake_node_api.dart';

void main() {
  testWidgets(
    'confirmed share delete uses NodeApi and refreshes the open list',
    (tester) async {
      tester.view.physicalSize = const Size(1000, 4000);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      final previousApi = nodeApi;
      addTearDown(() => nodeApi = previousApi);

      var shares = [
        MobileShare(
          shareId: 'share-a',
          ownerUserId: 'user-owner',
          name: 'Docs',
          kind: 'private',
          publicWrite: false,
          localRoot: null,
          revision: 1,
        ),
      ];
      final fake = FakeNodeApi(isRemoteTransport: true)
        ..mobilePeerStatus = const MobilePeerStatus(
          databaseUrl: ':memory:',
          localPeerId: 'me',
        )
        ..networkSizeLabelOverride = ((_) async => 'Small')
        ..listSharesOverride = (() => List.unmodifiable(shares))
        ..loadShareManifestOverride = ((_) async => null)
        ..listShareGrantsOverride = ((_) async => const [])
        ..deleteShareOverride = (id) async {
          shares = [];
        };
      nodeApi = fake;

      await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
      await tester.pump();
      await tester.pump();

      await tester.tap(find.byIcon(Icons.settings));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('settings-shares')));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('share-row-share-a')), findsOneWidget);
      await tester.tap(find.byKey(const Key('share-row-share-a')));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('share-detail-delete')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('share-delete-submit')));
      await tester.pumpAndSettle();

      expect(
        fake.calls
            .where((call) => call.method == 'deleteShare')
            .map((call) => call.argument),
        ['share-a'],
      );
      expect(find.byKey(const Key('share-row-share-a')), findsNothing);
      expect(
        find.text(
          'No shares yet. Create one here, or wait for a peer share to be '
          'accepted.',
        ),
        findsOneWidget,
      );
    },
  );

  testWidgets('an open share detail picker follows live connections', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final shares = [
      MobileShare(
        shareId: 'share-a',
        ownerUserId: 'user-owner',
        name: 'Docs',
        kind: 'private',
        publicWrite: false,
        localRoot: null,
        revision: 1,
      ),
    ];
    nodeApi = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..networkSizeLabelOverride = ((_) async => 'Small')
      ..listSharesOverride = (() => shares)
      ..loadShareManifestOverride = ((_) async => null)
      ..listShareGrantsOverride = ((_) async => const []);

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    for (final peer in const ['peer-1', 'peer-2']) {
      deliverPeerEvent(tester, peer, 'peer_connected');
    }
    await tester.pump();
    await tester.pump();

    await tester.tap(find.byIcon(Icons.settings));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-shares')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-row-share-a')));
    await tester.pumpAndSettle();

    List<String> pickerPeers() => tester
        .widget<DropdownButton<String>>(
          find.descendant(
            of: find.byKey(const Key('share-network-peer')),
            matching: find.byType(DropdownButton<String>),
          ),
        )
        .items!
        .map((item) => item.value!)
        .toList();
    expect(pickerPeers(), ['peer-1', 'peer-2']);

    deliverPeerEvent(tester, 'peer-1', 'peer_disconnected');
    await tester.pump();
    await tester.pump();

    expect(pickerPeers(), ['peer-2']);
  });

  testWidgets('an older share refresh cannot overwrite a newer one', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);

    final olderGate = Completer<void>();
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    fake.networkSizeLabelOverride = ((_) async => 'Small');
    fake.listSharesGate = (call) => call == 1 ? olderGate.future : null;
    fake.listSharesForCallOverride = (call) =>
        call == 1 ? [_share('share-old', 'Old')] : [_share('share-new', 'New')];
    fake.loadShareManifestOverride = ((_) async => null);
    fake.listShareGrantsOverride = ((_) async => const []);
    nodeApi = fake;
    addTearDown(() => setEventSink(null));
    startEventPolling();

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    // The first refresh is held open; pump until _init reaches it.
    for (var i = 0; i < 12 && fake.listSharesCallCount == 0; i++) {
      await tester.pump();
    }
    expect(fake.listSharesCallCount, 1);

    // A share event starts a newer refresh while the first read is in flight.
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'share_updated',
        peerId: 'peer-x',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();
    expect(fake.listSharesCallCount, 2);

    olderGate.complete();
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.settings));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-shares')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-row-share-new')), findsOneWidget);
    expect(find.byKey(const Key('share-row-share-old')), findsNothing);
  });
}

MobileShare _share(String id, String name) => MobileShare(
  shareId: id,
  ownerUserId: 'user-owner',
  name: name,
  kind: 'private',
  publicWrite: false,
  localRoot: null,
  revision: 1,
);

/// Deliver a connection event through the active FakeNodeApi event pump. The
/// helper keeps the test body about the Home wiring, not the DTO boilerplate.
void deliverPeerEvent(WidgetTester tester, String peerId, String eventType) {
  (nodeApi as FakeNodeApi).deliverEvent(
    SwarmEventJson(eventType: eventType, peerId: peerId, encrypted: false),
  );
}
