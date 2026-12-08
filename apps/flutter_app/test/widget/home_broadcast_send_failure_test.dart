// Broadcast send-failure usage simulation through HomeScreen.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart'
    show MobileContactRow, MobilePeerStatus, PeerWithStats;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart' show ChatMessage;
import 'package:p2p_app_flutter/src/screens/home.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart';

import '../helpers/fake_node_api.dart';

FakeNodeApi _fake() {
  final fake = FakeNodeApi(isRemoteTransport: true);
  fake.mobilePeerStatus = const MobilePeerStatus(
    databaseUrl: ':memory:',
    localPeerId: 'me',
  );
  fake.getPeersWithStatsOverride = () async => const <PeerWithStats>[];
  fake.getContactsWithStatsOverride = () async => const <MobileContactRow>[];
  fake.networkSizeLabelOverride = (_) async => 'Small';
  fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
  return fake;
}

void main() {
  testWidgets('broadcast attachment send failure shows snackbar', (
    tester,
  ) async {
    final previousPick = pickFileOverride;
    final previousNodeApi = nodeApi;
    pickFileOverride = () async =>
        const PickedAttachment(path: '/tmp/fake.txt', name: 'fake.txt');
    addTearDown(() {
      pickFileOverride = previousPick;
      nodeApi = previousNodeApi;
    });

    final fake = _fake();
    fake.saveOutgoingBroadcastOverride = (_, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pumpAndSettle();

    // Chat tab is the default; attach button is in the broadcast composer.
    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(
      find.text('Failed to send broadcast attachment: Exception: boom'),
      findsOneWidget,
    );
  });
}
