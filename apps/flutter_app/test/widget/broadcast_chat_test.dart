// Widget test for BroadcastChat send-failure composer preservation.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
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
}
