import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';

void main() {
  testWidgets(
    'Enter sends single-line draft; Shift/Ctrl/multiline Enter insert newline or send as expected',
    (tester) async {
      final controller = TextEditingController();
      var sends = 0;

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: MessageInputBar(
              controller: controller,
              enabled: true,
              hintText: 'Type a message',
              onSend: () => sends++,
            ),
          ),
        ),
      );

      await tester.tap(find.byType(TextField));
      await tester.pump();
      await tester.enterText(find.byType(TextField), 'hello');
      await tester.pump();

      // Plain Enter on a single-line draft sends.
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pump();
      expect(sends, 1);
      expect(controller.text, 'hello');

      // Shift+Enter inserts a newline.
      await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      await tester.pump();
      expect(sends, 1);
      expect(controller.text, 'hello\n');

      // Plain Enter on a multiline draft inserts another newline.
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pump();
      expect(sends, 1);
      expect(controller.text, 'hello\n\n');

      // Ctrl+Enter sends even when multiline.
      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await tester.pump();
      expect(sends, 2);
      expect(controller.text, 'hello\n\n');
    },
  );
}
