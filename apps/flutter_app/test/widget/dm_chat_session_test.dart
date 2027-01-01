// Usage-simulation test for a full DM-chat session.
//
// Drives one realistic sequence through the real DmChatScreen: load history,
// reply through the transport, send, then receive a live DM. The node is
// FakeNodeApi, so no FFI or network is involved.

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/screens/dm_chat.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart';
import 'package:p2p_app_flutter/src/util/event_bus.dart';

import '../helpers/fake_node_api.dart';

MobilePeerRecord _peer() => MobilePeerRecord(
  peerId: 'peer-1',
  displayName: 'Alice',
  nickname: 'Alice',
  localNickname: null,
  firstSeen: '2026-01-01 00:00:00',
  lastSeen: '2026-01-01 00:00:00',
);

ChatMessage _message(
  int id,
  String content, {
  bool sent = false,
  String? msgId,
  String? peerId,
  String? sender,
  ReplyRef? replyTo,
  bool isBroadcast = false,
}) => ChatMessage(
  id: id,
  content: content,
  msgId: msgId,
  peerId: peerId ?? (sent ? null : 'peer-1'),
  senderNickname: sender,
  origin: ChatMessageOrigin(isBroadcast: isBroadcast, sent: sent),
  edited: false,
  replyTo: replyTo,
  createdAt: '2026-01-01 10:00:00',
  attachment: null,
  reactions: const [],
  confirmed: false,
  encrypted: false,
  latency: null,
);

void _selectMessage(WidgetTester tester, int index) {
  final state = tester.state(find.byType(DmChatScreen));
  (state as dynamic).onBubbleDoubleTap(index);
}

void main() {
  final previousNodeApi = nodeApi;
  setUp(() => nodeApi = FakeNodeApi());
  tearDown(() {
    nodeApi = previousNodeApi;
    setEventSink(null);
  });

  testWidgets('dm session: reply to a message, send it, then receive live', (
    tester,
  ) async {
    final history = [
      _message(
        1,
        'hello from peer',
        msgId: 'dm-1',
        peerId: 'peer-1',
        sender: 'Alice',
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => history;
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.saveIncomingMessageOverride =
        (
          content,
          peerId,
          isDirect,
          nickname,
          latency,
          msgId,
          replyTo,
          encrypted,
          attachment,
        ) => _message(
          99,
          content,
          peerId: peerId,
          msgId: msgId,
          sender: nickname,
          replyTo: replyTo,
        );
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'dm-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) => _message(
      2,
      content,
      sent: true,
      msgId: 'dm-2',
      peerId: peerId,
      replyTo: replyTo,
    );
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    expect(find.text('hello from peer'), findsOneWidget);

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'my reply');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();
    expect(fake.dmSends, hasLength(1));
    expect(fake.dmSends.single.content, 'my reply');
    expect(fake.dmSends.single.replyTo?.msgId, 'dm-1');
    expect(find.text('my reply'), findsOneWidget);
    expect(find.byKey(const Key('reply-draft')), findsNothing);

    history.add(
      _message(
        3,
        'live incoming',
        msgId: 'dm-3',
        peerId: 'peer-1',
        sender: 'Alice',
      ),
    );
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'dm',
        peerId: 'peer-1',
        content: 'live incoming',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('live incoming'), findsOneWidget);
  });

  testWidgets('dm session: cancelling reply clears the draft', (tester) async {
    final history = [
      _message(
        1,
        'hello from peer',
        msgId: 'dm-1',
        peerId: 'peer-1',
        sender: 'Alice',
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => history;
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'dm-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.tap(find.byKey(const Key('reply-cancel')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsNothing);
    expect(fake.dmSends, isEmpty);
  });

  testWidgets('dm session: select and copy message to clipboard', (
    tester,
  ) async {
    final copied = <String>[];
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        copied.add((call.arguments as Map)['text'] as String);
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );

    final history = [
      _message(1, 'hello dm', sent: true, msgId: 'dm-copy-1', peerId: 'peer-1'),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => history;
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.formatTimeHhmmOverride = (_) => '10:00';
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, contains('hello dm'));
    expect(find.byTooltip('Copy'), findsNothing);
  });

  testWidgets('dm session: copy includes reply quote', (tester) async {
    final copied = <String>[];
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        copied.add((call.arguments as Map)['text'] as String);
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );

    final history = [
      _message(
        1,
        'reply body',
        sent: true,
        msgId: 'dm-copy-reply',
        peerId: 'peer-1',
        sender: 'Me',
        replyTo: const ReplyRef(msgId: 'm0', sender: 'Alice', preview: 'hi'),
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => history;
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.formatTimeHhmmOverride = (_) => '10:00';
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, contains('↳ Alice: hi'));
    expect(copied.single, contains('reply body'));
  });

  testWidgets('dm session: copy failure shows snackbar and clears selection', (
    tester,
  ) async {
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        return null;
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );

    final history = [
      _message(1, 'hello dm', sent: true, msgId: 'dm-copy-1', peerId: 'peer-1'),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => history;
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.formatTimeHhmmOverride = (_) => '10:00';
    fake.formatClipboardMessageOverride =
        ({
          String? senderNickname,
          String? peerId,
          required bool isOwn,
          required String content,
          required bool edited,
          required String timestamp,
          ReplyRef? reply,
          String? attachmentName,
          int? attachmentSize,
        }) async => throw StateError('boom');
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(find.text('Failed to copy messages'), findsOneWidget);
    expect(find.byTooltip('Copy'), findsNothing);
  });

  testWidgets(
    'dm session: incoming while scrolled up shows the unread banner and jumping clears it',
    (tester) async {
      final history = [
        for (var i = 0; i < 40; i++)
          _message(
            i + 1,
            'history $i',
            msgId: 'dm-$i',
            peerId: 'peer-1',
            sender: 'Alice',
          ),
      ];
      final fake = FakeNodeApi();
      fake.loadDmMessagesOverride = (_, _) => history;
      fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
      fake.saveIncomingMessageOverride =
          (
            content,
            peerId,
            isDirect,
            nickname,
            latency,
            msgId,
            replyTo,
            encrypted,
            attachment,
          ) => _message(
            99,
            content,
            peerId: peerId,
            msgId: msgId,
            sender: nickname,
          );
      nodeApi = fake;
      startEventPolling();
      addTearDown(stopEventPolling);

      await tester.pumpWidget(
        MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
      );
      await tester.pumpAndSettle();

      await tester.drag(
        find.byType(SingleChildScrollView).last,
        const Offset(0, 600),
      );
      await tester.pumpAndSettle();

      history.add(
        _message(
          41,
          'while away',
          msgId: 'dm-40',
          peerId: 'peer-1',
          sender: 'Alice',
        ),
      );
      fake.deliverEvent(
        const SwarmEventJson(
          eventType: 'dm',
          peerId: 'peer-1',
          content: 'while away',
          encrypted: false,
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('1 new message'), findsOneWidget);

      await tester.tap(find.text('1 new message'));
      await tester.pumpAndSettle();
      expect(find.text('1 new message'), findsNothing);
      expect(find.text('while away'), findsOneWidget);
    },
  );

  testWidgets(
    'dm session: a reply draft still targets its row after a live reload',
    (tester) async {
      final history = [
        _message(
          1,
          'original',
          msgId: 'dm-1',
          peerId: 'peer-1',
          sender: 'Alice',
        ),
      ];
      final fake = FakeNodeApi();
      fake.loadDmMessagesOverride = (_, _) => history;
      fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
      fake.saveIncomingMessageOverride =
          (
            content,
            peerId,
            isDirect,
            nickname,
            latency,
            msgId,
            replyTo,
            encrypted,
            attachment,
          ) => _message(
            99,
            content,
            peerId: peerId,
            msgId: msgId,
            sender: nickname,
          );
      fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
          ReplyRef(
            msgId: msgId ?? 'dm-1',
            sender: sender ?? 'Alice',
            preview: content,
          );
      fake.saveOutgoingDmOverride = (peerId, content, replyTo) => _message(
        2,
        content,
        sent: true,
        msgId: 'dm-2',
        peerId: peerId,
        replyTo: replyTo,
      );
      nodeApi = fake;
      startEventPolling();
      addTearDown(stopEventPolling);

      await tester.pumpWidget(
        MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
      );
      await tester.pumpAndSettle();
      _selectMessage(tester, 0);
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('reply-action')));
      await tester.pumpAndSettle();

      history.insert(
        0,
        _message(0, 'older', msgId: 'dm-0', peerId: 'peer-1', sender: 'Alice'),
      );
      fake.deliverEvent(
        const SwarmEventJson(
          eventType: 'dm',
          peerId: 'peer-1',
          content: 'older',
          encrypted: false,
        ),
      );
      await tester.pumpAndSettle();

      await tester.enterText(find.byType(TextField), 'still a reply');
      await tester.tap(find.byIcon(Icons.send));
      await tester.pumpAndSettle();
      expect(fake.dmSends.single.replyTo?.msgId, 'dm-1');
    },
  );

  testWidgets('dm send failure shows snackbar and keeps composer text', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [
      _message(1, 'hello', msgId: 'dm-1', peerId: 'peer-1', sender: 'Alice'),
    ];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.saveOutgoingDmOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField), 'unsent');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(find.text('Failed to send DM: Exception: boom'), findsOneWidget);
    // Composer text is preserved for retry.
    expect(find.widgetWithText(TextField, 'unsent'), findsOneWidget);
    // No sent bubble was added (only the text field shows "unsent").
    expect(find.text('unsent'), findsOneWidget);
  });

  testWidgets('dm send failure keeps reply draft and composer text', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [
      _message(1, 'hello', msgId: 'dm-1', peerId: 'peer-1', sender: 'Alice'),
    ];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'dm-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingDmOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'unsent reply');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(find.text('Failed to send DM: Exception: boom'), findsOneWidget);
    expect(find.widgetWithText(TextField, 'unsent reply'), findsOneWidget);
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.text('unsent reply'), findsOneWidget);
  });

  testWidgets('dm attachment send failure shows snackbar', (tester) async {
    final previousPick = pickFileOverride;
    pickFileOverride = () async =>
        const PickedAttachment(path: '/tmp/fake.txt', name: 'fake.txt');
    addTearDown(() => pickFileOverride = previousPick);

    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [
      _message(1, 'hello', msgId: 'dm-1', peerId: 'peer-1', sender: 'Alice'),
    ];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.saveOutgoingDmOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to send DM attachment: Exception: boom'),
      findsOneWidget,
    );
    expect(find.textContaining('fake.txt'), findsNothing);
  });

  testWidgets('dm attachment send failure keeps reply draft', (tester) async {
    final previousPick = pickFileOverride;
    pickFileOverride = () async =>
        const PickedAttachment(path: '/tmp/fake.txt', name: 'fake.txt');
    addTearDown(() => pickFileOverride = previousPick);

    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [
      _message(1, 'hello', msgId: 'dm-1', peerId: 'peer-1', sender: 'Alice'),
    ];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'dm-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingDmOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to send DM attachment: Exception: boom'),
      findsOneWidget,
    );
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.textContaining('fake.txt'), findsNothing);
  });

  testWidgets('dm session: typing indicator appears and clears on stop', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => const <ChatMessage>[];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('peer-typing')), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'typing',
        peerId: 'peer-1',
        content: 'start',
        encrypted: false,
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('peer-typing')), findsOneWidget);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'typing',
        peerId: 'peer-1',
        content: 'stop',
        encrypted: false,
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('peer-typing')), findsNothing);
  });

  testWidgets('dm session: attach and send file adds message', (tester) async {
    final previousPick = pickFileOverride;
    pickFileOverride = () async =>
        const PickedAttachment(path: '/tmp/fake.txt', name: 'fake.txt');
    addTearDown(() => pickFileOverride = previousPick);

    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => const <ChatMessage>[];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        _message(1, content, sent: true, msgId: 'dm-file-1', peerId: peerId);
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pumpAndSettle();

    expect(fake.dmSends, hasLength(1));
    expect(fake.dmSends.single.peerId, 'peer-1');
    expect(find.textContaining('Failed to send DM attachment'), findsNothing);
  });

  testWidgets('dm session: typing from another peer is ignored', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => const <ChatMessage>[];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'typing',
        peerId: 'peer-OTHER',
        content: 'start',
        encrypted: false,
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('peer-typing')), findsNothing);
  });

  testWidgets('dm session: typing indicator clears on peer disconnect', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => const <ChatMessage>[];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'typing',
        peerId: 'peer-1',
        content: 'start',
        encrypted: false,
      ),
    );
    await tester.pump();
    expect(find.byKey(const Key('peer-typing')), findsOneWidget);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'peer_disconnected',
        peerId: 'peer-1',
        content: 'disconnected',
        encrypted: false,
      ),
    );
    await tester.pump();
    expect(find.byKey(const Key('peer-typing')), findsNothing);
  });

  testWidgets('dm session: delete selected sent message removes it locally', (
    tester,
  ) async {
    final history = <ChatMessage>[
      _message(1, 'delete me', sent: true, msgId: 'dm-del-1', peerId: 'peer-1'),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => List<ChatMessage>.from(history);
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.deleteMessageOverride = (messageId, isGroup) async {
      expect(messageId, 1);
      expect(isGroup, isFalse);
      history.removeWhere((m) => m.id == messageId);
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    expect(find.text('delete me'), findsOneWidget);

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Delete sent messages on this device'));
    await tester.pumpAndSettle();
    expect(find.text('Delete message?'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Delete'));
    await tester.pumpAndSettle();

    expect(find.text('delete me'), findsNothing);
    expect(fake.calls.where((c) => c.method == 'deleteMessage'), hasLength(1));
  });

  testWidgets('dm session: cancelling delete keeps the message', (
    tester,
  ) async {
    final history = <ChatMessage>[
      _message(1, 'keep me', sent: true, msgId: 'dm-keep-1', peerId: 'peer-1'),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => List<ChatMessage>.from(history);
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Delete sent messages on this device'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();

    expect(fake.calls.where((c) => c.method == 'deleteMessage'), isEmpty);
    expect(find.text('keep me'), findsOneWidget);
  });

  testWidgets('dm session: incoming-only selection cannot delete', (
    tester,
  ) async {
    final history = <ChatMessage>[
      _message(
        1,
        'incoming only',
        sent: false,
        msgId: 'dm-incoming-1',
        peerId: 'peer-1',
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => List<ChatMessage>.from(history);
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();

    final deleteButton = tester.widget<IconButton>(
      find.widgetWithIcon(IconButton, Icons.delete_outline),
    );
    expect(deleteButton.onPressed, isNull);
    expect(find.byKey(const Key('edit-action')), findsNothing);
    expect(find.text('Delete sent message?'), findsNothing);
    expect(fake.calls.where((c) => c.method == 'deleteMessage'), isEmpty);
    expect(find.text('incoming only'), findsOneWidget);
  });

  testWidgets('dm session: edit selected sent message updates it locally', (
    tester,
  ) async {
    final history = <ChatMessage>[
      _message(1, 'original', sent: true, msgId: 'dm-edit-1', peerId: 'peer-1'),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => List<ChatMessage>.from(history);
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.editMessageOverride = (messageId, isGroup, content) async {
      expect(messageId, 1);
      expect(isGroup, isFalse);
      expect(content, 'fixed');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('edit-action')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('edit-message-field')),
      'fixed',
    );
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();

    expect(fake.calls.where((c) => c.method == 'editMessage'), hasLength(1));
    expect(find.text('fixed'), findsOneWidget);
    expect(find.text('original'), findsNothing);
  });

  testWidgets('dm session: empty local edit is rejected with a notice', (
    tester,
  ) async {
    final history = <ChatMessage>[
      _message(1, 'original', sent: true, msgId: 'dm-edit-2', peerId: 'peer-1'),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => List<ChatMessage>.from(history);
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('edit-action')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('edit-message-field')), '');
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('edit-message-field')), findsNothing);
    expect(find.text('Message body cannot be empty'), findsOneWidget);
    expect(fake.calls.where((c) => c.method == 'editMessage'), isEmpty);
    expect(find.text('original'), findsOneWidget);
  });

  testWidgets('dm session: cancelling edit keeps the original message', (
    tester,
  ) async {
    final history = <ChatMessage>[
      _message(1, 'original', sent: true, msgId: 'dm-edit-3', peerId: 'peer-1'),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => List<ChatMessage>.from(history);
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('edit-action')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('edit-message-field')),
      'changed',
    );
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('edit-message-field')), findsNothing);
    expect(fake.calls.where((c) => c.method == 'editMessage'), isEmpty);
    expect(find.text('original'), findsOneWidget);
    expect(find.text('changed'), findsNothing);
  });

  testWidgets('dm composer hint uses peer display name', (tester) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => const <ChatMessage>[];
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    expect(find.text('Message Alice...'), findsOneWidget);
  });

  testWidgets(
    'opening the Dm marks the newest inbound message seen (kind-2 receipt)',
    (tester) async {
      final history = [
        _message(
          1,
          'older from peer',
          msgId: 'dm-seen-0',
          peerId: 'peer-1',
          sender: 'Alice',
        ),
        _message(
          2,
          'newest from peer',
          msgId: 'dm-seen-1',
          peerId: 'peer-1',
          sender: 'Alice',
        ),
      ];
      final fake = FakeNodeApi();
      fake.loadDmMessagesOverride = (_, _) => history;
      fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
      nodeApi = fake;
      startEventPolling();
      addTearDown(stopEventPolling);

      await tester.pumpWidget(
        MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
      );
      await tester.pumpAndSettle();

      // The whole conversation was marked read by one receipt for the newest
      // inbound row (older rows are implied seen by ordering).
      expect(fake.markDmSeenCalls, [('peer-1', 'dm-seen-1')]);
    },
  );

  testWidgets('a kind-2 receipt event decorations flips on the tick and eye', (
    tester,
  ) async {
    final history = [
      _message(
        1,
        'mine',
        sent: true,
        msgId: 'dm-mine-1',
        sender: 'You',
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => history;
    fake.loadBroadcastMessagesOverride = (_) => const <ChatMessage>[];
    fake.seenMessageIds = {'dm-mine-1'};
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: _peer(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    // Reload-decorated: the row carries both the tick and the seen eye.
    expect(find.text('mine'), findsOneWidget);
    expect(find.byIcon(Icons.done_all), findsOneWidget);
    expect(find.byIcon(Icons.visibility_outlined), findsOneWidget);

    // The second seen-decoration path: a live kind-2 receipt for another row.
    final mine2 = _message(2, 'mine two', sent: true, msgId: 'dm-mine-2');
    fake.loadDmMessagesOverride = (_, _) => [mine2];
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'receipt',
        content: '2',
        peerId: 'peer-1',
        msgId: 'dm-mine-2',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.visibility_outlined), findsWidgets);
  });
}
