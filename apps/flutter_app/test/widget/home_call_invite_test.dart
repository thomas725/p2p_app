import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/screens/home.dart';

import '../helpers/fake_node_api.dart';

void main() {
  testWidgets('unknown caller invite uses Rust-resolved display name', (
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
    const peerId = '12D3KooWUnknownCallerForInvite';
    fake.peerDisplayNames[peerId] = 'Carol (abc)';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'call_invite',
        peerId: peerId,
        content: 'call-1',
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();
    await tester.pump();

    expect(find.textContaining('Carol (abc)'), findsWidgets);
    expect(find.textContaining(peerId), findsNothing);
  });
}
