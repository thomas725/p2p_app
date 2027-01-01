// Usage-simulation tests for a full group-chat session.
//
// Unlike the focused widget tests in messages_test.dart, these drive one
// realistic sequence through the real GroupChatScreen: select a message,
// build a reply draft through the transport, send it, receive a live group
// message, and scroll back through the unread banner. The node is still the
// FakeNodeApi, so no FFI or network is involved.

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/screens/group_chat.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart';
import 'package:p2p_app_flutter/src/util/event_bus.dart';

import '../helpers/fake_node_api.dart';

MobileGroup _group() => MobileGroup(
  groupId: 'group-1',
  displayName: 'Test group',
  memberCount: 2,
  isPrivate: false,
);

MobileGroupMessage _message(
  int id,
  String content, {
  bool sent = false,
  bool confirmed = false,
  String? msgId,
  String? peerId,
  String? sender,
  ReplyRef? replyTo,
}) => MobileGroupMessage(
  id: id,
  content: content,
  msgId: msgId,
  peerId: peerId,
  sent: sent,
  confirmed: confirmed,
  edited: false,
  senderNickname: sender,
  replyTo: replyTo,
  createdAt: '2026-01-01 10:00:00',
  reactions: const [],
);

/// Enter selection mode through the same mixin method the bubble's double-tap
/// calls (driving the recognizer with synthetic pointer events is brittle in
/// widget tests).
void _selectMessage(WidgetTester tester, int index) {
  final state = tester.state(find.byType(GroupChatScreen));
  (state as dynamic).onBubbleDoubleTap(index);
}

void main() {
  final previousNodeApi = nodeApi;
  setUp(() => nodeApi = FakeNodeApi());
  tearDown(() {
    nodeApi = previousNodeApi;
    setEventSink(null);
  });

  testWidgets('group session: reply to a message, send it, then receive live', (
    tester,
  ) async {
    final history = [
      _message(
        1,
        'hello from group',
        msgId: 'wire-1',
        peerId: 'group-peer',
        sender: 'Alice',
      ),
    ];
    final fake = FakeNodeApi()..loadGroupMessagesOverride = (_, _) => history;
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'wire-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingGroupOverride = (groupId, content, replyTo) =>
        _message(2, content, sent: true, replyTo: replyTo);
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    expect(find.text('hello from group'), findsOneWidget);

    // Select the incoming row and ask for a reply draft.
    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.textContaining('↳ Alice: hello from group'), findsOneWidget);

    // Type and send the reply: the draft is threaded onto the transport and
    // the composer/chip reset afterwards.
    await tester.enterText(find.byType(TextField), 'my answer');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();
    expect(fake.groupSends, hasLength(1));
    expect(fake.groupSends.single.content, 'my answer');
    expect(fake.groupSends.single.replyTo?.msgId, 'wire-1');
    expect(find.text('my answer'), findsOneWidget);
    expect(find.byKey(const Key('reply-draft')), findsNothing);

    // A live group message for this group reloads the DB snapshot.
    history.add(
      _message(
        3,
        'live incoming',
        msgId: 'wire-3',
        peerId: 'group-peer',
        sender: 'Bob',
      ),
    );
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'group_message',
        groupId: 'group-1',
        content: 'live incoming',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('live incoming'), findsOneWidget);
  });

  testWidgets('group session: cancelling reply clears the draft', (
    tester,
  ) async {
    final history = [
      _message(
        1,
        'hello from group',
        msgId: 'wire-1',
        peerId: 'group-peer',
        sender: 'Alice',
      ),
    ];
    final fake = FakeNodeApi()..loadGroupMessagesOverride = (_, _) => history;
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'wire-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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
    expect(fake.groupSends, isEmpty);
  });

  testWidgets('group session: select and copy message to clipboard', (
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

    final history = <MobileGroupMessage>[
      _message(
        1,
        'hello group',
        sent: true,
        msgId: 'grp-copy-1',
        peerId: 'self',
        sender: 'Me',
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    fake.formatTimeHhmmOverride = (_) => '10:00';
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, contains('hello group'));
    expect(find.byTooltip('Copy'), findsNothing);
  });

  testWidgets('group session: copy includes attachment chip', (tester) async {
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

    final history = <MobileGroupMessage>[
      MobileGroupMessage(
        id: 1,
        content: '',
        msgId: 'grp-copy-att',
        peerId: 'self',
        sent: true,
        confirmed: false,
        edited: false,
        senderNickname: 'Me',
        replyTo: null,
        createdAt: '2026-01-01 10:00:00',
        reactions: const [],
        attachment: const MobileAttachment(
          fileId: 'abc123',
          name: 'notes.txt',
          size: 2048,
          sizeLabel: '2 KiB',
          chip: '[file] notes.txt (2 KiB)',
          mime: 'text/plain',
        ),
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    fake.formatTimeHhmmOverride = (_) => '10:00';
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, contains('[file] notes.txt (2 KiB)'));
    expect(find.byTooltip('Copy'), findsNothing);
  });

  testWidgets('group session: copy includes reply quote', (tester) async {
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

    final history = <MobileGroupMessage>[
      _message(
        1,
        'reply body',
        sent: true,
        msgId: 'grp-copy-reply',
        peerId: 'self',
        sender: 'Me',
        replyTo: const ReplyRef(msgId: 'm0', sender: 'Alice', preview: 'hi'),
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    fake.formatTimeHhmmOverride = (_) => '10:00';
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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

  testWidgets(
    'group session: copy failure shows snackbar and clears selection',
    (tester) async {
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async => null,
      );
      addTearDown(
        () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
      );

      final history = <MobileGroupMessage>[
        _message(
          1,
          'hello group',
          sent: true,
          confirmed: false,
          msgId: 'grp-copy-1',
          peerId: 'self',
          sender: 'Me',
        ),
      ];
      final fake = FakeNodeApi();
      fake.loadGroupMessagesOverride = (_, _) =>
          List<MobileGroupMessage>.from(history);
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
        MaterialApp(
          home: GroupChatScreen(group: _group(), serviceRunning: true),
        ),
      );
      await tester.pumpAndSettle();

      _selectMessage(tester, 0);
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('Copy'));
      await tester.pumpAndSettle();

      expect(find.text('Failed to copy messages'), findsOneWidget);
      expect(find.byTooltip('Copy'), findsNothing);
    },
  );

  testWidgets('group session: incoming while scrolled up shows the unread '
      'banner and jumping clears it', (tester) async {
    final history = [
      for (var i = 0; i < 40; i++)
        _message(
          i + 1,
          'history $i',
          msgId: 'wire-$i',
          peerId: 'group-peer',
          sender: 'Alice',
        ),
    ];
    final fake = FakeNodeApi()..loadGroupMessagesOverride = (_, _) => history;
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    // Scroll up, away from the tail.
    await tester.drag(
      find.byType(SingleChildScrollView).first,
      const Offset(0, 600),
    );
    await tester.pumpAndSettle();

    history.add(
      _message(
        41,
        'while away',
        msgId: 'wire-40',
        peerId: 'group-peer',
        sender: 'Bob',
      ),
    );
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'group_message',
        groupId: 'group-1',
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
  });

  testWidgets('a reply draft still targets its row after a live reload', (
    tester,
  ) async {
    final history = [
      _message(
        1,
        'original',
        msgId: 'wire-1',
        peerId: 'group-peer',
        sender: 'Alice',
      ),
    ];
    final fake = FakeNodeApi()..loadGroupMessagesOverride = (_, _) => history;
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'wire-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingGroupOverride = (groupId, content, replyTo) =>
        _message(2, content, sent: true, replyTo: replyTo);
    nodeApi = fake;
    startEventPolling();
    addTearDown(stopEventPolling);

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();

    // The snapshot gains an older row, shifting the replied-to index.
    history.insert(
      0,
      _message(
        0,
        'older',
        msgId: 'wire-0',
        peerId: 'group-peer',
        sender: 'Bob',
      ),
    );
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'group_message',
        groupId: 'group-1',
        content: 'older',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField), 'still a reply');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();
    expect(fake.groupSends.single.replyTo?.msgId, 'wire-1');
  });

  testWidgets('group send failure shows snackbar and keeps composer text', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        _message(
          1,
          'hello',
          msgId: 'wire-1',
          peerId: 'group-peer',
          sender: 'Alice',
        ),
      ];
    fake.saveOutgoingGroupOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField), 'unsent');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to send group message: Exception: boom'),
      findsOneWidget,
    );
    // Composer text is preserved for retry.
    expect(find.widgetWithText(TextField, 'unsent'), findsOneWidget);
    // No sent bubble was added (only the text field shows "unsent").
    expect(find.text('unsent'), findsOneWidget);
  });

  testWidgets('group send failure keeps reply draft and composer text', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        _message(
          1,
          'hello from group',
          msgId: 'wire-1',
          peerId: 'group-peer',
          sender: 'Alice',
        ),
      ];
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'wire-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingGroupOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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

    expect(
      find.text('Failed to send group message: Exception: boom'),
      findsOneWidget,
    );
    expect(find.widgetWithText(TextField, 'unsent reply'), findsOneWidget);
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.text('unsent reply'), findsOneWidget);
  });

  testWidgets('group attachment send failure shows snackbar', (tester) async {
    final previousPick = pickFileOverride;
    pickFileOverride = () async =>
        const PickedAttachment(path: '/tmp/fake.txt', name: 'fake.txt');
    addTearDown(() => pickFileOverride = previousPick);

    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        _message(
          1,
          'hello',
          msgId: 'wire-1',
          peerId: 'group-peer',
          sender: 'Alice',
        ),
      ];
    fake.saveOutgoingGroupOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to send group attachment: Exception: boom'),
      findsOneWidget,
    );
    expect(find.textContaining('fake.txt'), findsNothing);
  });

  testWidgets('group attachment send failure keeps reply draft', (
    tester,
  ) async {
    final previousPick = pickFileOverride;
    pickFileOverride = () async =>
        const PickedAttachment(path: '/tmp/fake.txt', name: 'fake.txt');
    addTearDown(() => pickFileOverride = previousPick);

    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        _message(
          1,
          'hello',
          msgId: 'wire-1',
          peerId: 'group-peer',
          sender: 'Alice',
        ),
      ];
    fake.replyDraftOverride = (msgId, sender, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? 'wire-1',
          sender: sender ?? 'Alice',
          preview: content,
        );
    fake.saveOutgoingGroupOverride = (_, _, _) {
      throw Exception('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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
      find.text('Failed to send group attachment: Exception: boom'),
      findsOneWidget,
    );
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.textContaining('fake.txt'), findsNothing);
  });

  testWidgets('group session: attach and send file adds message', (
    tester,
  ) async {
    final previousPick = pickFileOverride;
    pickFileOverride = () async =>
        const PickedAttachment(path: '/tmp/fake.txt', name: 'fake.txt');
    addTearDown(() => pickFileOverride = previousPick);

    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => const <MobileGroupMessage>[];
    fake.saveOutgoingGroupOverride = (groupId, content, replyTo) =>
        _message(1, content, sent: true, msgId: 'grp-file-1', peerId: 'self');
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pumpAndSettle();

    expect(fake.groupSends, hasLength(1));
    expect(fake.groupSends.single.groupId, 'group-1');
    expect(
      find.textContaining('Failed to send group attachment'),
      findsNothing,
    );
  });

  testWidgets(
    'group session: delete selected sent message removes it locally',
    (tester) async {
      final history = <MobileGroupMessage>[
        _message(
          1,
          'delete me',
          sent: true,
          confirmed: false,
          msgId: 'grp-del-1',
          peerId: 'self',
        ),
      ];
      final fake = FakeNodeApi();
      fake.loadGroupMessagesOverride = (_, _) =>
          List<MobileGroupMessage>.from(history);
      fake.deleteMessageOverride = (messageId, isGroup) async {
        expect(messageId, 1);
        expect(isGroup, isTrue);
        history.removeWhere((m) => m.id == messageId);
      };
      nodeApi = fake;

      await tester.pumpWidget(
        MaterialApp(
          home: GroupChatScreen(group: _group(), serviceRunning: true),
        ),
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
      expect(
        fake.calls.where((c) => c.method == 'deleteMessage'),
        hasLength(1),
      );
    },
  );

  testWidgets('group session: select and copy message to clipboard', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) => [
      _message(
        1,
        'hello group',
        msgId: 'grp-1',
        peerId: 'peer-1',
        sender: 'Alice',
      ),
    ];
    fake.formatTimeHhmmOverride = (_) => '12:00';
    nodeApi = fake;

    String? clipboardText;
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        final args = call.arguments as Map;
        clipboardText = args['text'] as String?;
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(clipboardText, isNotNull);
    expect(clipboardText, contains('hello group'));
  });

  testWidgets('group session: cancelling delete keeps the message', (
    tester,
  ) async {
    final history = <MobileGroupMessage>[
      _message(
        1,
        'keep group',
        sent: true,
        msgId: 'grp-keep-1',
        peerId: 'self',
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Delete sent messages on this device'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();

    expect(fake.calls.where((c) => c.method == 'deleteMessage'), isEmpty);
    expect(find.text('keep group'), findsOneWidget);
  });

  testWidgets('group session: incoming-only selection cannot delete', (
    tester,
  ) async {
    final history = <MobileGroupMessage>[
      _message(
        1,
        'incoming group only',
        sent: false,
        msgId: 'grp-incoming-1',
        peerId: 'peer-remote',
      ),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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
    expect(find.text('incoming group only'), findsOneWidget);
  });

  testWidgets('group session: edit selected sent message updates it locally', (
    tester,
  ) async {
    final history = <MobileGroupMessage>[
      _message(1, 'original', sent: true, msgId: 'grp-edit-1', peerId: 'self'),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    fake.editMessageOverride = (messageId, isGroup, content) async {
      expect(messageId, 1);
      expect(isGroup, isTrue);
      expect(content, 'fixed');
    };
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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

  testWidgets('group session: empty local edit is rejected with a notice', (
    tester,
  ) async {
    final history = <MobileGroupMessage>[
      _message(1, 'original', sent: true, msgId: 'grp-edit-2', peerId: 'self'),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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

  testWidgets('group session: cancelling edit keeps the original message', (
    tester,
  ) async {
    final history = <MobileGroupMessage>[
      _message(1, 'original', sent: true, msgId: 'grp-edit-3', peerId: 'self'),
    ];
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) =>
        List<MobileGroupMessage>.from(history);
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(home: GroupChatScreen(group: _group(), serviceRunning: true)),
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
}
