// Broadcast send-failure usage simulation through HomeScreen.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart'
    show MobileContactRow, MobilePeerStatus, PeerWithStats;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart'
    show ChatMessage, ChatMessageOrigin;
import 'package:p2p_app_flutter/src/rust/reply.dart';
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

  testWidgets('broadcast send failure keeps composer text and reply draft', (
    tester,
  ) async {
    final previousNodeApi = nodeApi;
    addTearDown(() {
      nodeApi = previousNodeApi;
    });

    final fake = _fake();
    fake.loadBroadcastMessagesOverride = (_) => [
      ChatMessage(
        id: 1,
        content: 'hello from peer',
        msgId: 'b1',
        peerId: 'peer-1',
        senderNickname: 'Alice',
        origin: const ChatMessageOrigin(isBroadcast: true, sent: false),
        edited: false,
        replyTo: null,
        createdAt: '2026-01-01 10:00:00',
        attachment: null,
        reactions: const [],
        confirmed: false,
        encrypted: false,
        latency: null,
      ),
    ];
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'b1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingBroadcastOverride = (_, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pumpAndSettle();

    // Reply to a message, then fail to send: both draft and text must remain.
    await tester.tap(find.text('hello from peer'));
    await tester.pump(const Duration(milliseconds: 50));
    await tester.tap(find.text('hello from peer'));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-action')), findsOneWidget);
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.enterText(find.byType(TextField).first, 'unsent');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(
      find.text('Failed to send broadcast: Exception: boom'),
      findsOneWidget,
    );
    expect(find.widgetWithText(TextField, 'unsent'), findsOneWidget);
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
  });

  testWidgets('broadcast attachment send failure keeps reply draft', (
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
    fake.loadBroadcastMessagesOverride = (_) => [
      ChatMessage(
        id: 1,
        content: 'hello from peer',
        msgId: 'b1',
        peerId: 'peer-1',
        senderNickname: 'Alice',
        origin: const ChatMessageOrigin(isBroadcast: true, sent: false),
        edited: false,
        replyTo: null,
        createdAt: '2026-01-01 10:00:00',
        attachment: null,
        reactions: const [],
        confirmed: false,
        encrypted: false,
        latency: null,
      ),
    ];
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'b1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingBroadcastOverride = (_, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pumpAndSettle();

    expect(find.text('hello from peer'), findsOneWidget);

    // Enter selection mode by double-tapping the message, then tap Reply.
    await tester.tap(find.text('hello from peer'));
    await tester.pump(const Duration(milliseconds: 50));
    await tester.tap(find.text('hello from peer'));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-action')), findsOneWidget);
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(
      find.text('Failed to send broadcast attachment: Exception: boom'),
      findsOneWidget,
    );
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
  });
}
