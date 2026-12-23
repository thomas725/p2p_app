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
    fake.logsCopiedNoticeOverride = () async => 'COPIED_OK';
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
    expect(find.text('COPIED_OK'), findsOneWidget);
  });

  testWidgets('Log tab shows snackbar when copy fails', (tester) async {
    final fake = FakeNodeApi()
      ..getLogsOverride = () => const ['line 1', 'line 2'];
    fake.logsCopyFailedNoticeOverride = () async => 'COPY_FAILED';
    fake.formatLogsForCopyOverride = ({required List<String> logs}) async {
      throw StateError('boom');
    };
    nodeApi = fake;

    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async => null,
    );
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );

    await tester.pumpWidget(const MaterialApp(home: LogTab()));
    await tester.pump(const Duration(seconds: 1));
    await tester.pump();

    await tester.tap(find.byTooltip('Copy All'));
    await tester.pump();

    expect(find.text('COPY_FAILED'), findsOneWidget);
  });

  testWidgets('Log tab shows snackbar when clear fails', (tester) async {
    final fake = FakeNodeApi()
      ..getLogsOverride = () => const ['line 1', 'line 2'];
    fake.logsClearFailedNoticeOverride = () async => 'CLEAR_FAILED';
    fake.clearLogsOverride = () async {
      throw StateError('boom');
    };
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: LogTab()));
    await tester.pump(const Duration(seconds: 1));
    await tester.pump();

    await tester.tap(find.byTooltip('Clear'));
    await tester.pump();

    expect(find.text('CLEAR_FAILED'), findsOneWidget);
    expect(find.text('line 1\nline 2'), findsOneWidget);
  });

  testWidgets('Log tab clear removes visible logs', (tester) async {
    var logs = <String>['line 1', 'line 2'];
    var cleared = false;
    final fake = FakeNodeApi();
    fake.getLogsOverride = () => List<String>.from(logs);
    fake.clearLogsOverride = () async {
      cleared = true;
      logs = <String>[];
    };
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: LogTab()));
    await tester.pump(const Duration(seconds: 1));
    await tester.pump();

    expect(find.text('line 1\nline 2'), findsOneWidget);

    await tester.tap(find.byTooltip('Clear'));
    await tester.pump();

    expect(cleared, isTrue);
    expect(find.text('No logs yet'), findsOneWidget);
    final clearFinder = find.widgetWithIcon(IconButton, Icons.clear);
    expect(clearFinder, findsOneWidget);
    expect(tester.widget<IconButton>(clearFinder).onPressed, isNull);
  });

  testWidgets('Log tab supports copy then clear flow', (tester) async {
    var logs = <String>['line 1', 'line 2'];
    var cleared = false;
    final fake = FakeNodeApi();
    fake.getLogsOverride = () => List<String>.from(logs);
    fake.clearLogsOverride = () async {
      cleared = true;
      logs = <String>[];
    };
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
    await tester.pump(const Duration(seconds: 1));
    await tester.pump();

    expect(find.text('Log (2)'), findsOneWidget);
    expect(find.text('line 1\nline 2'), findsOneWidget);
    await tester.tap(find.byTooltip('Copy All'));
    await tester.pump();
    expect(clipboardText, 'line 1\nline 2');

    await tester.tap(find.widgetWithIcon(IconButton, Icons.clear));
    await tester.pump();

    expect(cleared, isTrue);
    expect(find.text('No logs yet'), findsOneWidget);
    expect(find.text('Log (0)'), findsOneWidget);
    expect(find.byTooltip('Copy All'), findsNothing);
    final clearFinder = find.widgetWithIcon(IconButton, Icons.clear);
    expect(tester.widget<IconButton>(clearFinder).onPressed, isNull);
  });

  testWidgets('Log tab hides copy action when there are no logs', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.getLogsOverride = () => const <String>[];
    fake.logsEmptyNoticeOverride = () async => 'No logs yet (rust)';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: LogTab()));
    await tester.pump(const Duration(seconds: 1));
    await tester.pump();

    expect(find.text('Log (0)'), findsOneWidget);
    expect(find.text('No logs yet (rust)'), findsOneWidget);
    expect(find.byTooltip('Copy All'), findsNothing);
    final clearFinder = find.widgetWithIcon(IconButton, Icons.clear);
    expect(clearFinder, findsOneWidget);
    expect(tester.widget<IconButton>(clearFinder).onPressed, isNull);
  });

  testWidgets('Log tab shows log count in title', (tester) async {
    final fake = FakeNodeApi()..getLogsOverride = () => const ['a', 'b', 'c'];
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: LogTab()));
    await tester.pump(const Duration(seconds: 1));
    await tester.pump();

    expect(find.text('Log (3)'), findsOneWidget);
  });

  testWidgets(
    'Log tab shows shared nothing-to-copy notice when copy payload is null',
    (tester) async {
      final fake = FakeNodeApi();
      fake.getLogsOverride = () => const ['2026-01-01 00:00:00 hello'];
      fake.formatLogsForCopyOverride = ({required List<String> logs}) async =>
          null;
      fake.logsNothingToCopyNoticeOverride = () async => 'No logs to copy';
      nodeApi = fake;

      await tester.pumpWidget(const MaterialApp(home: LogTab()));
      await tester.pump(const Duration(seconds: 1));
      await tester.pump();

      expect(find.byTooltip('Copy All'), findsOneWidget);
      await tester.tap(find.byTooltip('Copy All'));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 100));

      expect(find.text('No logs to copy'), findsOneWidget);
    },
  );

  testWidgets('Log tab shows Rust-sourced empty notice from NodeApi', (
    tester,
  ) async {
    final fake = FakeNodeApi();
    fake.getLogsOverride = () => const [];
    fake.logsEmptyNoticeOverride = () async => 'No logs yet (from Rust)';
    nodeApi = fake;

    await tester.pumpWidget(const MaterialApp(home: LogTab()));
    await tester.pump();
    await tester.pump();

    expect(find.text('No logs yet (from Rust)'), findsOneWidget);
  });
}
