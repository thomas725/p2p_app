// Widget coverage for the Settings direct-address invite cards.
//
// Rust owns generation/verification/dialing; these tests pin the thin Dart
// adapter: it asks for candidates, submits the selected addresses and the
// Rust-owned validity window, copies the signed string, and surfaces accept
// errors without pretending the invite was dialed.

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/screens/settings.dart';
import 'package:p2p_app_flutter/src/util/invite_qr_scanner.dart';
import 'package:qr_flutter/qr_flutter.dart' show QrPainter;

import '../helpers/fake_node_api.dart';

const _live = LiveStatus(
  connectedCount: 0,
  connectedPeerIds: [],
  listenAddresses: [],
);

Widget _app() => MaterialApp(
  home: Scaffold(
    body: Settings(
      liveStatus: ValueNotifier(_live),
      status: ValueNotifier(null),
      serviceRunning: false,
      onToggleService: () {},
      onShareApk: () {},
      isAndroid: false,
      peers: const [],
      networkName: 'test',
      onOpenPeerInfo: (_) {},
      userId: null,
      devices: const [],
    ),
  ),
);

/// Tall viewport so the invite card below the fold is laid out.
void _useTallSurface(WidgetTester tester) {
  tester.view.physicalSize = const Size(1000, 4000);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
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
  late FakeNodeApi fake;

  setUp(() {
    fake = FakeNodeApi()..networkSizeLabelOverride = (_) async => 'Small';
    nodeApi = fake;
  });

  testWidgets('generates from candidates plus a manual address', (
    tester,
  ) async {
    _useTallSurface(tester);
    final copied = _mockClipboard(tester);
    fake.directInviteCandidatesValue = const ['/ip4/203.0.113.9/tcp/4001'];

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('direct-invite-generate')), findsOneWidget);

    await tester.tap(find.byKey(const Key('direct-invite-generate')));
    await tester.pumpAndSettle();
    expect(find.text('/ip4/203.0.113.9/tcp/4001'), findsOneWidget);
    expect(
      find.text(
        'No reachable candidates detected. Add a public IP:port or multiaddr.',
      ),
      findsNothing,
    );

    await tester.enterText(
      find.byKey(const Key('direct-invite-manual-address')),
      '198.51.100.7:4001',
    );
    await tester.tap(find.byKey(const Key('direct-invite-add-manual')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-generate-confirm')));
    await tester.pumpAndSettle();

    expect(
      fake.calls.where((call) => call.method == 'generateDirectInvite'),
      hasLength(1),
    );
    expect(
      fake.calls.last.argument,
      '86400:/ip4/203.0.113.9/tcp/4001,198.51.100.7:4001',
    );
    expect(copied, ['{"invite":"test"}']);
    expect(find.byKey(const Key('direct-invite-text')), findsOneWidget);
    expect(find.text('{"invite":"test"}'), findsOneWidget);
    // The generated invite is also rendered as a scannable QR code.
    final qrFinder = find.byKey(const Key('direct-invite-qr'));
    expect(qrFinder, findsOneWidget);
    expect(
      find.descendant(of: qrFinder, matching: find.byType(CustomPaint)),
      findsOneWidget,
    );
    final paint = tester.widget<CustomPaint>(
      find.descendant(of: qrFinder, matching: find.byType(CustomPaint)),
    );
    expect(paint.painter, isA<QrPainter>());
  });

  testWidgets('accepts a pasted invite and shows the Rust notice', (
    tester,
  ) async {
    _useTallSurface(tester);

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-accept')));
    await tester.pumpAndSettle();

    await tester.enterText(
      find.byKey(const Key('direct-invite-input')),
      '{"signed":"invite"}',
    );
    await tester.tap(find.byKey(const Key('direct-invite-accept-confirm')));
    await tester.pumpAndSettle();

    expect(
      fake.calls.where((call) => call.method == 'acceptDirectInvite'),
      hasLength(1),
    );
    expect(fake.calls.last.argument, '{"signed":"invite"}');
    expect(find.text('Verified invite'), findsOneWidget);
  });

  testWidgets('keeps a rejected invite from being dialed silently', (
    tester,
  ) async {
    _useTallSurface(tester);
    fake.acceptDirectInviteOverride = (_) => throw StateError('expired invite');

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-accept')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('direct-invite-input')),
      '{"signed":"expired"}',
    );
    await tester.tap(find.byKey(const Key('direct-invite-accept-confirm')));
    await tester.pumpAndSettle();

    expect(find.textContaining('Invite not accepted'), findsOneWidget);
    expect(find.textContaining('expired invite'), findsOneWidget);
    // The editor stays open with the rejected text, mirroring the TUI prompt,
    // so the user can correct a paste instead of losing it.
    final field = tester.widget<TextField>(
      find.byKey(const Key('direct-invite-input')),
    );
    expect(field.controller?.text, '{"signed":"expired"}');
  });

  testWidgets('accepts a scanned invite via the camera seam', (tester) async {
    _useTallSurface(tester);
    final previousScanner = scanInviteQrOverride;
    scanInviteQrOverride = (_) async => '{"scanned":"invite"}';
    addTearDown(() => scanInviteQrOverride = previousScanner);

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-scan')));
    await tester.pumpAndSettle();

    expect(
      fake.calls.where((call) => call.method == 'acceptDirectInvite'),
      hasLength(1),
    );
    expect(fake.calls.last.argument, '{"scanned":"invite"}');
    expect(find.text('Verified invite'), findsOneWidget);
  });

  testWidgets('rejected scan reopens the editor prefilled', (tester) async {
    _useTallSurface(tester);
    final previousScanner = scanInviteQrOverride;
    scanInviteQrOverride = (_) async => '{"scanned":"bad"}';
    addTearDown(() => scanInviteQrOverride = previousScanner);
    fake.acceptDirectInviteOverride = (_) => throw StateError('expired');

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-scan')));
    await tester.pumpAndSettle();

    final field = tester.widget<TextField>(
      find.byKey(const Key('direct-invite-input')),
    );
    expect(field.controller?.text, '{"scanned":"bad"}');
    expect(find.textContaining('Invite not accepted'), findsOneWidget);
  });

  testWidgets('scan cancel does not call accept', (tester) async {
    _useTallSurface(tester);
    final previousScanner = scanInviteQrOverride;
    scanInviteQrOverride = (_) async => null;
    addTearDown(() => scanInviteQrOverride = previousScanner);

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-scan')));
    await tester.pumpAndSettle();

    expect(
      fake.calls.where((call) => call.method == 'acceptDirectInvite'),
      isEmpty,
    );
  });

  testWidgets('cancelled scan can be followed by paste accept', (tester) async {
    _useTallSurface(tester);
    final previousScanner = scanInviteQrOverride;
    scanInviteQrOverride = (_) async => null;
    addTearDown(() => scanInviteQrOverride = previousScanner);

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('direct-invite-scan')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('direct-invite-accept')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('direct-invite-input')),
      '{"signed":"pasted-after-cancel"}',
    );
    await tester.tap(find.byKey(const Key('direct-invite-accept-confirm')));
    await tester.pumpAndSettle();

    final acceptCalls = fake.calls
        .where((call) => call.method == 'acceptDirectInvite')
        .toList();
    expect(acceptCalls, hasLength(1));
    expect(acceptCalls.single.argument, '{"signed":"pasted-after-cancel"}');
  });

  testWidgets('generate then scan flow accepts the same invite', (
    tester,
  ) async {
    _useTallSurface(tester);
    final copied = _mockClipboard(tester);
    fake.directInviteCandidatesValue = const ['/ip4/203.0.113.9/tcp/4001'];
    final previousScanner = scanInviteQrOverride;
    addTearDown(() => scanInviteQrOverride = previousScanner);

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('direct-invite-generate')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-generate-confirm')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('direct-invite-qr')), findsOneWidget);
    expect(copied, hasLength(1));

    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();

    scanInviteQrOverride = (_) async => copied.single;
    await tester.tap(find.byKey(const Key('direct-invite-scan')));
    await tester.pumpAndSettle();

    final acceptCalls = fake.calls
        .where((call) => call.method == 'acceptDirectInvite')
        .toList();
    expect(acceptCalls, hasLength(1));
    expect(acceptCalls.single.argument, copied.single);
  });

  testWidgets('generate failure shows the Rust-owned notice', (tester) async {
    _useTallSurface(tester);
    fake.directInviteCandidatesValue = const ['/ip4/203.0.113.9/tcp/4001'];
    fake.directInviteGenerateFailedNoticeOverride = (error) async =>
        'RUST-OWNED generate fail: $error';
    fake.generateDirectInviteOverride = (_, _) =>
        throw StateError('no addresses');

    await tester.pumpWidget(_app());
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-generate')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('direct-invite-generate-confirm')));
    await tester.pumpAndSettle();

    expect(
      find.text('RUST-OWNED generate fail: Bad state: no addresses'),
      findsOneWidget,
    );
  });
}
