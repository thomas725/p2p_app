import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/screens/log_tab.dart';

import '../helpers/fake_node_api.dart';

void main() {
  final previousNodeApi = nodeApi;

  setUp(() => nodeApi = FakeNodeApi());
  tearDown(() => nodeApi = previousNodeApi);

  testWidgets('Log tab copies all logs to clipboard', (tester) async {
    final fake = FakeNodeApi()
      ..getLogsOverride = () => const ['line 1', 'line 2'];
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

    await tester.pumpWidget(const MaterialApp(home: LogTab()));
    // First poll fires after one second.
    await tester.pump(const Duration(seconds: 1));
    await tester.pump();

    expect(find.text('line 1\nline 2'), findsOneWidget);
    expect(find.byTooltip('Copy All'), findsOneWidget);

    await tester.tap(find.byTooltip('Copy All'));
    await tester.pump();

    expect(clipboardText, 'line 1\nline 2');
    expect(find.text('Logs copied to clipboard'), findsOneWidget);
  });
}
