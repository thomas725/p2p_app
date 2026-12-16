// Widget tests for the share detail network actions. The widget uses injected
// callbacks for network actions and the global NodeApi for Rust-owned notices.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/api.dart' show MobileShare;
import 'package:p2p_app_flutter/src/screens/share_network.dart';

import '../helpers/fake_node_api.dart';

MobileShare makeShare() => const MobileShare(
  shareId: 'share-a',
  ownerUserId: 'user-owner',
  name: 'Docs',
  kind: 'private',
  publicWrite: false,
  localRoot: null,
  revision: 4,
);

Widget networkApp({
  required List<String> peerIds,
  required Future<void> Function(String shareId, String peerId)
  onRequestManifest,
  required Future<void> Function(String shareId, String peerId) onReadvertise,
  Future<void> Function()? onCompleted,
}) => MaterialApp(
  home: Scaffold(
    body: ShareNetworkSection(
      share: makeShare(),
      peerIds: peerIds,
      onRequestManifest: onRequestManifest,
      onReadvertise: onReadvertise,
      onCompleted: onCompleted,
    ),
  ),
);

Future<void> selectPeer(WidgetTester tester, String peerId) async {
  await tester.tap(find.byKey(const Key('share-network-peer')));
  await tester.pumpAndSettle();
  await tester.tap(find.text(peerId).last);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('no peers explains why actions are unavailable', (tester) async {
    final previous = nodeApi;
    final fake = FakeNodeApi();
    fake.shareNetworkNoPeersPlaceholderOverride = () async =>
        'RUST-OWNED: connect a peer for share actions';
    nodeApi = fake;
    addTearDown(() => nodeApi = previous);

    await tester.pumpWidget(
      networkApp(
        peerIds: const [],
        onRequestManifest: (_, _) async {},
        onReadvertise: (_, _) async {},
      ),
    );
    await tester.pumpAndSettle();

    expect(
      find.text('RUST-OWNED: connect a peer for share actions'),
      findsOneWidget,
    );
    expect(find.byKey(const Key('share-network-peer')), findsNothing);
    expect(find.byKey(const Key('share-network-refresh')), findsNothing);
  });

  testWidgets('manifest refresh sends the share id and chosen peer', (
    tester,
  ) async {
    final calls = <List<String>>[];
    var completions = 0;
    await tester.pumpWidget(
      networkApp(
        peerIds: const ['peer-1', 'peer-2'],
        onRequestManifest: (shareId, peerId) async {
          calls.add([shareId, peerId]);
        },
        onReadvertise: (_, _) async {},
        onCompleted: () async => completions++,
      ),
    );
    await tester.pump();

    await selectPeer(tester, 'peer-2');
    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', 'peer-2'],
    ]);
    expect(completions, 1);
  });

  testWidgets('readvertise passes only the share and peer ids', (tester) async {
    final calls = <List<String>>[];
    await tester.pumpWidget(
      networkApp(
        peerIds: const ['peer-1', 'peer-2'],
        onRequestManifest: (_, _) async {},
        onReadvertise: (shareId, peerId) async {
          calls.add([shareId, peerId]);
        },
      ),
    );
    await tester.pump();

    await selectPeer(tester, 'peer-2');
    await tester.tap(find.byKey(const Key('share-network-readvertise')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', 'peer-2'],
    ]);
  });

  testWidgets('a stale peer selection resets when peers change', (
    tester,
  ) async {
    final calls = <List<String>>[];
    var peerIds = ['peer-1', 'peer-2'];
    late StateSetter rebuild;
    await tester.pumpWidget(
      StatefulBuilder(
        builder: (context, setState) {
          rebuild = setState;
          return networkApp(
            peerIds: peerIds,
            onRequestManifest: (shareId, peerId) async {
              calls.add([shareId, peerId]);
            },
            onReadvertise: (_, _) async {},
          );
        },
      ),
    );
    await tester.pump();

    await selectPeer(tester, 'peer-2');
    rebuild(() => peerIds = ['peer-3']);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', 'peer-3'],
    ]);
  });

  testWidgets('a preferred peer survives list changes and reconnection', (
    tester,
  ) async {
    final calls = <List<String>>[];
    var peerIds = ['peer-1', 'peer-2'];
    late StateSetter rebuild;
    await tester.pumpWidget(
      StatefulBuilder(
        builder: (context, setState) {
          rebuild = setState;
          return networkApp(
            peerIds: peerIds,
            onRequestManifest: (shareId, peerId) async {
              calls.add([shareId, peerId]);
            },
            onReadvertise: (_, _) async {},
          );
        },
      ),
    );
    await tester.pump();
    await selectPeer(tester, 'peer-2');

    // A reorder that still contains our choice must not discard it.
    rebuild(() => peerIds = ['peer-2', 'peer-3']);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();
    expect(calls.last, ['share-a', 'peer-2']);

    // Losing the peer falls back to the first connected peer ...
    rebuild(() => peerIds = ['peer-3']);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();
    expect(calls.last, ['share-a', 'peer-3']);

    // ... and reconnecting restores the explicit preference.
    rebuild(() => peerIds = ['peer-3', 'peer-2']);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();
    expect(calls.last, ['share-a', 'peer-2']);
  });

  testWidgets('network failures show an inline error', (tester) async {
    final previous = nodeApi;
    final fake = FakeNodeApi();
    fake.shareManifestRequestFailedNoticeOverride =
        ({required String error}) async => 'RUST-OWNED manifest fail: $error';
    nodeApi = fake;
    addTearDown(() => nodeApi = previous);

    var completions = 0;
    await tester.pumpWidget(
      networkApp(
        peerIds: const ['peer-1'],
        onRequestManifest: (_, _) async => throw Exception('access denied'),
        onReadvertise: (_, _) async {},
        onCompleted: () async => completions++,
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-network-error')), findsOneWidget);
    expect(
      find.text('RUST-OWNED manifest fail: Exception: access denied'),
      findsOneWidget,
    );
    expect(completions, 0);
  });

  testWidgets('manifest refresh shows Rust-owned success notice', (
    tester,
  ) async {
    final previous = nodeApi;
    final fake = FakeNodeApi();
    fake.shareManifestRequestedNoticeOverride =
        ({required String peerId}) async => 'RUST-OWNED requested: $peerId';
    nodeApi = fake;
    addTearDown(() => nodeApi = previous);

    await tester.pumpWidget(
      networkApp(
        peerIds: const ['peer-1'],
        onRequestManifest: (_, _) async {},
        onReadvertise: (_, _) async {},
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();

    expect(find.text('RUST-OWNED requested: peer-1'), findsOneWidget);
  });

  testWidgets('re-advertise shows Rust-owned success notice', (tester) async {
    final previous = nodeApi;
    final fake = FakeNodeApi();
    fake.shareReadvertisedNoticeOverride = ({required String peerId}) async =>
        'RUST-OWNED readvertised: $peerId';
    nodeApi = fake;
    addTearDown(() => nodeApi = previous);

    await tester.pumpWidget(
      networkApp(
        peerIds: const ['peer-1'],
        onRequestManifest: (_, _) async {},
        onReadvertise: (_, _) async {},
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const Key('share-network-readvertise')));
    await tester.pumpAndSettle();

    expect(find.text('RUST-OWNED readvertised: peer-1'), findsOneWidget);
  });

  testWidgets('re-advertise failure shows Rust-owned notice', (tester) async {
    final previous = nodeApi;
    final fake = FakeNodeApi();
    fake.shareReadvertiseFailedNoticeOverride =
        ({required String error}) async =>
            'RUST-OWNED readvertise fail: $error';
    nodeApi = fake;
    addTearDown(() => nodeApi = previous);

    await tester.pumpWidget(
      networkApp(
        peerIds: const ['peer-1'],
        onRequestManifest: (_, _) async {},
        onReadvertise: (_, _) async => throw Exception('nope'),
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const Key('share-network-readvertise')));
    await tester.pumpAndSettle();

    expect(
      find.text('RUST-OWNED readvertise fail: Exception: nope'),
      findsOneWidget,
    );
  });
}
