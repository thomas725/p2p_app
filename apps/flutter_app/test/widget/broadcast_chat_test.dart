// Widget test for BroadcastChat send-failure composer preservation.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/screens/messages.dart';

void main() {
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
}
