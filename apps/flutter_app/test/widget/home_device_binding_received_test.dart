import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' hide shortIdTail;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/screens/home.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

import '../helpers/fake_node_api.dart';

void main() {
  testWidgets('device_binding_received shows confirmation with user suffix', (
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
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    const userId = '12D3KooWUserBoundToThisDevice';
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'device_binding_received',
        content: userId,
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    final suffix = shortIdTail(userId, max: 3);
    expect(
      find.text('This device was bound into user $suffix'),
      findsOneWidget,
    );
  });
}
