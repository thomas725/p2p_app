// Widget tests for the shared conversation-search flow (chat_search_dialog).

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';

import '../helpers/fake_node_api.dart';

ChatMessage _msg(int id, String content) => ChatMessage(
  id: id,
  content: content,
  peerId: null,
  origin: const ChatMessageOrigin(isBroadcast: true, sent: false),
  targetPeer: null,
  msgId: 'm$id',
  replyTo: null,
  sentAt: '10:0$id',
  createdAt: '2026-01-01 10:00:0$id',
  senderNickname: null,
  attachment: null,
  encrypted: false,
  confirmed: false,
  edited: false,
  latency: null,
  reactions: const [],
);

Widget _harness(BroadcastChat chat) =>
    MaterialApp(home: Scaffold(body: chat));

void main() {
  final previousNodeApi = nodeApi;
  setUp(() => nodeApi = FakeNodeApi());
  tearDown(() => nodeApi = previousNodeApi);

  BroadcastChat buildChat(ScrollController controller, List<ChatMessage> msgs) =>
      BroadcastChat(
        messages: msgs,
        scrollController: controller,
        serviceRunning: true,
        onSend: (_) async => true,
        unreadCount: 0,
        onJumpToBottom: () {},
        selectionMode: false,
        selectedIndices: const {},
        onBubbleDoubleTap: (_) {},
        onBubbleTap: (_) {},
        onCancelSelection: () {},
        onCopySelected: () {},
        onDeleteSelected: () {},
        onOpenPeerInfo: (_) {},
      );

  testWidgets('search lists Rust-formatted hits and jumps on tap', (
    tester,
  ) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    final fake = FakeNodeApi()
      ..searchChatMessagesOverride = (query) {
        expect(query, 'needle');
        return [
          ChatSearchResult(
            messageId: 1,
            isGroup: false,
            groupId: null,
            peerId: 'peer-a',
            senderLabel: 'alice',
            snippet: 'needle found',
            timestamp: '10:01',
            sent: false,
          ),
          ChatSearchResult(
            messageId: 2,
            isGroup: false,
            groupId: null,
            peerId: null,
            senderLabel: 'Me',
            snippet: 'my needle',
            timestamp: '10:02',
            sent: true,
          ),
        ];
      };
    nodeApi = fake;

    await tester.pumpWidget(
      _harness(buildChat(controller, [_msg(1, 'needle found'), _msg(2, 'x')])),
    );
    await tester.tap(find.byKey(const Key('broadcast-search')));
    await tester.pumpAndSettle();

    await tester.enterText(find.byKey(const Key('chat-search-input')), 'needle');
    await tester.tap(find.byKey(const Key('chat-search-confirm')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-search-results')), findsOneWidget);
    expect(find.text('2 matches'), findsOneWidget);
    expect(find.byKey(const Key('chat-search-hit-0')), findsOneWidget);
    // Two while the dialog is open: the hit row and the bubble behind it.
    expect(find.text('needle found'), findsNWidgets(2));
    expect(find.textContaining('10:01 · alice'), findsOneWidget);
    expect(find.textContaining('10:02 · Me'), findsOneWidget);

    // Tapping a hit closes the dialog; the matching row stays visible.
    await tester.tap(find.byKey(const Key('chat-search-hit-0')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('chat-search-results')), findsNothing);
    expect(find.text('needle found'), findsOneWidget);
  });

  testWidgets('search with no matches shows the empty state', (tester) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    nodeApi = FakeNodeApi()..searchChatMessagesOverride = (query) => const [];

    await tester.pumpWidget(_harness(buildChat(controller, const [])));
    await tester.tap(find.byKey(const Key('broadcast-search')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('chat-search-input')), 'zzz');
    await tester.tap(find.byKey(const Key('chat-search-confirm')));
    await tester.pumpAndSettle();

    expect(find.text('No matches'), findsOneWidget);
    expect(
      find.text('No messages in this conversation contain that text.'),
      findsOneWidget,
    );
  });

  testWidgets('a blank query cancels without calling Rust', (tester) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    var calls = 0;
    nodeApi = FakeNodeApi()
      ..searchChatMessagesOverride = (query) {
        calls++;
        return const [];
      };

    await tester.pumpWidget(_harness(buildChat(controller, const [])));
    await tester.tap(find.byKey(const Key('broadcast-search')));
    await tester.pumpAndSettle();
    // The prompt rejects an empty submit (default allowEmptySubmit: false),
    // so Rust is never asked.
    await tester.tap(find.byKey(const Key('chat-search-confirm')));
    await tester.pumpAndSettle();
    expect(calls, 0);
    expect(find.byKey(const Key('chat-search-results')), findsNothing);
  });

  testWidgets('a failed search surfaces a SnackBar', (tester) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    nodeApi = FakeNodeApi()
      ..searchChatMessagesOverride = (query) => throw Exception('db locked');

    await tester.pumpWidget(_harness(buildChat(controller, const [])));
    await tester.tap(find.byKey(const Key('broadcast-search')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('chat-search-input')), 'q');
    await tester.tap(find.byKey(const Key('chat-search-confirm')));
    await tester.pumpAndSettle();

    expect(find.textContaining('Search failed'), findsOneWidget);
    expect(find.byKey(const Key('chat-search-results')), findsNothing);
  });
}
