// Widget test for BroadcastChat send-failure composer preservation.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';

import '../helpers/fake_node_api.dart';

void main() {
  final previousNodeApi = nodeApi;
  setUp(() => nodeApi = FakeNodeApi());
  tearDown(() => nodeApi = previousNodeApi);

  testWidgets('broadcast send failure keeps composer text', (tester) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: BroadcastChat(
            messages: const [],
            scrollController: controller,
            serviceRunning: true,
            onSend: (_) async => false,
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
          ),
        ),
      ),
    );

    await tester.enterText(find.byType(TextField), 'unsent');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    // Composer text is preserved for retry when the host reports failure.
    expect(find.widgetWithText(TextField, 'unsent'), findsOneWidget);
    // No sent bubble was added (only the text field shows "unsent").
    expect(find.text('unsent'), findsOneWidget);
  });

  testWidgets('broadcast send failure keeps reply draft and composer text', (
    tester,
  ) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: BroadcastChat(
            messages: const [],
            scrollController: controller,
            serviceRunning: true,
            onSend: (_) async => false,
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
            replyTo: const ReplyRef(
              msgId: 'm1',
              sender: 'Alice',
              preview: 'hello',
            ),
            onCancelReply: () {},
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('reply-draft')), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'unsent reply');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    expect(find.widgetWithText(TextField, 'unsent reply'), findsOneWidget);
    expect(find.byKey(const Key('reply-draft')), findsOneWidget);
    expect(find.text('unsent reply'), findsOneWidget);
  });

  testWidgets('broadcast session sends message and shows it in history', (
    tester,
  ) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    final messages = <ChatMessage>[];

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: StatefulBuilder(
            builder: (context, setState) => BroadcastChat(
              messages: List<ChatMessage>.from(messages),
              scrollController: controller,
              serviceRunning: true,
              onSend: (text) async {
                setState(() {
                  messages.add(
                    ChatMessage(
                      id: messages.length + 1,
                      content: text,
                      msgId: 'm-${messages.length + 1}',
                      peerId: null,
                      senderNickname: 'Me',
                      origin: const ChatMessageOrigin(
                        isBroadcast: true,
                        sent: true,
                      ),
                      edited: false,
                      replyTo: null,
                      createdAt: '2026-01-01 10:00:00',
                      attachment: null,
                      reactions: const [],
                      confirmed: false,
                      encrypted: false,
                      latency: null,
                    ),
                  );
                });
                return true;
              },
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
            ),
          ),
        ),
      ),
    );

    expect(find.text('hello broadcast'), findsNothing);

    await tester.enterText(find.byType(TextField), 'hello broadcast');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    // Message appears in the rendered history and composer is cleared.
    expect(find.text('hello broadcast'), findsOneWidget);
    expect(find.widgetWithText(TextField, 'hello broadcast'), findsNothing);
  });

  testWidgets('broadcast unread banner jumps to bottom when tapped', (
    tester,
  ) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    var jumped = false;

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: BroadcastChat(
            messages: [
              ChatMessage(
                id: 1,
                content: 'earlier',
                msgId: 'm1',
                peerId: null,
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
            ],
            scrollController: controller,
            serviceRunning: true,
            onSend: (_) async => true,
            unreadCount: 2,
            onJumpToBottom: () => jumped = true,
            selectionMode: false,
            selectedIndices: const {},
            onBubbleDoubleTap: (_) {},
            onBubbleTap: (_) {},
            onCancelSelection: () {},
            onCopySelected: () {},
            onDeleteSelected: () {},
            onOpenPeerInfo: (_) {},
          ),
        ),
      ),
    );

    await tester.pump();
    expect(find.text('2 new messages'), findsOneWidget);
    await tester.tap(find.text('2 new messages'));
    await tester.pump();

    expect(jumped, isTrue);
  });

  testWidgets('broadcast attach button invokes file picker callback', (
    tester,
  ) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    var picked = false;

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: BroadcastChat(
            messages: const [],
            scrollController: controller,
            serviceRunning: true,
            onSend: (_) async => true,
            onPickFile: () async {
              picked = true;
            },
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
          ),
        ),
      ),
    );

    await tester.tap(find.byIcon(Icons.attach_file));
    await tester.pump();

    expect(picked, isTrue);
  });

  testWidgets('broadcast session sends message and shows it in history', (
    tester,
  ) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    final messages = <ChatMessage>[];

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: StatefulBuilder(
            builder: (context, setState) => BroadcastChat(
              messages: List<ChatMessage>.from(messages),
              scrollController: controller,
              serviceRunning: true,
              onSend: (text) async {
                setState(() {
                  messages.add(
                    ChatMessage(
                      id: messages.length + 1,
                      content: text,
                      msgId: 'm-${messages.length + 1}',
                      peerId: null,
                      senderNickname: 'Me',
                      origin: const ChatMessageOrigin(
                        isBroadcast: true,
                        sent: true,
                      ),
                      edited: false,
                      replyTo: null,
                      createdAt: '2026-01-01 10:00:00',
                      attachment: null,
                      reactions: const [],
                      confirmed: false,
                      encrypted: false,
                      latency: null,
                    ),
                  );
                });
                return true;
              },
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
            ),
          ),
        ),
      ),
    );

    expect(find.text('hello broadcast'), findsNothing);

    await tester.enterText(find.byType(TextField), 'hello broadcast');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    // Message appears in the rendered history and composer is cleared.
    expect(find.text('hello broadcast'), findsOneWidget);
    expect(find.widgetWithText(TextField, 'hello broadcast'), findsNothing);
  });

  testWidgets('broadcast session sends message and shows it in history', (
    tester,
  ) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    final messages = <ChatMessage>[];

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: StatefulBuilder(
            builder: (context, setState) => BroadcastChat(
              messages: List<ChatMessage>.from(messages),
              scrollController: controller,
              serviceRunning: true,
              onSend: (text) async {
                setState(() {
                  messages.add(
                    ChatMessage(
                      id: messages.length + 1,
                      content: text,
                      msgId: 'm-${messages.length + 1}',
                      peerId: null,
                      senderNickname: 'Me',
                      origin: const ChatMessageOrigin(
                        isBroadcast: true,
                        sent: true,
                      ),
                      edited: false,
                      replyTo: null,
                      createdAt: '2026-01-01 10:00:00',
                      attachment: null,
                      reactions: const [],
                      confirmed: false,
                      encrypted: false,
                      latency: null,
                    ),
                  );
                });
                return true;
              },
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
            ),
          ),
        ),
      ),
    );

    expect(find.text('hello broadcast'), findsNothing);

    await tester.enterText(find.byType(TextField), 'hello broadcast');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pumpAndSettle();

    // Message appears in the rendered history and composer is cleared.
    expect(find.text('hello broadcast'), findsOneWidget);
    expect(find.widgetWithText(TextField, 'hello broadcast'), findsNothing);
  });
}
