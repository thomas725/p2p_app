import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/screens/home.dart';

import '../helpers/fake_node_api.dart';

void main() {
  testWidgets('second device-binding intro is dropped while prompt is active', (
    tester,
  ) async {
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..networkSizeLabelOverride = (_) async => 'Small';
    const peerA = '12D3KooWDevicePeerA';
    const peerB = '12D3KooWDevicePeerB';
    fake.peerDisplayNames[peerA] = 'Alice (aaa)';
    fake.peerDisplayNames[peerB] = 'Bob (bbb)';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    fake.deliverEvent(
      SwarmEventJson(
        eventType: 'device_binding_intro',
        peerId: peerA,
        devicePubkey: Uint8List.fromList([1, 2, 3]),
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(find.text('Link device to my account?'), findsOneWidget);
    expect(find.textContaining('Alice (aaa)'), findsOneWidget);

    fake.deliverEvent(
      SwarmEventJson(
        eventType: 'device_binding_intro',
        peerId: peerB,
        devicePubkey: Uint8List.fromList([4, 5, 6]),
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    // Single-slot: the second intro must not stack another dialog.
    expect(find.text('Link device to my account?'), findsOneWidget);
    expect(find.textContaining('Bob (bbb)'), findsNothing);

    await tester.tap(find.text('Decline'));
    await tester.pumpAndSettle();

    expect(find.text('Link device to my account?'), findsNothing);
  });
}
