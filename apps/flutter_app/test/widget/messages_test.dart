// Widget tests for the shared message UI: the delivery-receipt tick (a bubble
// shows `Icons.done_all` only for our own acknowledged messages, and both the
// broadcast tab and an open DM screen flip the flag on a live `receipt` event)
// and the per-message round-trip latency the TUI already renders inline.

import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag/quality.dart'
    show PeerQuality;
import 'package:p2p_app_flutter/src/rust/reactions.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/screens/dm_chat.dart';
import 'package:p2p_app_flutter/src/screens/group_chat.dart';
import 'package:p2p_app_flutter/src/screens/home.dart';
import 'package:p2p_app_flutter/src/util/chat_placeholders.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';
import 'package:p2p_app_flutter/src/screens/peer_info.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart'
    show PickedAttachment, openRemoteUrlOverride, pickFileOverride;
import 'package:p2p_app_flutter/src/util/event_bus.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';

import '../helpers/fake_node_api.dart';

/// Rust-built attachment descriptor carried by a live message event.
const MobileAttachment liveAttachment = MobileAttachment(
  fileId: 'abc123',
  name: 'notes.txt',
  size: 2048,
  sizeLabel: '2 KiB',
  chip: '[file] notes.txt (2 KiB)',
  mime: 'text/plain',
);

ChatMessage chatMessage({
  int id = 1,
  String content = 'hello',
  String? peerId,
  String? msgId = 'm1',
  bool sent = true,
  bool confirmed = false,
  bool edited = false,
  bool encrypted = false,
  String? senderNickname,
  String? latency,
  ReplyRef? replyTo,
  MobileAttachment? attachment,
  List<ReactionSummary> reactions = const [],
}) => ChatMessage(
  id: id,
  content: content,
  peerId: peerId,
  origin: ChatMessageOrigin(isBroadcast: peerId == null, sent: sent),
  targetPeer: null,
  msgId: msgId,
  replyTo: replyTo,
  sentAt: '10:00',
  createdAt: '2026-01-01 10:00:00',
  senderNickname: senderNickname,
  attachment: attachment,
  encrypted: encrypted,
  confirmed: confirmed,
  edited: edited,
  latency: latency,
  reactions: reactions,
);

/// A broadcast authored by a peer (incoming), as `loadBroadcastMessages`
/// returns it: `isBroadcast: true` with the sender in `peerId`.
ChatMessage broadcastMessage({
  required int id,
  required String content,
  required String peerId,
  required String msgId,
  String? senderNickname,
}) => ChatMessage(
  id: id,
  content: content,
  peerId: peerId,
  origin: const ChatMessageOrigin(isBroadcast: true, sent: false),
  targetPeer: null,
  msgId: msgId,
  replyTo: null,
  sentAt: '10:00',
  createdAt: '2026-01-01 10:00:00',
  senderNickname: senderNickname,
  attachment: null,
  encrypted: false,
  confirmed: false,
  edited: false,
  latency: null,
  reactions: const [],
);

MobilePeerRecord peerRecord({
  String peerId = 'peer-abc',
  String displayName = 'Alice',
  String? localNickname,
}) => MobilePeerRecord(
  peerId: peerId,
  firstSeen: '',
  lastSeen: '',
  displayName: displayName,
  localNickname: localNickname,
  nickname: null,
);

MobileGroup groupRecord() => MobileGroup(
  groupId: 'group-1',
  displayName: 'Test group',
  memberCount: 2,
  isPrivate: false,
);

/// Enter selection mode through the same mixin method the bubble's double-tap
/// calls. Driving the recognizer with synthetic pointer events is brittle in
/// widget tests, and the action under test is the delete flow, not the gesture.
void _selectMessage(WidgetTester tester, Type screenType, int index) {
  if (screenType == HomeScreen) {
    // The shell owns its selection handler as a private method; drive the
    // bubble's real callback instead of reaching into the State.
    tester
        .widget<MessageBubble>(find.byType(MessageBubble).at(index))
        .onDoubleTap!
        .call();
    return;
  }
  final state = tester.state(find.byType(screenType));
  (state as dynamic).onBubbleDoubleTap(index);
}

/// Capture Clipboard.setData without a platform plugin.
List<String> _mockClipboard(WidgetTester tester) {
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
  return copied;
}

void main() {
  test('unread banner label formats singular and plural', () async {
    final api = FakeNodeApi();
    expect(await api.unreadCountLabel(count: 1), '1 new message');
    expect(await api.unreadCountLabel(count: 2), '2 new messages');
    expect(await api.unreadCountLabel(count: 0), isNull);
  });

  // The node transport, event bus and URL opener are globals; leaving any of
  // them patched would leak into the next test (and into the pump of the next
  // screen). Start every test from a clean fake transport.
  final previousNodeApi = nodeApi;
  final previousOpenRemoteUrl = openRemoteUrlOverride;
  setUp(() => nodeApi = FakeNodeApi());
  tearDown(() {
    nodeApi = previousNodeApi;
    setEventSink(null);
    openRemoteUrlOverride = previousOpenRemoteUrl;
  });

  testWidgets('own confirmed bubbles show a delivery tick', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(confirmed: true),
            isOwn: true,
          ),
        ),
      ),
    );
    expect(find.byIcon(Icons.done_all), findsOneWidget);
    expect(find.byIcon(Icons.visibility_outlined), findsNothing);
  });

  testWidgets('own seen bubbles show the seen eye beside the tick', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(confirmed: true),
            isOwn: true,
            seen: true,
          ),
        ),
      ),
    );
    expect(find.byIcon(Icons.done_all), findsOneWidget);
    expect(find.byIcon(Icons.visibility_outlined), findsOneWidget);
  });

  testWidgets('incoming seen bubbles never show the seen eye', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(confirmed: true, peerId: 'peer-abc'),
            isOwn: false,
            seen: true,
          ),
        ),
      ),
    );
    expect(find.byIcon(Icons.visibility_outlined), findsNothing);
  });

  testWidgets('image attachments render a thumbnail above the chip', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..resolveAttachmentLocationOverride = (_) => '/tmp/photo.png';
    nodeApi = fake;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(
              attachment: const MobileAttachment(
                fileId: 'img-1',
                name: 'photo.png',
                size: 4096,
                sizeLabel: '4 KiB',
                chip: '[file] photo.png (4 KiB)',
                mime: 'image/png',
              ),
            ),
            isOwn: true,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    // The chip stays; the thumbnail widget is attempted above it (a missing
    // file degrades to an empty box, never an error surface).
    expect(find.text('[file] photo.png (4 KiB)'), findsOneWidget);
    expect(find.byType(Image), findsOneWidget);
  });

  testWidgets('non-image attachments never attempt a thumbnail', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    nodeApi = fake;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(attachment: liveAttachment),
            isOwn: true,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('[file] notes.txt (2 KiB)'), findsOneWidget);
    expect(find.byType(Image), findsNothing);
    expect(
      fake.calls.where((c) => c.method == 'resolveAttachmentLocation'),
      isEmpty,
    );
  });

  testWidgets('unconfirmed and incoming bubbles show no tick', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              MessageBubble(
                message: chatMessage(confirmed: false),
                isOwn: true,
              ),
              // Even a *confirmed* incoming message never shows our tick.
              MessageBubble(
                message: chatMessage(
                  id: 2,
                  peerId: 'peer-abc',
                  confirmed: true,
                ),
                isOwn: false,
              ),
            ],
          ),
        ),
      ),
    );
    expect(find.byIcon(Icons.done_all), findsNothing);
  });

  testWidgets('only sealed DMs show the end-to-end lock marker', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              MessageBubble(
                message: chatMessage(encrypted: true),
                isOwn: false,
              ),
              MessageBubble(
                message: chatMessage(id: 2, encrypted: false),
                isOwn: false,
              ),
            ],
          ),
        ),
      ),
    );
    expect(find.byIcon(Icons.lock), findsOneWidget);
  });

  testWidgets('an edited bubble shows the canonical local-edit marker', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              MessageBubble(message: chatMessage(edited: true), isOwn: true),
              MessageBubble(message: chatMessage(id: 2), isOwn: true),
            ],
          ),
        ),
      ),
    );
    expect(find.byKey(const Key('edited-marker')), findsOneWidget);
    expect(find.text('(edited)'), findsOneWidget);
  });

  testWidgets('Edit updates one sent message locally and shows its marker', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(id: 7, content: 'original', msgId: 'dm-1'),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('edit-action')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('edit-message-field')), findsOneWidget);
    final controller = tester
        .widget<TextField>(find.byKey(const Key('edit-message-field')))
        .controller!;
    expect(controller.text, 'original');
    expect(find.text('Message'), findsOneWidget);
    await tester.enterText(
      find.byKey(const Key('edit-message-field')),
      'fixed',
    );
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();

    expect(fake.calls.where((c) => c.method == 'editMessage'), hasLength(1));
    expect(find.text('fixed'), findsOneWidget);
    expect(find.byKey(const Key('edited-marker')), findsOneWidget);
    // The prompt owns the controller for the route's lifetime: touching it
    // after the dialog closes must fail rather than silently leak. (`.text`
    // still reads the last value after dispose; `addListener` checks state.)
    expect(
      () => controller.addListener(() {}),
      throwsA(
        isA<FlutterError>().having(
          (error) => error.toString(),
          'message',
          contains('was used after being disposed'),
        ),
      ),
    );
  });

  testWidgets('an empty local edit is rejected with a notice', (tester) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(id: 7, content: 'original', msgId: 'dm-1'),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('edit-action')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('edit-message-field')), '');
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('edit-message-field')), findsNothing);
    expect(find.text('Message body cannot be empty'), findsOneWidget);
    expect(fake.calls.where((c) => c.method == 'editMessage'), isEmpty);
  });

  testWidgets('Edit is hidden for incoming messages', (tester) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 7,
          content: 'incoming',
          peerId: 'peer-abc',
          msgId: 'dm-1',
          sent: false,
          confirmed: false,
          senderNickname: 'Alice',
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('edit-action')), findsNothing);
  });

  testWidgets('a receipt event ticks the acknowledged DM', (tester) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [chatMessage(msgId: 'dm-1')];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    // Resolve the async history load.
    await tester.pump();
    await tester.pump();
    expect(find.byIcon(Icons.done_all), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'receipt',
        peerId: 'peer-abc',
        encrypted: false,
        msgId: 'dm-1',
      ),
    );
    await tester.pump();
    expect(find.byIcon(Icons.done_all), findsOneWidget);
  });

  testWidgets('an incoming typing event shows and expires the indicator', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pump();
    await tester.pump();
    expect(find.byKey(const Key('peer-typing')), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'typing',
        peerId: 'peer-abc',
        content: 'start',
        encrypted: false,
      ),
    );
    await tester.pump();
    expect(find.byKey(const Key('peer-typing')), findsOneWidget);

    // The frontend-only TTL clears a stale indicator without a stop signal.
    await tester.pump(const Duration(seconds: 3));
    await tester.pump();
    expect(find.byKey(const Key('peer-typing')), findsNothing);
  });

  testWidgets('composer edits send throttled typing starts and stops', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [];
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        chatMessage(id: 9, content: content);
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pump();
    await tester.pump();

    final composer = find.byType(TextField);
    await tester.enterText(composer, 'h');
    await tester.pump();
    await tester.enterText(composer, 'hi');
    await tester.pump();
    expect(fake.typingSends.map((signal) => signal.isTyping).toList(), [
      true,
    ], reason: 'rapid edits are throttled');

    await tester.enterText(composer, '');
    await tester.pump();
    await tester.enterText(composer, 'hey');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(fake.typingSends.map((signal) => signal.isTyping).toList(), [
      true,
      false,
      true,
      false,
    ]);
    expect(
      fake.typingSends.every((signal) => signal.peerId == 'peer-abc'),
      isTrue,
    );
  });

  testWidgets('multiline composer sends the whole body with line breaks', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [];
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        chatMessage(id: 10, content: content);
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pump();
    await tester.pump();

    final composer = find.byType(TextField);
    final field = tester.widget<TextField>(composer);
    expect(
      field.maxLines,
      isNull,
      reason: 'the field grows with the body instead of clipping at line one',
    );
    expect(field.minLines, 1, reason: 'starts compact at one line');
    expect(
      field.textInputAction,
      TextInputAction.newline,
      reason: 'return inserts a line break; the send button is the send action',
    );

    const body = 'first line\nsecond line\nthird line';
    await tester.enterText(composer, body);
    await tester.pump();
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(fake.dmSends, hasLength(1));
    expect(fake.dmSends.single.content, body);
  });

  testWidgets('failed DM send shows feedback and keeps the draft', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [];
    fake.saveOutgoingDmOverride = (_, _, _) =>
        throw StateError('database unavailable');
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pump();
    await tester.pump();

    final composer = find.byType(TextField);
    await tester.enterText(composer, 'keep this message');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to send DM: Bad state: database unavailable'),
      findsOneWidget,
    );
    expect(
      tester.widget<TextField>(composer).controller?.text,
      'keep this message',
    );
    expect(fake.dmSends.single.content, 'keep this message');
  });

  testWidgets('failed DM file picker shows visible feedback', (tester) async {
    final fake = FakeNodeApi()..loadDmMessagesOverride = (_, _) => [];
    nodeApi = fake;
    pickFileOverride = () async => throw Exception('picker unavailable');
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pump();
    await tester.pump();
    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to send DM attachment: Exception: picker unavailable'),
      findsOneWidget,
    );
    expect(fake.dmSends, isEmpty);
  });

  testWidgets('failed group send shows feedback and keeps the draft', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) => [];
    fake.saveOutgoingGroupOverride = (_, _, _) =>
        throw StateError('database unavailable');
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(group: groupRecord(), serviceRunning: true),
      ),
    );
    await tester.pump();
    await tester.pump();

    final composer = find.byType(TextField);
    await tester.enterText(composer, 'keep this group message');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(
      find.text(
        'Failed to send group message: Bad state: database unavailable',
      ),
      findsOneWidget,
    );
    expect(
      tester.widget<TextField>(composer).controller?.text,
      'keep this group message',
    );
    expect(fake.groupSends.single.content, 'keep this group message');
  });

  testWidgets('failed group file picker shows visible feedback', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) => [];
    nodeApi = fake;
    pickFileOverride = () async => throw Exception('picker unavailable');
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(group: groupRecord(), serviceRunning: true),
      ),
    );
    await tester.pump();
    await tester.pump();
    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pumpAndSettle();

    expect(
      find.text(
        'Failed to send group attachment: Exception: picker unavailable',
      ),
      findsOneWidget,
    );
    expect(fake.groupSends, isEmpty);
  });

  testWidgets('a bubble renders every line of a multiline body', (
    tester,
  ) async {
    const body = 'line one\nline two\nline three';
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(message: chatMessage(content: body), isOwn: true),
        ),
      ),
    );

    final bodyText = find.text(body);
    expect(bodyText, findsOneWidget);
    final text = tester.widget<Text>(bodyText);
    expect(
      text.maxLines,
      isNull,
      reason: 'no single-line clamp — the bubble grows vertically',
    );
    expect(text.overflow, isNull);
  });

  testWidgets('a receipt for an unknown id leaves the DM untouched', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [chatMessage(msgId: 'dm-1')];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pump();
    await tester.pump();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'receipt',
        peerId: 'peer-abc',
        encrypted: false,
        msgId: 'someone-elses-message',
      ),
    );
    await tester.pump();
    expect(find.byIcon(Icons.done_all), findsNothing);
  });

  test('a receipt match skips inbound rows echoing an outgoing wire id', () {
    final messages = [
      chatMessage(
        id: 1,
        peerId: 'peer-abc',
        msgId: 'dm-1',
        sent: false,
        confirmed: false,
        senderNickname: 'Alice',
      ),
      chatMessage(id: 2, msgId: 'dm-1'),
    ];
    expect(confirmedMessageIndex(messages, 'dm-1'), 1);
    expect(confirmedMessageIndex(messages, 'missing'), -1);
  });

  testWidgets('a receipt event ticks the acknowledged broadcast', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..loadBroadcastMessagesOverride = (_) => [chatMessage(msgId: 'bc-1')];
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    // _init resolves status, history, roster and groups asynchronously.
    await tester.pump();
    await tester.pump();
    expect(find.byIcon(Icons.done_all), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'receipt',
        peerId: 'peer-abc',
        encrypted: false,
        msgId: 'bc-1',
      ),
    );
    await tester.pump();
    expect(find.byIcon(Icons.done_all), findsOneWidget);
  });

  testWidgets('cold start shows the DB-backed unread banner', (tester) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..broadcastUnreadCount = 2
      ..unreadCountLabelOverride = (({required int count}) async =>
          'RUST_UNREAD_$count')
      ..loadBroadcastMessagesOverride = (_) => [
        chatMessage(id: 1, msgId: 'old', content: 'old'),
        chatMessage(id: 2, msgId: 'new-1', content: 'new one'),
        chatMessage(id: 3, msgId: 'new-2', content: 'new two'),
      ];
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    // Init chains status -> history -> roster -> groups -> unread count.
    await tester.pump();
    await tester.pump();
    await tester.pump();

    expect(find.text('RUST_UNREAD_2'), findsOneWidget);
    expect(
      fake.calls.map((call) => call.method),
      contains('getBroadcastUnreadCount'),
    );
    expect(fake.calls.where((c) => c.method == 'unreadCountLabel'), isNotEmpty);
    // Showing unread rows must not silently clear the shared marker.
    expect(
      fake.calls.map((call) => call.method),
      isNot(contains('markBroadcastViewed')),
    );
  });

  testWidgets('an incoming bubble renders its live latency', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              MessageBubble(
                message: chatMessage(
                  id: 1,
                  peerId: 'peer-abc',
                  latency: '5ms',
                  senderNickname: 'Alice',
                ),
                isOwn: false,
              ),
              // A message with no measured latency shows none.
              MessageBubble(
                message: chatMessage(id: 2, peerId: 'peer-abc'),
                isOwn: false,
              ),
            ],
          ),
        ),
      ),
    );
    expect(find.text('5ms'), findsOneWidget);
  });

  testWidgets('a live broadcast carries its latency into the chat', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    // (Assignments are separate statements: a `=> []` cascade target would
    // swallow the following `..setter` into the list literal's own cascade.)
    fake.loadBroadcastMessagesOverride = (_) => [];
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
        ) => chatMessage(
          id: 7,
          content: content,
          peerId: peerId,
          msgId: null,
          senderNickname: nickname,
          latency: latency,
          encrypted: encrypted,
        );
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    expect(find.text('12ms'), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'broadcast',
        peerId: 'peer-abc',
        content: 'hi all',
        latency: '12ms',
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();
    expect(find.text('12ms'), findsOneWidget);
  });

  testWidgets('a live broadcast carries its attachment into the chat', (
    tester,
  ) async {
    MobileAttachment? persisted;
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..loadBroadcastMessagesOverride = (_) => [];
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
        ) {
          persisted = attachment;
          return chatMessage(
            id: 7,
            content: content,
            peerId: peerId,
            msgId: msgId,
            attachment: attachment,
            encrypted: encrypted,
          );
        };
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'broadcast',
        peerId: 'peer-abc',
        content: '',
        msgId: 'broadcast-attachment',
        attachment: liveAttachment,
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(persisted?.fileId, 'abc123');
    expect(find.text('[file] notes.txt (2 KiB)'), findsOneWidget);
  });

  testWidgets('reply quote header is canonicalized in the bubble', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(
              id: 1,
              content: 'reply body',
              msgId: 'm1',
              replyTo: const ReplyRef(
                msgId: 'src',
                sender: 'Ali  ce',
                preview: 'hello\nworld',
              ),
            ),
            isOwn: false,
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('quote-header')), findsOneWidget);
    expect(find.text('↳ Ali ce: hello world'), findsOneWidget);
  });

  test('an attachment-only reply quotes the canonical Rust chip', () async {
    const attachment = MobileAttachment(
      fileId: 'abc123',
      name: 'notes.txt',
      size: 2048,
      sizeLabel: '2 KiB',
      chip: '[file] notes.txt (2 KiB)',
    );
    // The fake mirrors `mobile_api::reply_draft` so these assertions cover the
    // ChatMessage → NodeApi field mapping; the rule itself has Rust unit tests.
    final fake = FakeNodeApi()
      ..replyDraftOverride = (msgId, nickname, peerId, content, att) =>
          ReplyRef(
            msgId: msgId ?? '',
            sender: nickname ?? 'Me',
            preview: att == null
                ? content
                : '${content.trim()} ${att.chip}'.trim(),
          );
    nodeApi = fake;
    final fileOnly = await replyDraftFor(
      chatMessage(
        id: 1,
        content: '',
        peerId: 'peer-abc',
        msgId: 'file-1',
        sent: false,
        confirmed: false,
        senderNickname: 'Alice',
        attachment: attachment,
      ),
    );
    expect(
      fileOnly,
      const ReplyRef(
        msgId: 'file-1',
        sender: 'Alice',
        preview: '[file] notes.txt (2 KiB)',
      ),
    );
    final mixed = await replyDraftFor(
      chatMessage(
        id: 2,
        content: 'see attached',
        peerId: 'peer-abc',
        msgId: 'file-2',
        sent: false,
        confirmed: false,
        senderNickname: 'Alice',
        attachment: attachment,
      ),
    );
    expect(mixed?.preview, 'see attached [file] notes.txt (2 KiB)');
    expect(
      fake.calls.where((call) => call.method == 'replyDraft'),
      hasLength(2),
    );
  });

  test(
    'a reply to our own message freezes the self nickname as sender',
    () async {
      // Rust resolves our outgoing rows' senderNickname to the installed self
      // nickname, and the TUI captures that same `[nickname]` tag in its reply
      // snapshot. Flutter must not freeze the generic "Me" label instead.
      final fake = FakeNodeApi()
        ..replyDraftOverride = (msgId, nickname, peerId, content, att) =>
            ReplyRef(
              msgId: msgId ?? '',
              sender: nickname ?? 'Me',
              preview: content,
            );
      nodeApi = fake;
      final draft = await replyDraftFor(
        chatMessage(
          id: 1,
          content: 'my earlier note',
          peerId: null,
          msgId: 'own-1',
          senderNickname: 'Alice (abc)',
        ),
      );
      expect(draft?.sender, 'Alice (abc)');
      // Rows without a resolved nickname still fall back to "Me".
      expect(
        (await replyDraftFor(chatMessage(id: 2, msgId: 'own-2')))?.sender,
        'Me',
      );
    },
  );

  testWidgets('a reply bubble renders the canonical quoted header', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              MessageBubble(
                message: chatMessage(
                  id: 1,
                  peerId: 'peer-abc',
                  content: 'the answer',
                  senderNickname: 'Alice',
                  replyTo: const ReplyRef(
                    msgId: 'm0',
                    sender: 'Bob',
                    preview: 'the original question',
                  ),
                ),
                isOwn: false,
              ),
              MessageBubble(
                message: chatMessage(id: 2, content: 'no quote'),
                isOwn: true,
              ),
            ],
          ),
        ),
      ),
    );
    expect(find.text('↳ Bob: the original question'), findsOneWidget);
    expect(find.byKey(const Key('quote-header')), findsOneWidget);
  });

  testWidgets('a live broadcast carries its reply snapshot into the chat', (
    tester,
  ) async {
    const quote = ReplyRef(
      msgId: 'quoted-wire-id',
      sender: 'Bob',
      preview: 'an earlier broadcast',
    );
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..loadBroadcastMessagesOverride = (_) => [];
    String? seenMsgId;
    ReplyRef? seenReply;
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
        ) {
          seenMsgId = msgId;
          seenReply = replyTo;
          return chatMessage(
            id: 7,
            content: content,
            peerId: peerId,
            msgId: msgId,
            replyTo: replyTo,
            latency: latency,
            encrypted: encrypted,
          );
        };
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    fake.deliverEvent(
      SwarmEventJson(
        eventType: 'broadcast',
        peerId: 'peer-abc',
        content: 'this answers Bob',
        msgId: 'new-wire-id',
        replyTo: quote,
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(seenMsgId, 'new-wire-id');
    expect(seenReply, quote);
    expect(find.text('↳ Bob: an earlier broadcast'), findsOneWidget);
  });

  testWidgets('a DM screen shows only the open peer\'s broadcasts as context', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [
      chatMessage(
        id: 1,
        content: 'private hello',
        peerId: 'peer-abc',
        sent: false,
        confirmed: false,
      ),
    ];
    fake.loadBroadcastMessagesOverride = (_) => [
      broadcastMessage(
        id: 10,
        content: 'public from Alice',
        peerId: 'peer-abc',
        msgId: 'bc-alice',
        senderNickname: 'Alice',
      ),
      broadcastMessage(
        id: 11,
        content: 'public from someone else',
        peerId: 'peer-other',
        msgId: 'bc-other',
      ),
    ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('dm-broadcast-pane')), findsOneWidget);
    expect(find.text('Broadcast from Alice'), findsOneWidget);
    expect(find.text('public from Alice'), findsOneWidget);
    expect(find.text('public from someone else'), findsNothing);
    // The DM thread still renders below the context pane.
    expect(find.text('private hello'), findsOneWidget);
  });

  testWidgets(
    'a live broadcast from the open peer is mirrored without being persisted twice',
    (tester) async {
      final forwarded = <SwarmEventJson>[];
      setEventSink(forwarded.add);
      final fake = FakeNodeApi();
      fake.loadDmMessagesOverride = (_, _) => [];
      fake.loadBroadcastMessagesOverride = (_) => [];
      nodeApi = fake;
      startEventPolling();

      await tester.pumpWidget(
        MaterialApp(
          home: DmChatScreen(peer: peerRecord(), serviceRunning: true),
        ),
      );
      await tester.pumpAndSettle();

      fake.deliverEvent(
        const SwarmEventJson(
          eventType: 'broadcast',
          peerId: 'peer-abc',
          content: 'live public hello',
          msgId: 'bc-live',
          encrypted: false,
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('live public hello'), findsOneWidget);
      // The DM screen never persists broadcasts itself (home owns that via the
      // forwarded sink), so there is exactly one persistence path.
      expect(
        fake.calls.where((c) => c.method == 'saveIncomingMessage'),
        isEmpty,
      );
      // The event is still forwarded so the broadcast tab underneath stays live.
      expect(forwarded, hasLength(1));
      expect(forwarded.single.eventType, 'broadcast');
    },
  );

  testWidgets('a live reaction refreshes the DM broadcast-context chips', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [];
    fake.loadBroadcastMessagesOverride = (_) => [
      broadcastMessage(
        id: 10,
        content: 'public from Alice',
        peerId: 'peer-abc',
        msgId: 'bc-rx',
        senderNickname: 'Alice',
      ),
    ];
    fake.getReactionsOverride = (msgId) async => const [
      ReactionSummary(emoji: '🎉', count: 3, mine: false),
    ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    expect(find.text('🎉 3'), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'reaction',
        peerId: 'peer-abc',
        encrypted: false,
        msgId: 'bc-rx',
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(find.text('🎉 3'), findsOneWidget);
  });

  testWidgets('the reply action builds a draft and a DM send forwards it', (
    tester,
  ) async {
    const expected = ReplyRef(
      msgId: 'dm-1',
      sender: 'Alice',
      preview: 'hi there',
    );
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 1,
          content: 'hi there',
          peerId: 'peer-abc',
          msgId: 'dm-1',
          senderNickname: 'Alice',
          sent: false,
          confirmed: false,
        ),
      ];
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        chatMessage(id: 2, content: content, msgId: 'dm-2', replyTo: replyTo);
    fake.replyDraftOverride = (msgId, nickname, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? '',
          sender: nickname ?? 'Me',
          preview: content,
        );
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-action')), findsNothing);

    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-action')), findsOneWidget);
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.text('↳ Alice: hi there'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'answering');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(fake.dmSends, hasLength(1));
    expect(fake.dmSends.single.content, 'answering');
    expect(fake.dmSends.single.replyTo, expected);
    // The quote stays on the sent bubble, but the compose affordance is gone.
    expect(find.byKey(const Key('reply-draft')), findsNothing);
  });

  testWidgets('Reply is hidden for a selected row with an empty wire id', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 1,
          content: 'no stable id',
          peerId: 'peer-abc',
          msgId: '',
          sent: false,
          confirmed: false,
          senderNickname: 'Alice',
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('reply-action')), findsNothing);
  });

  testWidgets('cancelling selection keeps the draft; cancel reply drops it', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(id: 1, msgId: 'dm-1', senderNickname: 'Alice'),
      ];
    fake.replyDraftOverride = (msgId, nickname, peerId, content, attachment) =>
        ReplyRef(
          msgId: msgId ?? '',
          sender: nickname ?? 'Me',
          preview: content,
        );
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('cancel-selection')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.tap(find.byKey(const Key('reply-cancel')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply-draft')), findsNothing);
    expect(fake.dmSends, isEmpty);
  });

  testWidgets('selection copy labels own rows and peers canonically', (
    tester,
  ) async {
    final copied = _mockClipboard(tester);
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(id: 1, content: 'mine', msgId: 'dm-1'),
        chatMessage(
          id: 2,
          content: 'theirs',
          peerId: '1234567890abcdef',
          sent: false,
          confirmed: false,
          msgId: 'dm-2',
        ),
        chatMessage(
          id: 3,
          content: 'named',
          peerId: 'peer-abc',
          sent: false,
          confirmed: false,
          msgId: 'dm-3',
          senderNickname: 'Alice',
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    for (var i = 0; i < 3; i++) {
      _selectMessage(tester, DmChatScreen, i);
    }
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.copy));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(
      copied.single,
      'Me\nmine\n10:00\n\n'
      '90abcdef\ntheirs\n10:00\n\n'
      'Alice\nnamed\n10:00\n',
    );
  });

  testWidgets('selection copy includes reply quote header', (tester) async {
    final copied = _mockClipboard(tester);
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 1,
          content: 'reply body',
          msgId: 'dm-1',
          replyTo: const ReplyRef(msgId: 'm0', sender: 'Alice', preview: 'hi'),
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.copy));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, 'Me\n↳ Alice: hi\nreply body\n10:00\n');
  });

  testWidgets('broadcast selection copy includes reply quote header', (
    tester,
  ) async {
    final copied = _mockClipboard(tester);
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      );
    fake.formatTimeHhmmOverride = (_) => '12:00';
    fake.loadBroadcastMessagesOverride = (_) => [
      chatMessage(
        id: 1,
        msgId: 'bc-1',
        content: 'reply body',
        replyTo: const ReplyRef(msgId: 'm0', sender: 'Alice', preview: 'hi'),
      ),
    ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pumpAndSettle();

    _selectMessage(tester, HomeScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, contains('↳ Alice: hi'));
    expect(copied.single, contains('reply body'));
  });

  testWidgets('broadcast selection copy includes attachment chip', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      );
    fake.formatTimeHhmmOverride = (_) => '12:00';
    fake.loadBroadcastMessagesOverride = (_) => [
      chatMessage(
        id: 1,
        msgId: 'bc-att',
        content: '',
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
    nodeApi = fake;
    final copied = _mockClipboard(tester);

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    _selectMessage(tester, HomeScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, contains('[file] notes.txt (2 KiB)'));
    expect(find.byTooltip('Copy'), findsNothing);
  });

  testWidgets('broadcast copy failure shows snackbar and clears selection', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      );
    fake.formatTimeHhmmOverride = (_) => '12:00';
    fake.loadBroadcastMessagesOverride = (_) => [
      chatMessage(id: 1, msgId: 'old', content: 'old broadcast'),
    ];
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
    _mockClipboard(tester);

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    _selectMessage(tester, HomeScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(find.text('Failed to copy messages'), findsOneWidget);
    expect(find.byTooltip('Copy'), findsNothing);
  });

  testWidgets('selection copy includes edited marker', (tester) async {
    final copied = _mockClipboard(tester);
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(id: 1, content: 'fixed', msgId: 'dm-1', edited: true),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.copy));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, 'Me\nfixed (edited)\n10:00\n');
  });

  testWidgets('selection copy includes attachment chip', (tester) async {
    final copied = _mockClipboard(tester);
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 1,
          content: '',
          msgId: 'dm-1',
          attachment: liveAttachment,
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.copy));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, 'Me\n[file] notes.txt (2 KiB)\n10:00\n');
  });

  testWidgets('selection copy includes reply quote and edited marker', (
    tester,
  ) async {
    final copied = _mockClipboard(tester);
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 1,
          content: 'fixed reply',
          msgId: 'dm-1',
          edited: true,
          replyTo: const ReplyRef(msgId: 'm0', sender: 'Alice', preview: 'hi'),
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.copy));
    await tester.pumpAndSettle();

    expect(copied, hasLength(1));
    expect(copied.single, 'Me\n↳ Alice: hi\nfixed reply (edited)\n10:00\n');
  });

  testWidgets('selection delete hides an own DM locally only', (tester) async {
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(id: 7, content: 'mine', msgId: 'dm-7'),
        chatMessage(
          id: 8,
          content: 'theirs',
          peerId: 'peer-abc',
          sent: false,
          confirmed: false,
          msgId: 'dm-8',
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.delete_outline), findsOneWidget);
    await tester.tap(find.byIcon(Icons.delete_outline));
    await tester.pumpAndSettle();

    expect(find.text('Delete message?'), findsOneWidget);
    expect(
      find.textContaining('hides the message only on this device'),
      findsOneWidget,
    );
    await tester.tap(find.text('Delete'));
    await tester.pumpAndSettle();

    final calls = fake.calls.where((c) => c.method == 'deleteMessage').toList();
    expect(calls, hasLength(1));
    expect(calls.single.argument, (messageId: 7, isGroup: false));
    expect(find.text('mine'), findsNothing);
    expect(find.text('theirs'), findsOneWidget);
  });

  testWidgets('cancelling local delete keeps the message', (tester) async {
    final fake = FakeNodeApi()
      ..deleteMessageCancelButtonOverride = () {
        return Future.value('Never mind');
      }
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(id: 9, content: 'keep me', msgId: 'dm-9'),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.delete_outline));
    await tester.pumpAndSettle();
    expect(find.text('Never mind'), findsOneWidget);
    await tester.tap(find.text('Never mind'));
    await tester.pumpAndSettle();

    expect(fake.calls.where((c) => c.method == 'deleteMessage'), isEmpty);
    expect(find.text('keep me'), findsOneWidget);
  });

  testWidgets('group delete marks the tombstone as a group row', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        MobileGroupMessage(
          id: 11,
          content: 'group mine',
          sent: true,
          confirmed: false,
          edited: false,
          createdAt: '2026-01-01 10:00:00',
          reactions: const [],
        ),
      ];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(group: groupRecord(), serviceRunning: true),
      ),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, GroupChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.delete_outline));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Delete'));
    await tester.pumpAndSettle();

    final calls = fake.calls.where((c) => c.method == 'deleteMessage').toList();
    expect(calls, hasLength(1));
    expect(calls.single.argument, (messageId: 11, isGroup: true));
    expect(find.text('group mine'), findsNothing);
  });

  testWidgets('cancelling local group delete keeps the message', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        MobileGroupMessage(
          id: 12,
          content: 'keep group msg',
          sent: true,
          confirmed: false,
          edited: false,
          createdAt: '2026-01-01 10:00:00',
          reactions: const [],
        ),
      ];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(group: groupRecord(), serviceRunning: true),
      ),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, GroupChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.delete_outline));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();

    expect(fake.calls.where((c) => c.method == 'deleteMessage'), isEmpty);
    expect(find.text('keep group msg'), findsOneWidget);
  });

  testWidgets('a group send during a reload survives the stale snapshot', (
    tester,
  ) async {
    final history = MobileGroupMessage(
      id: 1,
      content: 'history row',
      sent: false,
      confirmed: false,
      edited: false,
      createdAt: '2026-01-01 10:00:00',
      reactions: const [],
    );
    final reloadGate = Completer<List<MobileGroupMessage>>();
    var loads = 0;
    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) {
        loads += 1;
        return loads == 1 ? [history] : reloadGate.future;
      }
      ..saveOutgoingGroupOverride = (_, content, _) => MobileGroupMessage(
        id: 2,
        content: content,
        sent: true,
        confirmed: false,
        edited: false,
        createdAt: '2026-01-01 10:01:00',
        reactions: const [],
      );
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(group: groupRecord(), serviceRunning: true),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('history row'), findsOneWidget);

    // An incoming event starts a reload whose DB snapshot is held open.
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'group_message',
        groupId: 'group-1',
        content: 'incoming',
        encrypted: false,
      ),
    );
    await tester.pump();

    // The user sends while that snapshot is still in flight.
    await tester.enterText(find.byType(TextField), 'sent during reload');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();
    expect(find.text('sent during reload'), findsOneWidget);

    // The snapshot predates the send: the live row must not be clobbered.
    reloadGate.complete([history]);
    await tester.pumpAndSettle();
    expect(find.text('history row'), findsOneWidget);
    expect(find.text('sent during reload'), findsOneWidget);
  });

  testWidgets('a live DM carries its attachment into the chat', (tester) async {
    MobileAttachment? persisted;
    final fake = FakeNodeApi()..loadDmMessagesOverride = (_, _) => [];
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
        ) {
          persisted = attachment;
          return chatMessage(
            id: 9,
            content: content,
            peerId: peerId,
            msgId: msgId,
            sent: false,
            confirmed: false,
            attachment: attachment,
            encrypted: encrypted,
          );
        };
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'dm',
        peerId: 'peer-abc',
        content: '',
        msgId: 'dm-attachment',
        attachment: liveAttachment,
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(persisted?.fileId, 'abc123');
    expect(find.text('[file] notes.txt (2 KiB)'), findsOneWidget);
  });

  testWidgets('a sealed live DM keeps its lock flag when persisted', (
    tester,
  ) async {
    bool? persistedEncrypted;
    final fake = FakeNodeApi()..loadDmMessagesOverride = (_, _) => [];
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
        ) {
          persistedEncrypted = encrypted;
          return chatMessage(
            id: 9,
            content: content,
            peerId: peerId,
            msgId: msgId,
            replyTo: replyTo,
            sent: false,
            confirmed: false,
            encrypted: encrypted,
          );
        };
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'dm',
        peerId: 'peer-abc',
        content: 'sealed hello',
        msgId: 'dm-e2e-1',
        encrypted: true,
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(persistedEncrypted, isTrue);
    expect(find.text('sealed hello'), findsOneWidget);
    expect(find.byIcon(Icons.lock), findsOneWidget);
  });

  testWidgets('reaction chips render canonical counts and mine marker', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(
              reactions: const [
                ReactionSummary(emoji: '👍', count: 2, mine: true),
                ReactionSummary(emoji: '🎉', count: 1, mine: false),
              ],
            ),
            isOwn: true,
          ),
        ),
      ),
    );
    expect(find.text('👍 2'), findsOneWidget);
    expect(find.text('🎉 1'), findsOneWidget);
    expect(find.byKey(const Key('reaction-👍')), findsOneWidget);
    expect(find.byKey(const Key('reaction-🎉')), findsOneWidget);
  });

  testWidgets('tapping a reaction chip asks the owning screen to toggle', (
    tester,
  ) async {
    String? toggled;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(
              reactions: const [
                ReactionSummary(emoji: '👍', count: 1, mine: false),
              ],
            ),
            isOwn: true,
            onReact: (emoji) => toggled = emoji,
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('reaction-👍')));
    await tester.pump();
    expect(toggled, '👍');
  });

  testWidgets('the reaction menu offers a Custom entry', (tester) async {
    nodeApi = FakeNodeApi(isRemoteTransport: true);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(),
            isOwn: true,
            onReact: (_) {},
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('add-reaction')));
    await tester.pumpAndSettle();
    expect(find.text('Custom…'), findsOneWidget);
    expect(find.text('👍'), findsOneWidget);
  });

  testWidgets('the quick-reaction palette comes from the Rust-backed API', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..quickReactionsOverride = () async => const ['🔥', '🙌'];
    nodeApi = fake;
    String? toggled;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(),
            isOwn: true,
            onReact: (emoji) => toggled = emoji,
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('add-reaction')));
    await tester.pumpAndSettle();
    expect(find.text('🔥'), findsOneWidget);
    expect(find.text('🙌'), findsOneWidget);
    expect(find.text('👍'), findsNothing);
    expect(fake.calls.where((c) => c.method == 'quickReactions'), hasLength(1));

    await tester.tap(find.text('🔥'));
    await tester.pumpAndSettle();
    expect(toggled, '🔥');
  });

  testWidgets('a valid custom reaction token is forwarded trimmed', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true);
    nodeApi = fake;
    String? toggled;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(),
            isOwn: true,
            onReact: (emoji) => toggled = emoji,
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('add-reaction')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Custom…'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), '  🚀  ');
    await tester.tap(find.text('Add'));
    await tester.pumpAndSettle();
    expect(toggled, '🚀');
    // The dialog trims before validating so the forwarded token is canonical.
    expect(
      fake.calls.where((c) => c.method == 'validateEmoji').single.argument,
      '🚀',
    );
  });

  testWidgets('an invalid custom reaction shows an error and does not react', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..validateEmojiOverride = (_) => Future.value(false);
    nodeApi = fake;
    String? toggled;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(),
            isOwn: true,
            onReact: (emoji) => toggled = emoji,
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('add-reaction')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Custom…'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'nope');
    await tester.tap(find.text('Add'));
    await tester.pumpAndSettle();
    expect(find.text('Enter 1–32 characters'), findsOneWidget);
    expect(toggled, isNull);
  });

  testWidgets('a live reaction event refreshes the broadcast chips', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    fake.loadBroadcastMessagesOverride = (_) => [chatMessage(msgId: 'bc-rx')];
    fake.getReactionsOverride = (msgId) async => const [
      ReactionSummary(emoji: '🎉', count: 3, mine: false),
    ];
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    expect(find.text('🎉 3'), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'reaction',
        peerId: 'peer-abc',
        encrypted: false,
        msgId: 'bc-rx',
      ),
    );
    await tester.pump();
    await tester.pump();
    expect(find.text('🎉 3'), findsOneWidget);
  });

  test('toggleReaction applies canonical summaries to the row', () async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..toggleReactionOverride = (msgId, emoji) async => const [
        ReactionSummary(emoji: '❤️', count: 1, mine: true),
      ];
    nodeApi = fake;
    final messages = [chatMessage(msgId: 'm-tgl')];

    await toggleReaction(messages, 'm-tgl', '❤️');

    expect(fake.reactionToggles, [(msgId: 'm-tgl', emoji: '❤️')]);
    expect(messages[0].reactions, [
      const ReactionSummary(emoji: '❤️', count: 1, mine: true),
    ]);
    expect(messages[0].content, 'hello', reason: 'only chips change');
  });

  test('toggleReaction follows the wire id through a reorder', () async {
    final gate = Completer<List<ReactionSummary>>();
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..toggleReactionOverride = (_, _) => gate.future;
    nodeApi = fake;
    final first = chatMessage(id: 1, msgId: 'stable-1');
    final second = chatMessage(id: 2, msgId: 'stable-2');
    final messages = [first, second];

    final pending = toggleReaction(messages, 'stable-1', '👍');
    // An arrival moves the original row before Rust answers.
    messages.insert(0, chatMessage(id: 3, msgId: 'new-3'));
    gate.complete(const [ReactionSummary(emoji: '👍', count: 1, mine: true)]);
    await pending;

    expect(fake.reactionToggles.single.msgId, 'stable-1');
    expect(messages[0].msgId, 'new-3');
    expect(messages[0].reactions, isEmpty, reason: 'the new row is untouched');
    expect(messages[1].msgId, 'stable-1');
    expect(messages[1].reactions.single.emoji, '👍');
    expect(messages[2].msgId, 'stable-2');
    expect(messages[2].reactions, isEmpty);
  });

  test('toggleReaction ignores a row deleted while Rust was working', () async {
    final gate = Completer<List<ReactionSummary>>();
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..toggleReactionOverride = (_, _) => gate.future;
    nodeApi = fake;
    final messages = [chatMessage(msgId: 'gone'), chatMessage(msgId: 'keep')];

    final pending = toggleReaction(messages, 'gone', '👍');
    messages.removeAt(0);
    gate.complete(const [ReactionSummary(emoji: '👍', count: 1, mine: true)]);
    await pending;

    expect(messages, hasLength(1));
    expect(messages.single.reactions, isEmpty, reason: 'no stale index write');
  });

  testWidgets('a canceled custom reaction does not toggle', (tester) async {
    final fake = FakeNodeApi(isRemoteTransport: true);
    nodeApi = fake;
    String? toggled;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(),
            isOwn: true,
            onReact: (emoji) => toggled = emoji,
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('add-reaction')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Custom…'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), '🚀');
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();

    expect(toggled, isNull);
    expect(fake.calls.where((c) => c.method == 'toggleReaction'), isEmpty);
  });

  testWidgets('a second custom submit is ignored during validation', (
    tester,
  ) async {
    final gate = Completer<bool>();
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..validateEmojiOverride = (_) => gate.future;
    nodeApi = fake;
    final toggled = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(),
            isOwn: true,
            onReact: toggled.add,
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const Key('add-reaction')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Custom…'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), '🚀');
    await tester.tap(find.text('Add'));
    await tester.pump();
    // A disabled button cannot be tapped, but Enter still calls onSubmitted;
    // the in-flight guard must ignore it too.
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump();
    expect(fake.calls.where((c) => c.method == 'validateEmoji'), hasLength(1));

    gate.complete(true);
    await tester.pumpAndSettle();
    expect(toggled, ['🚀']);
  });

  testWidgets('tapping a DM sender name opens that sender\'s Peer Info', (
    tester,
  ) async {
    final opened = <String>[];
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 3,
          content: 'from peer',
          peerId: 'peer-abc',
          sent: false,
          confirmed: false,
          senderNickname: 'Peer Sender',
        ),
      ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: DmChatScreen(
          peer: peerRecord(),
          serviceRunning: true,
          onOpenPeerInfo: opened.add,
        ),
      ),
    );
    await tester.pumpAndSettle();
    // Drive the bubble's callback directly: the bubbles live inside a
    // SelectionArea, whose recognizers swallow synthetic taps in widget tests.
    // This still verifies the screen → body → bubble wiring under test; the
    // gesture-to-callback path itself is covered by MessageBubble's own tests.
    tester
        .widget<MessageBubble>(find.byType(MessageBubble).first)
        .onOpenPeerInfo!('peer-abc');

    expect(opened, ['peer-abc']);
  });

  testWidgets('tapping a group sender name opens that sender\'s Peer Info', (
    tester,
  ) async {
    final opened = <String>[];
    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        MobileGroupMessage(
          id: 4,
          content: 'from group peer',
          peerId: 'group-sender',
          sent: false,
          confirmed: false,
          edited: false,
          senderNickname: 'Group Sender',
          createdAt: '2026-01-01 10:00:00',
          reactions: const [],
        ),
      ];
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(
          group: groupRecord(),
          serviceRunning: true,
          onOpenPeerInfo: opened.add,
        ),
      ),
    );
    await tester.pumpAndSettle();
    // See the DM test above: drive the bubble callback directly because the
    // SelectionArea swallows synthetic taps in widget tests.
    tester
        .widget<MessageBubble>(find.byType(MessageBubble).first)
        .onOpenPeerInfo!('group-sender');

    expect(opened, ['group-sender']);
  });

  /// A minimal [MessageChatBody] harness: real bubbles plus explicit actions,
  /// so tests can inspect which callback a bubble received without pumping a
  /// whole screen (whose SelectionArea swallows synthetic taps in widget tests).
  Widget chatBody({
    required bool selectionMode,
    required void Function(ChatMessage) onBody,
    required VoidCallback onSelect,
  }) => MaterialApp(
    home: Scaffold(
      body: Column(
        children: [
          MessageChatBody(
            messages: [
              chatMessage(
                id: 16,
                peerId: 'peer-abc',
                content: 'from peer',
                sent: false,
                confirmed: false,
              ),
            ],
            scrollController: ScrollController(),
            loading: false,
            emptyText: '',
            selectionMode: selectionMode,
            selectedIndices: const <int>{},
            onBubbleDoubleTap: (_) {},
            onBubbleTap: (_) => onSelect(),
            onCancelSelection: () {},
            onCopySelected: () {},
            onDeleteSelected: () {},
            unreadCount: 0,
            onJumpToBottom: () {},
            onBubbleBodyTap: onBody,
          ),
        ],
      ),
    ),
  );

  testWidgets('MessageChatBody hands the tapped row to the host', (
    tester,
  ) async {
    final bodies = <String>[];
    await tester.pumpWidget(
      chatBody(
        selectionMode: false,
        onBody: (message) => bodies.add(message.content),
        onSelect: () {},
      ),
    );
    final bubble = tester.widget<MessageBubble>(find.byType(MessageBubble));
    expect(bubble.onBodyTap, isNotNull);
    bubble.onBodyTap!();
    expect(bodies, ['from peer']);
  });

  testWidgets('selection mode keeps the body tap as a selection', (
    tester,
  ) async {
    var bodies = 0;
    var selected = 0;
    await tester.pumpWidget(
      chatBody(
        selectionMode: true,
        onBody: (_) => bodies++,
        onSelect: () => selected++,
      ),
    );
    final bubble = tester.widget<MessageBubble>(find.byType(MessageBubble));
    expect(bubble.onBodyTap, isNull);
    bubble.onTap!();
    expect(selected, 1);
    expect(bodies, 0);
  });

  testWidgets('a lone body tap opens the peer after the double-tap window', (
    tester,
  ) async {
    var bodies = 0;
    var selected = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(id: 11, peerId: 'peer-abc', sent: false),
            isOwn: false,
            onTap: () => selected++,
            onBodyTap: () => bodies++,
          ),
        ),
      ),
    );
    await tester.tap(find.text('hello'));
    // A GestureDetector with onDoubleTap holds the first tap until the
    // double-tap window closes before it commits to the single-tap action.
    await tester.pump(const Duration(seconds: 2));
    expect(bodies, 1);
    expect(selected, 0);
  });

  testWidgets('a completed double tap selects instead of opening the peer', (
    tester,
  ) async {
    var bodies = 0;
    var doubles = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(id: 12, peerId: 'peer-abc', sent: false),
            isOwn: false,
            onDoubleTap: () => doubles++,
            onBodyTap: () => bodies++,
          ),
        ),
      ),
    );
    await tester.tap(find.text('hello'));
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(find.text('hello'));
    await tester.pumpAndSettle();
    expect(doubles, 1);
    expect(bodies, 0);
  });

  testWidgets('nested sender and attachment controls keep their own taps', (
    tester,
  ) async {
    var bodies = 0;
    var attachments = 0;
    final opened = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              MessageBubble(
                message: chatMessage(
                  id: 13,
                  peerId: 'peer-abc',
                  sent: false,
                  confirmed: false,
                  senderNickname: 'Alice',
                ),
                isOwn: false,
                onBodyTap: () => bodies++,
                onOpenPeerInfo: opened.add,
              ),
              MessageBubble(
                message: chatMessage(
                  id: 14,
                  peerId: 'peer-abc',
                  content: '',
                  attachment: liveAttachment,
                  sent: false,
                  confirmed: false,
                ),
                isOwn: false,
                onBodyTap: () => bodies++,
                onOpenAttachment: () => attachments++,
              ),
            ],
          ),
        ),
      ),
    );
    await tester.tap(find.text('Alice'));
    await tester.pump(const Duration(seconds: 2));
    await tester.tap(find.text(liveAttachment.chip));
    await tester.pump(const Duration(seconds: 2));
    expect(opened, ['peer-abc']);
    expect(attachments, 1);
    expect(bodies, 0);
  });

  testWidgets('the map chip opens Rust\'s URL without opening the peer', (
    tester,
  ) async {
    final fake = FakeNodeApi()
      ..locationMessageUrlOverride = (_) => 'https://maps.example/route';
    nodeApi = fake;
    var bodies = 0;
    String? openedUrl;
    openRemoteUrlOverride = (url) async {
      openedUrl = url;
      return null;
    };
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MessageBubble(
            message: chatMessage(
              id: 15,
              peerId: 'peer-abc',
              content: '[Location] 1.0,2.0 @1 https://maps.example/route',
              sent: false,
              confirmed: false,
            ),
            isOwn: false,
            onBodyTap: () => bodies++,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('location-map-link')));
    await tester.pumpAndSettle();
    expect(openedUrl, 'https://maps.example/route');
    expect(bodies, 0);
  });

  testWidgets('a broadcast body tap opens the signed sender', (tester) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..loadBroadcastMessagesOverride = (_) => [
        broadcastMessage(
          id: 17,
          content: 'from sender',
          peerId: 'sender-1',
          msgId: 'bc-body',
          senderNickname: 'Sender',
        ),
      ];
    nodeApi = fake;
    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    tester
        .widget<MessageBubble>(find.byType(MessageBubble).first)
        .onBodyTap!
        .call();
    await tester.pump();
    await tester.pump();
    expect(find.byType(PeerInfoScreen), findsOneWidget);
    expect(
      tester.widget<PeerInfoScreen>(find.byType(PeerInfoScreen)).peer.peerId,
      'sender-1',
    );
  });

  testWidgets('an own broadcast body has no peer to open', (tester) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      )
      ..loadBroadcastMessagesOverride = (_) => [
        chatMessage(id: 18, msgId: 'bc-own', content: 'mine'),
      ];
    nodeApi = fake;
    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    tester
        .widget<MessageBubble>(find.byType(MessageBubble).first)
        .onBodyTap!
        .call();
    await tester.pump();
    expect(find.byType(PeerInfoScreen), findsNothing);
  });

  testWidgets('a DM body tap opens the partner, not a stale row sender', (
    tester,
  ) async {
    final opened = <String>[];
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 19,
          content: 'from a stale row',
          peerId: 'row-other',
          sent: false,
          confirmed: false,
          senderNickname: 'Other',
        ),
      ];
    nodeApi = fake;
    startEventPolling();
    await tester.pumpWidget(
      MaterialApp(
        home: DmChatScreen(
          peer: peerRecord(),
          serviceRunning: true,
          onOpenPeerInfo: opened.add,
        ),
      ),
    );
    await tester.pumpAndSettle();
    tester
        .widget<MessageBubble>(find.byType(MessageBubble).first)
        .onBodyTap!
        .call();
    expect(opened, ['peer-abc']);
  });

  testWidgets('a group body tap opens that message sender', (tester) async {
    final opened = <String>[];
    final fake = FakeNodeApi()
      ..loadGroupMessagesOverride = (_, _) => [
        MobileGroupMessage(
          id: 20,
          content: 'from group peer',
          peerId: 'group-sender',
          sent: false,
          confirmed: false,
          edited: false,
          senderNickname: 'Group Sender',
          createdAt: '2026-01-01 10:00:00',
          reactions: const [],
        ),
      ];
    nodeApi = fake;
    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(
          group: groupRecord(),
          serviceRunning: true,
          onOpenPeerInfo: opened.add,
        ),
      ),
    );
    await tester.pumpAndSettle();
    tester
        .widget<MessageBubble>(find.byType(MessageBubble).first)
        .onBodyTap!
        .call();
    expect(opened, ['group-sender']);
  });

  testWidgets('a pending DM save cannot be submitted twice', (tester) async {
    final gate = Completer<void>();
    final fake = FakeNodeApi();
    fake.saveOutgoingDmGate = gate.future;
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        chatMessage(id: 30, content: content);
    fake.loadDmMessagesOverride = (_, _) => [];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'only once');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    gate.complete();
    await tester.pumpAndSettle();

    expect(fake.dmSends, hasLength(1));
    expect(fake.dmSends.single.content, 'only once');
    expect(find.text('only once'), findsOneWidget);
  });

  testWidgets('a DM follow-up typed during a save survives completion', (
    tester,
  ) async {
    final gate = Completer<void>();
    final fake = FakeNodeApi();
    fake.saveOutgoingDmGate = gate.future;
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        chatMessage(id: 31, content: content);
    fake.loadDmMessagesOverride = (_, _) => [];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    final composer = find.byType(TextField);
    await tester.enterText(composer, 'first message');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.enterText(composer, 'draft for the next one');
    gate.complete();
    await tester.pumpAndSettle();

    expect(fake.dmSends.single.content, 'first message');
    expect(
      tester.widget<TextField>(composer).controller?.text,
      'draft for the next one',
    );
  });

  testWidgets('a newer DM reply survives completion of an older send', (
    tester,
  ) async {
    const firstQuote = ReplyRef(msgId: 'dm-a', sender: 'Alice', preview: 'A');
    const secondQuote = ReplyRef(msgId: 'dm-b', sender: 'Bob', preview: 'B');
    final gate = Completer<void>();
    final fake = FakeNodeApi();
    fake.saveOutgoingDmGate = gate.future;
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) => chatMessage(
      id: 32,
      content: content,
      msgId: 'dm-sent',
      replyTo: replyTo,
    );
    fake.loadDmMessagesOverride = (_, _) => [
      chatMessage(
        id: 1,
        content: 'A',
        peerId: 'peer-abc',
        msgId: 'dm-a',
        senderNickname: 'Alice',
        sent: false,
        confirmed: false,
      ),
      chatMessage(
        id: 2,
        content: 'B',
        peerId: 'peer-abc',
        msgId: 'dm-b',
        senderNickname: 'Bob',
        sent: false,
        confirmed: false,
      ),
    ];
    fake.replyDraftOverride = (msgId, nickname, peerId, content, attachment) =>
        msgId == 'dm-a' ? firstQuote : secondQuote;
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.text('↳ Alice: A'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'answer');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.tap(find.byKey(const Key('reply-cancel')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('cancel-selection')));
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 1);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.text('↳ Bob: B'), findsOneWidget);

    gate.complete();
    await tester.pumpAndSettle();
    expect(fake.dmSends.single.replyTo, firstQuote);
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.text('↳ Bob: B'), findsOneWidget);
  });

  testWidgets('a late DM reply draft cannot overwrite a newer draft', (
    tester,
  ) async {
    const firstQuote = ReplyRef(msgId: 'dm-a', sender: 'Alice', preview: 'A');
    const secondQuote = ReplyRef(msgId: 'dm-b', sender: 'Bob', preview: 'B');
    final draftGate = Completer<void>();
    final fake = FakeNodeApi();
    fake.replyDraftGate = draftGate.future;
    fake.loadDmMessagesOverride = (_, _) => [
      chatMessage(
        id: 1,
        content: 'A',
        peerId: 'peer-abc',
        msgId: 'dm-a',
        senderNickname: 'Alice',
        sent: false,
        confirmed: false,
      ),
      chatMessage(
        id: 2,
        content: 'B',
        peerId: 'peer-abc',
        msgId: 'dm-b',
        senderNickname: 'Bob',
        sent: false,
        confirmed: false,
      ),
    ];
    fake.replyDraftOverride = (msgId, nickname, peerId, content, attachment) =>
        msgId == 'dm-a' ? firstQuote : secondQuote;
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pump();
    // Only the first draft is gated; the second resolves immediately while the
    // first one is still building.
    fake.replyDraftGate = null;
    await tester.tap(find.byKey(const Key('cancel-selection')));
    await tester.pumpAndSettle();
    _selectMessage(tester, DmChatScreen, 1);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    expect(find.text('↳ Bob: B'), findsOneWidget);

    draftGate.complete();
    await tester.pumpAndSettle();
    expect(find.text('↳ Bob: B'), findsOneWidget);
    expect(find.text('↳ Alice: A'), findsNothing);
  });

  testWidgets('a DM send finishing after pop does not touch disposed state', (
    tester,
  ) async {
    final gate = Completer<void>();
    final fake = FakeNodeApi();
    fake.saveOutgoingDmGate = gate.future;
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        chatMessage(id: 33, content: content);
    fake.loadDmMessagesOverride = (_, _) => [];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) => ElevatedButton(
            onPressed: () => Navigator.of(context).push(
              MaterialPageRoute<void>(
                builder: (_) =>
                    DmChatScreen(peer: peerRecord(), serviceRunning: true),
              ),
            ),
            child: const Text('open DM'),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open DM'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'send then leave');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    Navigator.of(tester.element(find.byType(DmChatScreen))).pop();
    await tester.pumpAndSettle();

    gate.complete();
    await tester.pump();
    await tester.pump();
    expect(fake.dmSends, hasLength(1));
    expect(tester.takeException(), isNull);
  });

  testWidgets('a DM picker returning after pop does not persist a send', (
    tester,
  ) async {
    final pickerGate = Completer<PickedAttachment?>();
    final previousPicker = pickFileOverride;
    addTearDown(() => pickFileOverride = previousPicker);
    pickFileOverride = () => pickerGate.future;
    final fake = FakeNodeApi()..loadDmMessagesOverride = (_, _) => [];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) => ElevatedButton(
            onPressed: () => Navigator.of(context).push(
              MaterialPageRoute<void>(
                builder: (_) =>
                    DmChatScreen(peer: peerRecord(), serviceRunning: true),
              ),
            ),
            child: const Text('open DM'),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open DM'));
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pump();
    Navigator.of(tester.element(find.byType(DmChatScreen))).pop();
    await tester.pumpAndSettle();

    pickerGate.complete(
      const PickedAttachment(path: '/tmp/late.txt', name: 'late.txt'),
    );
    await tester.pump();
    await tester.pump();
    expect(fake.dmSends, isEmpty);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a pending group save cannot be submitted twice', (tester) async {
    final gate = Completer<void>();
    final fake = FakeNodeApi();
    fake.saveOutgoingGroupGate = gate.future;
    fake.saveOutgoingGroupOverride = (_, content, replyTo) =>
        MobileGroupMessage(
          id: 34,
          content: content,
          sent: true,
          confirmed: false,
          edited: false,
          createdAt: '2026-01-01 10:02:00',
          reactions: const [],
        );
    fake.loadGroupMessagesOverride = (_, _) => [];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(group: groupRecord(), serviceRunning: true),
      ),
    );
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'group once');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    gate.complete();
    await tester.pumpAndSettle();

    expect(fake.groupSends, hasLength(1));
    expect(fake.groupSends.single.content, 'group once');
    expect(find.text('group once'), findsOneWidget);
  });

  testWidgets('an open group chat follows Home live group rows', (
    tester,
  ) async {
    final rows = ValueNotifier<List<MobileGroup>>([groupRecord()]);
    addTearDown(rows.dispose);
    final fake = FakeNodeApi();
    fake.loadGroupMessagesOverride = (_, _) => [];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(
          group: groupRecord(),
          serviceRunning: true,
          groupRows: rows,
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Test group'), findsOneWidget);
    expect(find.text('2 members'), findsOneWidget);
    expect(
      tester.widget<TextField>(find.byType(TextField)).decoration?.hintText,
      'Message Test group...',
    );

    rows.value = [
      MobileGroup(
        groupId: 'group-1',
        displayName: 'Renamed group',
        memberCount: 5,
        isPrivate: false,
      ),
    ];
    await tester.pump();

    expect(find.text('Test group'), findsNothing);
    expect(find.text('Renamed group'), findsOneWidget);
    expect(find.text('5 members'), findsOneWidget);
    expect(
      tester.widget<TextField>(find.byType(TextField)).decoration?.hintText,
      'Message Renamed group...',
    );
  });

  testWidgets('an open DM follows Home live peer rows', (tester) async {
    final peerRows = ValueNotifier<List<MobilePeerRecord>>([
      peerRecord(displayName: 'Old Alice'),
    ]);
    addTearDown(peerRows.dispose);
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [];
    fake.loadBroadcastMessagesOverride = (_) => [
      broadcastMessage(
        id: 21,
        content: 'public from Alice',
        peerId: 'peer-abc',
        msgId: 'bc-live-row',
      ),
    ];
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: DmChatScreen(
          // The constructor snapshot is deliberately stale: the notifier wins.
          peer: peerRecord(displayName: 'Stale Alice'),
          serviceRunning: true,
          peerRows: peerRows,
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Old Alice'), findsOneWidget);
    expect(find.text('Broadcast from Old Alice'), findsOneWidget);

    peerRows.value = [peerRecord(displayName: 'Renamed Alice')];
    await tester.pump();

    expect(find.text('Old Alice'), findsNothing);
    expect(find.text('Renamed Alice'), findsOneWidget);
    expect(find.text('Broadcast from Renamed Alice'), findsOneWidget);
  });

  testWidgets('a DM fallback Peer Info resolves live senders', (tester) async {
    final peerRows = ValueNotifier<List<MobilePeerRecord>>([
      peerRecord(),
      peerRecord(peerId: 'sender-1', displayName: 'Live Sender'),
    ]);
    addTearDown(peerRows.dispose);
    final fake = FakeNodeApi()
      ..loadDmMessagesOverride = (_, _) => [
        chatMessage(
          id: 22,
          content: 'from another device',
          peerId: 'sender-1',
          sent: false,
          confirmed: false,
          senderNickname: 'Stale Sender',
        ),
      ];
    fake.peerQuality = const PeerQuality(
      peerId: 'sender-1',
      rttMs: 12,
      pingSuccesses: 12,
      pingFailures: 0,
      pingLoss: 0,
      rttLabel: '12 ms',
      lossLabel: '0% (0/12)',
    );
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: DmChatScreen(
          peer: peerRecord(),
          serviceRunning: true,
          peerRows: peerRows,
        ),
      ),
    );
    await tester.pumpAndSettle();

    tester
        .widget<MessageBubble>(find.byType(MessageBubble).first)
        .onOpenPeerInfo!('sender-1');
    await tester.pumpAndSettle();

    expect(find.byType(PeerInfoScreen), findsOneWidget);
    final opened = tester.widget<PeerInfoScreen>(find.byType(PeerInfoScreen));
    expect(opened.peer.peerId, 'sender-1');
    expect(opened.peer.displayName, 'Live Sender');
  });

  testWidgets('a group reload never counts our own row as unread', (
    tester,
  ) async {
    final history = MobileGroupMessage(
      id: 1,
      content: 'history row',
      sent: false,
      confirmed: false,
      edited: false,
      createdAt: '2026-01-01 10:00:00',
      reactions: const [],
    );
    final own = MobileGroupMessage(
      id: 2,
      content: 'sent during reload',
      sent: true,
      confirmed: false,
      edited: false,
      createdAt: '2026-01-01 10:01:00',
      reactions: const [],
    );
    final reloadGate = Completer<List<MobileGroupMessage>>();
    final saveGate = Completer<void>();
    var loads = 0;
    final fake = FakeNodeApi();
    fake.saveOutgoingGroupGate = saveGate.future;
    fake.saveOutgoingGroupOverride = (_, content, replyTo) => own;
    fake.loadGroupMessagesOverride = (_, _) {
      loads += 1;
      return loads == 1 ? [history] : reloadGate.future;
    };
    fake.isAtBottomOverride = (_, _, _) => false;
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(
        home: GroupChatScreen(group: groupRecord(), serviceRunning: true),
      ),
    );
    await tester.pumpAndSettle();
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'group_message',
        groupId: 'group-1',
        content: 'incoming',
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.enterText(find.byType(TextField), 'sent during reload');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();

    // The DB snapshot includes our row even though its save callback has not
    // landed yet. It must not raise the unread banner.
    reloadGate.complete([history, own]);
    await tester.pumpAndSettle();
    expect(find.text('1 new'), findsNothing);
    expect(
      find.descendant(
        of: find.byType(MessageBubble),
        matching: find.text('sent during reload'),
      ),
      findsOneWidget,
    );

    saveGate.complete();
    await tester.pumpAndSettle();
    expect(find.text('1 new'), findsNothing);
  });

  testWidgets('a newer broadcast reply survives completion of an older send', (
    tester,
  ) async {
    const firstQuote = ReplyRef(msgId: 'bc-a', sender: 'Alice', preview: 'A');
    const secondQuote = ReplyRef(msgId: 'bc-b', sender: 'Bob', preview: 'B');
    final gate = Completer<void>();
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    fake.saveOutgoingBroadcastGate = gate.future;
    fake.saveOutgoingBroadcastOverride = (content, replyTo) =>
        chatMessage(id: 35, content: content, replyTo: replyTo);
    fake.loadBroadcastMessagesOverride = (_) => [
      broadcastMessage(
        id: 1,
        content: 'A',
        peerId: 'peer-a',
        msgId: 'bc-a',
        senderNickname: 'Alice',
      ),
      broadcastMessage(
        id: 2,
        content: 'B',
        peerId: 'peer-b',
        msgId: 'bc-b',
        senderNickname: 'Bob',
      ),
    ];
    fake.replyDraftOverride = (msgId, nickname, peerId, content, attachment) =>
        msgId == 'bc-a' ? firstQuote : secondQuote;
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    _selectMessage(tester, HomeScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'answer');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.tap(find.byKey(const Key('reply-cancel')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('cancel-selection')));
    await tester.pumpAndSettle();
    _selectMessage(tester, HomeScreen, 1);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('reply-action')));
    await tester.pumpAndSettle();

    gate.complete();
    await tester.pumpAndSettle();
    expect(fake.broadcastSends.single.replyTo, firstQuote);
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.text('↳ Bob: B'), findsOneWidget);
  });

  testWidgets('a failed broadcast send keeps the composer draft', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    fake.loadBroadcastMessagesOverride = (_) => [];
    fake.saveOutgoingBroadcastOverride = (content, replyTo) =>
        throw StateError('save failed');
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    await tester.enterText(find.byType(TextField), 'keep me');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(fake.broadcastSends, hasLength(1));
    expect(
      tester.widget<TextField>(find.byType(TextField)).controller!.text,
      'keep me',
    );
  });

  testWidgets('a double tap cannot start a second broadcast save', (
    tester,
  ) async {
    final gate = Completer<void>();
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    fake.loadBroadcastMessagesOverride = (_) => [];
    fake.saveOutgoingBroadcastGate = gate.future;
    fake.saveOutgoingBroadcastOverride = (content, replyTo) =>
        chatMessage(id: 40, content: content);
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    await tester.enterText(find.byType(TextField), 'once');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();

    gate.complete();
    await tester.pumpAndSettle();
    expect(fake.broadcastSends, hasLength(1));
    expect(find.text('once'), findsOneWidget);
  });

  testWidgets('a live broadcast survives a history load started before it', (
    tester,
  ) async {
    final gate = Completer<void>();
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    fake.loadBroadcastMessagesGate = gate.future;
    fake.loadBroadcastMessagesOverride = (_) => [
      broadcastMessage(
        id: 1,
        content: 'history row',
        peerId: 'peer-history',
        msgId: 'bc-history',
      ),
    ];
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
        ) => chatMessage(
          id: 2,
          content: content,
          peerId: peerId,
          msgId: msgId,
          senderNickname: nickname,
          encrypted: encrypted,
        );
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    expect(find.text('live row'), findsNothing);

    // The snapshot is still in flight. A live event is persisted and appended
    // before it resolves, so the older DB result must not wipe that row.
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'broadcast',
        peerId: 'peer-live',
        content: 'live row',
        msgId: 'bc-live',
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();
    expect(find.text('live row'), findsOneWidget);

    gate.complete();
    await tester.pumpAndSettle();
    expect(find.text('history row'), findsOneWidget);
    expect(find.text('live row'), findsOneWidget);
  });

  testWidgets('text typed during a broadcast save survives completion', (
    tester,
  ) async {
    final gate = Completer<void>();
    final fake = FakeNodeApi(isRemoteTransport: true);
    fake.mobilePeerStatus = const MobilePeerStatus(
      databaseUrl: ':memory:',
      localPeerId: 'me',
    );
    fake.loadBroadcastMessagesOverride = (_) => [];
    fake.saveOutgoingBroadcastGate = gate.future;
    fake.saveOutgoingBroadcastOverride = (content, replyTo) =>
        chatMessage(id: 41, content: content);
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();
    await tester.enterText(find.byType(TextField), 'first');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.enterText(find.byType(TextField), 'second');

    gate.complete();
    await tester.pumpAndSettle();
    expect(fake.broadcastSends.single.content, 'first');
    expect(find.text('first'), findsOneWidget);
    expect(
      tester.widget<TextField>(find.byType(TextField)).controller!.text,
      'second',
    );
  });

  testWidgets('DM usage simulation: typing, send, receipt, confirmed tick', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.loadDmMessagesOverride = (_, _) => [];
    fake.saveOutgoingDmOverride = (peerId, content, replyTo) =>
        chatMessage(id: 42, content: content, msgId: 'dm-42');
    nodeApi = fake;
    startEventPolling();

    await tester.pumpWidget(
      MaterialApp(home: DmChatScreen(peer: peerRecord(), serviceRunning: true)),
    );
    await tester.pump();
    await tester.pump();

    // Typing indicator from peer appears and is cleared by a stop signal.
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'typing',
        peerId: 'peer-abc',
        content: 'start',
        encrypted: false,
      ),
    );
    await tester.pump();
    expect(find.byKey(const Key('peer-typing')), findsOneWidget);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'typing',
        peerId: 'peer-abc',
        content: 'stop',
        encrypted: false,
      ),
    );
    await tester.pump();
    expect(find.byKey(const Key('peer-typing')), findsNothing);

    // Send a message.
    final composer = find.byType(TextField);
    await tester.enterText(composer, 'hello');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();
    expect(find.text('hello'), findsOneWidget);
    expect(find.byIcon(Icons.done_all), findsNothing);

    // A receipt ticks the acknowledged message.
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'receipt',
        peerId: 'peer-abc',
        encrypted: false,
        msgId: 'dm-42',
      ),
    );
    await tester.pump();
    expect(find.byIcon(Icons.done_all), findsOneWidget);
  });

  testWidgets('Broadcast chat session: send, receive, receipt tick', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      );
    fake.saveOutgoingBroadcastOverride = (content, replyTo) =>
        chatMessage(id: 2, msgId: 'bc-new', content: content);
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
        ) => chatMessage(
          id: 3,
          content: content,
          peerId: peerId,
          msgId: msgId,
          senderNickname: nickname,
          latency: latency,
          encrypted: encrypted,
        );
    fake.loadBroadcastMessagesOverride = (_) => [
      chatMessage(id: 1, msgId: 'old', content: 'old broadcast'),
    ];
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    expect(find.text('old broadcast'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'hello all');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.pump();

    expect(find.text('hello all'), findsOneWidget);
    expect(fake.broadcastSends, hasLength(1));
    expect(fake.broadcastSends.single.content, 'hello all');
    expect(find.byIcon(Icons.done_all), findsNothing);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'broadcast',
        peerId: 'peer-remote',
        content: 'hello from peer',
        nickname: 'Alice',
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(find.text('hello from peer'), findsOneWidget);

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'receipt',
        peerId: 'peer-remote',
        encrypted: false,
        msgId: 'bc-new',
      ),
    );
    await tester.pump();

    expect(find.byIcon(Icons.done_all), findsOneWidget);
  });

  testWidgets('Broadcast chat session: select and copy message to clipboard', (
    tester,
  ) async {
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..mobilePeerStatus = const MobilePeerStatus(
        databaseUrl: ':memory:',
        localPeerId: 'me',
      );
    fake.formatTimeHhmmOverride = (_) => '12:00';
    fake.messagesCopiedNoticeOverride = ({required int count}) async =>
        'RUST_COPIED_$count';
    fake.loadBroadcastMessagesOverride = (_) => [
      chatMessage(id: 1, msgId: 'old', content: 'old broadcast'),
    ];
    nodeApi = fake;
    final copied = _mockClipboard(tester);

    await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
    await tester.pump();
    await tester.pump();

    expect(find.text('old broadcast'), findsOneWidget);

    _selectMessage(tester, HomeScreen, 0);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Copy'));
    await tester.pumpAndSettle();

    expect(copied, isNotEmpty);
    expect(copied.single, contains('old broadcast'));
    expect(find.byTooltip('Copy'), findsNothing);
    expect(find.text('RUST_COPIED_1'), findsOneWidget);
    expect(
      fake.calls.where((c) => c.method == 'messagesCopiedNotice'),
      isNotEmpty,
    );
  });

  testWidgets(
    'Broadcast chat session: delete selected sent message removes it locally',
    (tester) async {
      final fake = FakeNodeApi(isRemoteTransport: true)
        ..mobilePeerStatus = const MobilePeerStatus(
          databaseUrl: ':memory:',
          localPeerId: 'me',
        );
      fake.loadBroadcastMessagesOverride = (_) => [
        chatMessage(id: 7, content: 'bc mine', msgId: 'bc-7'),
      ];
      nodeApi = fake;

      await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
      await tester.pump();
      await tester.pump();

      expect(find.text('bc mine'), findsOneWidget);

      _selectMessage(tester, HomeScreen, 0);
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('Delete sent messages on this device'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Delete'));
      await tester.pumpAndSettle();

      final calls = fake.calls
          .where((c) => c.method == 'deleteMessage')
          .toList();
      expect(calls, hasLength(1));
      expect(calls.single.argument, (messageId: 7, isGroup: false));
      expect(find.text('bc mine'), findsNothing);
    },
  );

  testWidgets(
    'Broadcast chat session: cancelling local delete keeps the message',
    (tester) async {
      final fake = FakeNodeApi(isRemoteTransport: true)
        ..mobilePeerStatus = const MobilePeerStatus(
          databaseUrl: ':memory:',
          localPeerId: 'me',
        );
      fake.loadBroadcastMessagesOverride = (_) => [
        chatMessage(id: 8, content: 'keep bc', msgId: 'bc-8'),
      ];
      nodeApi = fake;

      await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
      await tester.pump();
      await tester.pump();

      _selectMessage(tester, HomeScreen, 0);
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('Delete sent messages on this device'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Cancel'));
      await tester.pumpAndSettle();

      expect(fake.calls.where((c) => c.method == 'deleteMessage'), isEmpty);
      expect(find.text('keep bc'), findsOneWidget);
    },
  );

  test('ChatPlaceholders expose non-empty fallback strings', () {
    expect(ChatPlaceholders.noMessagesYet, isNotEmpty);
    expect(ChatPlaceholders.serviceNotRunning, isNotEmpty);
    expect(ChatPlaceholders.offline, isNotEmpty);
    expect(ChatPlaceholders.noDmMessages, isNotEmpty);
    expect(ChatPlaceholders.noGroupMessages, isNotEmpty);
  });
}
