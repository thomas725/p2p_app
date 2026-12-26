// Widget tests for the file-share list and detail routes, including the
// optional private-share grant editor.
//
// The list/detail pages are mostly pure UI: share rows come from Home and detail
// loaders/edit callbacks are injected (the same seam pattern as PeerInfoScreen).
// ShareList's empty state resolves Rust-owned placeholder strings via NodeApi,
// so tests install a FakeNodeApi.

import 'dart:async' show Completer;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/rust/api.dart'
    show MobileShare, MobileShareGrant;
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareEntry, ShareManifest;
import 'package:p2p_app_flutter/src/screens/share_list.dart';
import 'package:p2p_app_flutter/src/util/share_peers.dart'
    show connectedPeerDropdown, connectedShareActionPeerIds, effectiveSharePeer;
import 'package:p2p_app_flutter/src/data/node_api.dart';

import '../helpers/fake_node_api.dart';

MobileShare makeShare(
  String id, {
  required String name,
  required String kind,
  int revision = 1,
  String? localRoot,
  String ownerUserId = 'user-owner',
  bool publicWrite = false,
}) => MobileShare(
  shareId: id,
  ownerUserId: ownerUserId,
  name: name,
  kind: kind,
  publicWrite: publicWrite,
  localRoot: localRoot,
  revision: revision,
);

Widget listApp({
  required List<MobileShare> shares,
  required void Function(MobileShare) onOpen,
  Future<void> Function(String name)? onCreate,
}) => MaterialApp(
  home: Scaffold(
    body: ShareList(
      shares: shares,
      onOpenShare: onOpen,
      onCreateShare: onCreate,
    ),
  ),
);

Widget detailApp({
  required Future<List<MobileShareGrant>> Function(String) loadGrants,
  Future<ShareManifest?> Function(String)? loadManifest,
  Future<void> Function(String, String, String)? onSetGrant,
  Future<void> Function(String, String)? onRemoveGrant,
  Future<void> Function(String)? onDeleteShare,
  Future<MobileShare> Function(String, String?)? onBindShare,
  Future<MobileShare> Function(String, String)? onSnapshotShare,
  Future<ShareManifest> Function(String, List<String>, {bool allowSymlinks})?
  onAddFiles,
  Future<String?> Function()? pickDirectory,
  Future<List<String>?> Function()? pickFiles,
  String? localRoot,
  int revision = 1,
}) => MaterialApp(
  home: ShareDetailScreen(
    share: makeShare(
      'share-a',
      name: 'Docs',
      kind: 'private',
      revision: revision,
      localRoot: localRoot,
    ),
    loadManifest: loadManifest ?? ((_) async => null),
    loadGrants: loadGrants,
    onSetGrant: onSetGrant,
    onRemoveGrant: onRemoveGrant,
    onDeleteShare: onDeleteShare,
    onBindShare: onBindShare,
    onSnapshotShare: onSnapshotShare,
    onAddFiles: onAddFiles,
    pickDirectory: pickDirectory,
    pickFiles: pickFiles,
  ),
);

void main() {
  final previousNodeApi = nodeApi;
  setUp(() => nodeApi = FakeNodeApi());
  tearDown(() => nodeApi = previousNodeApi);

  test(
    'share action peers are the connected set in deterministic ID order',
    () {
      expect(
        connectedShareActionPeerIds(const ['peer-b', 'peer-a', 'peer-b']),
        ['peer-a', 'peer-b'],
      );
      expect(connectedShareActionPeerIds(const <String>[]), isEmpty);
    },
  );

  test('a peer preference is used only while it is connected', () {
    expect(effectiveSharePeer(const ['peer-a', 'peer-b'], 'peer-b'), 'peer-b');
    // A disconnected preference falls back to the canonical first peer, and
    // coming back online restores the user's choice without re-selecting it.
    expect(effectiveSharePeer(const ['peer-a'], 'peer-b'), 'peer-a');
    expect(effectiveSharePeer(const ['peer-a', 'peer-b'], 'peer-b'), 'peer-b');
    expect(effectiveSharePeer(const [], 'peer-b'), isNull);
    expect(effectiveSharePeer(const ['peer-a', 'peer-b'], null), 'peer-a');
  });

  testWidgets('share list shows Rust-owned last-event label', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ShareList(
            shares: [makeShare('share-a', name: 'Docs', kind: 'private')],
            onOpenShare: (_) {},
            notice: 'peer accepted offer',
          ),
        ),
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('shares-last-event')), findsOneWidget);
    expect(find.text('Last event: peer accepted offer'), findsOneWidget);
  });

  testWidgets('share list uses shared kind label in subtitle', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ShareList(
            shares: [
              makeShare('share-a', name: 'Docs', kind: 'public', revision: 2),
            ],
            onOpenShare: (_) {},
          ),
        ),
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(find.text('public · rev 2'), findsOneWidget);
  });

  testWidgets('empty share list shows Rust-owned hint by discovery state', (
    tester,
  ) async {
    Future<void> pumpList({required bool hasDiscoveredOffers}) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: ShareList(
              shares: const [],
              onOpenShare: (_) {},
              hasDiscoveredOffers: hasDiscoveredOffers,
            ),
          ),
        ),
      );
      await tester.pump();
      await tester.pump();
    }

    await pumpList(hasDiscoveredOffers: false);
    expect(find.text('No shares yet.'), findsOneWidget);
    expect(
      find.text('Create a private share or wait for a peer to offer one.'),
      findsOneWidget,
    );

    await pumpList(hasDiscoveredOffers: true);
    expect(find.text('No shares yet.'), findsOneWidget);
    expect(
      find.text('Create a private share or accept a discovered offer.'),
      findsOneWidget,
    );
  });

  testWidgets('share detail shows shared kind and public-write labels', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare(
            'share-a',
            name: 'Docs',
            kind: 'public',
            publicWrite: true,
          ),
          loadManifest: (_) async => null,
          loadGrants: (_) async => const [],
        ),
      ),
    );
    await tester.pump();

    expect(find.text('public'), findsWidgets);
    expect(find.text('yes'), findsWidgets);
  });

  testWidgets('share detail shows shared local-root not-bound label', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare('share-a', name: 'Docs', kind: 'private'),
          loadManifest: (_) async => null,
          loadGrants: (_) async => const [],
        ),
      ),
    );
    await tester.pump();

    expect(find.text('Not bound on this device'), findsOneWidget);
  });

  testWidgets('share detail shows copy share ID action', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare('share-a', name: 'Docs', kind: 'private'),
          loadManifest: (_) async => null,
          loadGrants: (_) async => const [],
        ),
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('share-copy-id')), findsOneWidget);
  });

  testWidgets('detail follows the live share row and Last event notice', (
    tester,
  ) async {
    final rows = ValueNotifier<List<MobileShare>>([
      makeShare('share-a', name: 'Docs', kind: 'private', revision: 1),
    ]);
    final notice = ValueNotifier<String?>(null);
    addTearDown(rows.dispose);
    addTearDown(notice.dispose);
    var manifestLoads = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: rows.value.first,
          shareRows: rows,
          notice: notice,
          loadManifest: (_) async {
            manifestLoads++;
            return null;
          },
          loadGrants: (_) async => const [],
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('share-detail-last-event')), findsNothing);
    expect(manifestLoads, 1);

    rows.value = [
      makeShare('share-a', name: 'Docs', kind: 'private', revision: 3),
    ];
    notice.value = 'Docs manifest updated by peer-1 (share-a, rev 3)';
    await tester.pumpAndSettle();

    expect(find.text('3'), findsOneWidget);
    expect(find.byKey(const Key('share-detail-last-event')), findsOneWidget);
    expect(
      find.text('Last event: Docs manifest updated by peer-1 (share-a, rev 3)'),
      findsOneWidget,
    );
    expect(manifestLoads, 2);
  });

  testWidgets('a stale live-row reload cannot overwrite a newer snapshot', (
    tester,
  ) async {
    final rows = ValueNotifier<List<MobileShare>>([
      makeShare('share-a', name: 'Docs', kind: 'private', revision: 1),
    ]);
    addTearDown(rows.dispose);
    final manifestGates = <Completer<ShareManifest?>>[];
    final grantGates = <Completer<List<MobileShareGrant>>>[];

    ShareManifest manifest(String path, int revision) => ShareManifest(
      shareId: 'share-a',
      name: 'Docs',
      revision: BigInt.from(revision),
      entries: [
        ShareEntry(
          path: path,
          fileId: 'abcdef0123456789',
          size: BigInt.from(12),
          mime: 'text/plain',
          sizeLabel: '12 B',
        ),
      ],
    );

    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: rows.value.first,
          shareRows: rows,
          loadManifest: (_) {
            final gate = Completer<ShareManifest?>();
            manifestGates.add(gate);
            return gate.future;
          },
          loadGrants: (_) {
            final gate = Completer<List<MobileShareGrant>>();
            grantGates.add(gate);
            return gate.future;
          },
        ),
      ),
    );
    await tester.pump();
    expect(manifestGates, hasLength(1));
    expect(grantGates, isEmpty);

    // The canonical row changes before the first read finishes, starting a
    // second load that is allowed to win.
    rows.value = [
      makeShare('share-a', name: 'Docs', kind: 'private', revision: 3),
    ];
    await tester.pump();
    expect(manifestGates, hasLength(2));

    manifestGates[1].complete(manifest('docs/fresh.md', 3));
    await tester.pump();
    expect(grantGates, hasLength(1));
    grantGates[0].complete(const [
      MobileShareGrant(userId: 'user-friend', mode: 'readonly'),
    ]);
    await tester.pumpAndSettle();
    expect(find.text('docs/fresh.md'), findsOneWidget);
    expect(find.text('user-friend'), findsOneWidget);

    // The first read finishes later with the old revision; its result must be
    // ignored because the generation moved on.
    manifestGates[0].complete(manifest('docs/stale.md', 1));
    await tester.pump();
    grantGates[1].complete(const [
      MobileShareGrant(userId: 'user-stale', mode: 'readwrite'),
    ]);
    await tester.pumpAndSettle();
    expect(find.text('docs/fresh.md'), findsOneWidget);
    expect(find.text('docs/stale.md'), findsNothing);
    expect(find.text('user-friend'), findsOneWidget);
    expect(find.text('user-stale'), findsNothing);
  });

  testWidgets('Rust-built share notice renders verbatim as Last event', (
    tester,
  ) async {
    const notice = 'Holiday photos offered by peer-offer (share-1, rev 7)';
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ShareList(
            shares: const [],
            onOpenShare: (_) {},
            notice: notice,
          ),
        ),
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('shares-last-event')), findsOneWidget);
    expect(find.text('Last event: $notice'), findsOneWidget);
  });

  testWidgets('empty state explains where shares come from', (tester) async {
    await tester.pumpWidget(listApp(shares: const [], onOpen: (_) {}));
    await tester.pump();
    await tester.pump();

    expect(find.text('Shares (0)'), findsOneWidget);
    expect(find.text('No shares yet.'), findsOneWidget);
    expect(
      find.text('Create a private share or wait for a peer to offer one.'),
      findsOneWidget,
    );
  });

  testWidgets('empty state hints at discovered offers when available', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ShareList(
            shares: const [],
            onOpenShare: (_) {},
            hasDiscoveredOffers: true,
          ),
        ),
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(find.text('No shares yet.'), findsOneWidget);
    expect(
      find.text('Create a private share or accept a discovered offer.'),
      findsOneWidget,
    );
  });

  testWidgets('renders share rows and opens the tapped share', (tester) async {
    final opened = <MobileShare>[];
    await tester.pumpWidget(
      listApp(
        shares: [
          makeShare('share-a', name: 'Docs', kind: 'private', revision: 2),
          makeShare(
            'share-b',
            name: 'Photos',
            kind: 'public',
            localRoot: '/storage/photos',
          ),
        ],
        onOpen: opened.add,
      ),
    );
    await tester.pump();

    expect(find.text('Shares (2)'), findsOneWidget);
    expect(find.text('Docs'), findsOneWidget);
    expect(find.text('private · rev 2'), findsOneWidget);
    expect(find.text('public · rev 1 · bound'), findsOneWidget);

    await tester.tap(find.byKey(const Key('share-row-share-b')));
    await tester.pump();
    expect(opened.single.shareId, 'share-b');
  });

  testWidgets('list screen exposes discovery when Home supplies a callback', (
    tester,
  ) async {
    var taps = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: ShareListScreen(
          shares: const [],
          onOpenShare: (_) {},
          onDiscoverShares: () => taps++,
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('shares-discover')), findsOneWidget);
    await tester.tap(find.byKey(const Key('shares-discover')));
    expect(taps, 1);
  });

  testWidgets(
    'list screen exposes creation only when Home supplies a callback',
    (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: ShareListScreen(shares: const [], onOpenShare: (_) {}),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('shares-create')), findsNothing);

      await tester.pumpWidget(
        MaterialApp(
          home: ShareListScreen(
            shares: const [],
            onOpenShare: (_) {},
            onCreateShare: (_) async {},
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('shares-create')), findsOneWidget);
    },
  );

  testWidgets('list screen follows the share notifier while open', (
    tester,
  ) async {
    final rows = ValueNotifier<List<MobileShare>>([
      makeShare('share-a', name: 'Docs', kind: 'private'),
    ]);
    addTearDown(rows.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: ShareListScreen(
          shares: rows.value,
          shareRows: rows,
          onOpenShare: (_) {},
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Docs'), findsOneWidget);

    rows.value = const [];
    await tester.pumpAndSettle();

    expect(find.text('No shares yet.'), findsOneWidget);
    expect(
      find.text('Create a private share or wait for a peer to offer one.'),
      findsOneWidget,
    );
  });

  testWidgets('create sends the trimmed name and closes the dialog', (
    tester,
  ) async {
    final names = <String>[];
    await tester.pumpWidget(
      listApp(
        shares: const [],
        onOpen: (_) {},
        onCreate: (name) async => names.add(name),
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const Key('shares-create')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('share-create-name')),
      '  Holiday photos  ',
    );
    await tester.tap(find.byKey(const Key('share-create-submit')));
    await tester.pumpAndSettle();

    expect(names, ['Holiday photos']);
    expect(find.byKey(const Key('share-create-name')), findsNothing);
  });

  testWidgets('empty name never calls the creator', (tester) async {
    final names = <String>[];
    await tester.pumpWidget(
      listApp(
        shares: const [],
        onOpen: (_) {},
        onCreate: (name) async => names.add(name),
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const Key('shares-create')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('share-create-name')), '   ');
    await tester.tap(find.byKey(const Key('share-create-submit')));
    await tester.pumpAndSettle();

    expect(names, isEmpty);
    expect(find.text('Create private share'), findsOneWidget);
  });

  testWidgets('create failure stays in the dialog with an error', (
    tester,
  ) async {
    await tester.pumpWidget(
      listApp(
        shares: const [],
        onOpen: (_) {},
        onCreate: (_) async => throw Exception('invalid name'),
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const Key('shares-create')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('share-create-name')),
      'Photos',
    );
    await tester.tap(find.byKey(const Key('share-create-submit')));
    await tester.pumpAndSettle();

    expect(find.text('Create private share'), findsOneWidget);
    expect(find.byKey(const Key('share-create-dialog-error')), findsOneWidget);
    expect(
      find.text('Could not create share: Exception: invalid name'),
      findsOneWidget,
    );
  });

  testWidgets('detail shows overview, grants and manifest files', (
    tester,
  ) async {
    final manifest = ShareManifest(
      shareId: 'share-a',
      name: 'Docs',
      revision: BigInt.from(2),
      entries: [
        ShareEntry(
          path: 'docs/readme.md',
          fileId: 'abcdef0123456789',
          size: BigInt.from(12),
          mime: 'text/plain',
          sizeLabel: '12 B',
        ),
      ],
    );
    (nodeApi as FakeNodeApi).shareLocalRootNotBoundOverride = () async =>
        'RUST_NOT_BOUND';
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare(
            'share-a',
            name: 'Docs',
            kind: 'private',
            revision: 2,
          ),
          loadManifest: (_) async => manifest,
          loadGrants: (_) async => const [
            MobileShareGrant(userId: 'user-friend', mode: 'readonly'),
          ],
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Share ID'), findsOneWidget);
    expect(find.text('share-a'), findsOneWidget);
    expect(find.text('Owner'), findsOneWidget);
    expect(find.text('user-owner'), findsOneWidget);
    expect(find.text('Revision'), findsOneWidget);
    expect(find.text('RUST_NOT_BOUND'), findsOneWidget);
    expect(find.text('Not bound on this device'), findsNothing);
    expect(find.text('Grants'), findsOneWidget);
    expect(find.text('user-friend'), findsOneWidget);
    expect(find.text('readonly'), findsOneWidget);
    expect(find.text('Manifest files'), findsOneWidget);
    expect(find.text('docs/readme.md'), findsOneWidget);
    // The short file id is the *tail* (`shortIdTail`), matching Rust's
    // `fmt::short_peer_id` rule the TUI uses.
    expect(find.text('12 B · 23456789…'), findsOneWidget);
  });

  testWidgets('bind uses the picked directory and shows Rust-returned root', (
    tester,
  ) async {
    final calls = <List<String?>>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        pickDirectory: () async => '/tmp/docs',
        onBindShare: (shareId, root) async {
          calls.add([shareId, root]);
          return makeShare(
            shareId,
            name: 'Docs',
            kind: 'private',
            localRoot: root,
          );
        },
        onSnapshotShare: (_, _) async => throw StateError('not used'),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Local files'), findsOneWidget);
    expect(find.byKey(const Key('share-folder-bind')), findsOneWidget);
    expect(find.byKey(const Key('share-folder-clear')), findsNothing);

    await tester.tap(find.byKey(const Key('share-folder-bind')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', '/tmp/docs'],
    ]);
    expect(find.text('/tmp/docs'), findsOneWidget);
    expect(find.byKey(const Key('share-folder-clear')), findsOneWidget);
  });

  testWidgets('cancelling the directory picker never calls bind', (
    tester,
  ) async {
    var picks = 0;
    var binds = 0;
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        pickDirectory: () async {
          picks++;
          return null;
        },
        onBindShare: (_, _) async {
          binds++;
          return makeShare('share-a', name: 'Docs', kind: 'private');
        },
        onSnapshotShare: (_, _) async => throw StateError('not used'),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-folder-bind')));
    await tester.pumpAndSettle();

    expect(picks, 1);
    expect(binds, 0);
    expect(find.byKey(const Key('share-folder-error')), findsNothing);
  });

  testWidgets('clearing a bound folder sends a null root', (tester) async {
    final calls = <List<String?>>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        localRoot: '/tmp/docs',
        onBindShare: (shareId, root) async {
          calls.add([shareId, root]);
          return makeShare(
            shareId,
            name: 'Docs',
            kind: 'private',
            localRoot: root,
          );
        },
        onSnapshotShare: (_, _) async => throw StateError('not used'),
        pickDirectory: () async => '/tmp/never-picked',
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-folder-clear')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', null],
    ]);
    expect(find.text('Not bound on this device'), findsOneWidget);
    expect(find.byKey(const Key('share-folder-clear')), findsNothing);
  });

  testWidgets('add files uses the picker and calls the native callback', (
    tester,
  ) async {
    final calls = <({String shareId, List<String> paths})>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        pickFiles: () async => ['/tmp/notes.txt'],
        onAddFiles: (shareId, paths, {allowSymlinks = false}) async {
          calls.add((shareId: shareId, paths: paths));
          return ShareManifest(
            shareId: 'share-a',
            name: 'Docs',
            revision: BigInt.from(2),
            entries: [
              ShareEntry(
                path: 'notes.txt',
                fileId: 'abcdef0123456789',
                size: BigInt.from(5),
                sizeLabel: '5 B',
              ),
            ],
          );
        },
        onBindShare: (_, _) async => throw StateError('not used'),
        onSnapshotShare: (_, _) async => throw StateError('not used'),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-add-files')), findsOneWidget);
    await tester.tap(find.byKey(const Key('share-add-files')));
    await tester.pumpAndSettle();

    expect(calls, hasLength(1));
    expect(calls.single.shareId, 'share-a');
    expect(calls.single.paths, ['/tmp/notes.txt']);
  });

  testWidgets('file picker failure restores the share action controls', (
    tester,
  ) async {
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        pickFiles: () async => throw StateError('picker unavailable'),
        onAddFiles: (_, _, {allowSymlinks = false}) async =>
            throw StateError('must not add'),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-add-files')));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to pick files: Bad state: picker unavailable'),
      findsOneWidget,
    );
    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('share-add-files')))
          .onPressed,
      isNotNull,
    );
  });

  testWidgets('symlink rejection shows warning and retries with override', (
    tester,
  ) async {
    final calls =
        <({String shareId, List<String> paths, bool allowSymlinks})>[];
    var first = true;
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        pickFiles: () async => ['/tmp/link.txt'],
        onAddFiles: (shareId, paths, {allowSymlinks = false}) async {
          calls.add((
            shareId: shareId,
            paths: paths,
            allowSymlinks: allowSymlinks,
          ));
          if (first) {
            first = false;
            throw Exception('share source contains a symlink: /tmp/link.txt');
          }
          return ShareManifest(
            shareId: 'share-a',
            name: 'Docs',
            revision: BigInt.from(2),
            entries: const [],
          );
        },
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-add-files')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('share-symlink-override-dialog')),
      findsOneWidget,
    );
    await tester.tap(find.byKey(const Key('share-symlink-override-confirm')));
    await tester.pumpAndSettle();

    expect(calls, hasLength(2));
    expect(calls[0].allowSymlinks, isFalse);
    expect(calls[1].allowSymlinks, isTrue);
    expect(calls[1].paths, ['/tmp/link.txt']);
  });

  testWidgets('directory picker failure restores the share action controls', (
    tester,
  ) async {
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        pickDirectory: () async => throw StateError('picker unavailable'),
        onBindShare: (_, _) async => throw StateError('must not bind'),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-folder-bind')));
    await tester.pumpAndSettle();

    expect(
      find.text('Failed to pick folder: Bad state: picker unavailable'),
      findsOneWidget,
    );
    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('share-folder-bind')))
          .onPressed,
      isNotNull,
    );
  });

  testWidgets('local file actions are disabled while one is in flight', (
    tester,
  ) async {
    final addCompleter = Completer<ShareManifest>();
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        localRoot: '/tmp/docs',
        pickDirectory: () async => '/tmp/other',
        pickFiles: () async => ['/tmp/notes.txt'],
        onBindShare: (shareId, root) async =>
            makeShare(shareId, name: 'Docs', kind: 'private', localRoot: root),
        onSnapshotShare: (shareId, root) async => makeShare(
          shareId,
          name: 'Docs',
          kind: 'private',
          localRoot: root,
          revision: 2,
        ),
        onAddFiles: (_, _, {allowSymlinks = false}) => addCompleter.future,
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-add-files')));
    await tester.pump();

    final bindButton = tester.widget<FilledButton>(
      find.byKey(const Key('share-folder-bind')),
    );
    final clearButton = tester.widget<OutlinedButton>(
      find.byKey(const Key('share-folder-clear')),
    );
    final addButton = tester.widget<FilledButton>(
      find.byKey(const Key('share-add-files')),
    );
    final snapshotButton = tester.widget<FilledButton>(
      find.byKey(const Key('share-folder-snapshot')),
    );
    expect(bindButton.onPressed, isNull);
    expect(clearButton.onPressed, isNull);
    expect(addButton.onPressed, isNull);
    expect(snapshotButton.onPressed, isNull);

    addCompleter.complete(
      ShareManifest(
        shareId: 'share-a',
        name: 'Docs',
        revision: BigInt.from(2),
        entries: const [],
      ),
    );
    await tester.pumpAndSettle();

    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('share-add-files')))
          .onPressed,
      isNotNull,
    );
  });

  testWidgets('snapshot uses the bound root and refreshes the detail', (
    tester,
  ) async {
    final calls = <List<String>>[];
    var manifestLoads = 0;
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        loadManifest: (_) async {
          manifestLoads++;
          return null;
        },
        localRoot: '/tmp/docs',
        revision: 2,
        onBindShare: (_, _) async => throw StateError('not used'),
        onSnapshotShare: (shareId, root) async {
          calls.add([shareId, root]);
          return makeShare(
            shareId,
            name: 'Docs',
            kind: 'private',
            revision: 3,
            localRoot: root,
          );
        },
      ),
    );
    await tester.pumpAndSettle();
    expect(manifestLoads, 1);

    await tester.tap(find.byKey(const Key('share-folder-snapshot')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', '/tmp/docs'],
    ]);
    expect(find.text('Revision'), findsOneWidget);
    expect(find.text('3'), findsOneWidget);
    expect(manifestLoads, 2);
  });

  testWidgets('snapshot without a bound root stays local and explains why', (
    tester,
  ) async {
    var snapshots = 0;
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        onBindShare: (_, _) async => throw StateError('not used'),
        onSnapshotShare: (_, _) async {
          snapshots++;
          return makeShare('share-a', name: 'Docs', kind: 'private');
        },
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-folder-snapshot')));
    await tester.pumpAndSettle();

    expect(snapshots, 0);
    expect(
      find.text('Bind a local folder before taking a snapshot.'),
      findsOneWidget,
    );
  });

  testWidgets('folder action failure stays inline', (tester) async {
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        pickDirectory: () async => '/tmp/docs',
        onBindShare: (_, _) async => throw Exception('not a directory'),
        onSnapshotShare: (_, _) async => throw StateError('not used'),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-folder-bind')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-folder-error')), findsOneWidget);
    expect(find.textContaining('Could not bind share folder:'), findsOneWidget);
  });

  testWidgets('clear folder binding failure stays inline', (tester) async {
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        localRoot: '/tmp/docs',
        onBindShare: (_, _) async => throw Exception('db locked'),
        onSnapshotShare: (_, _) async => throw StateError('not used'),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-folder-clear')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-folder-error')), findsOneWidget);
    expect(
      find.textContaining('Could not clear share folder:'),
      findsOneWidget,
    );
  });

  testWidgets('public shares do not render a grants section', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare('share-b', name: 'Photos', kind: 'public'),
          loadManifest: (_) async => null,
          loadGrants: (_) async => const [],
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Grants'), findsNothing);
    expect(find.text('No manifest yet.'), findsOneWidget);
  });

  testWidgets('owner can change visibility through the injected setter', (
    tester,
  ) async {
    final calls = <List<dynamic>>[];
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare('share-a', name: 'Docs', kind: 'private'),
          loadManifest: (_) async => null,
          loadGrants: (_) async => const [],
          ownUserId: 'user-owner',
          onSetVisibility: (shareId, kind, publicWrite) async {
            calls.add([shareId, kind, publicWrite]);
            return makeShare(
              shareId,
              name: 'Docs',
              kind: kind,
              publicWrite: publicWrite,
            );
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Access'), findsOneWidget);
    expect(find.byKey(const Key('share-visibility-private')), findsOneWidget);
    expect(find.byKey(const Key('share-visibility-public')), findsOneWidget);
    expect(find.byKey(const Key('share-public-write')), findsNothing);

    await tester.tap(find.byKey(const Key('share-visibility-public')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', 'public', false],
    ]);
    expect(find.byKey(const Key('share-public-write')), findsOneWidget);
    expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);

    await tester.ensureVisible(find.byKey(const Key('share-public-write')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-public-write')));
    await tester.pumpAndSettle();
    expect(calls.last, ['share-a', 'public', true]);
    expect(tester.widget<Switch>(find.byType(Switch)).value, isTrue);
  });

  testWidgets('visibility change shows Rust-owned notice', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare('share-a', name: 'Docs', kind: 'private'),
          loadManifest: (_) async => null,
          loadGrants: (_) async => const [],
          ownUserId: 'user-owner',
          onSetVisibility: (shareId, kind, publicWrite) async => makeShare(
            shareId,
            name: 'Docs',
            kind: kind,
            publicWrite: publicWrite,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-visibility-public')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 200));

    expect(find.text('Share is public (public write: no)'), findsOneWidget);
  });

  testWidgets('peer-owned shares have no visibility controls', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare(
            'share-a',
            name: 'Docs',
            kind: 'private',
            ownerUserId: 'peer-owner',
          ),
          loadManifest: (_) async => null,
          loadGrants: (_) async => const [],
          ownUserId: 'user-owner',
          onSetVisibility: (_, _, _) async => throw StateError('must not run'),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Access'), findsNothing);
    expect(find.byKey(const Key('share-visibility-private')), findsNothing);
    expect(find.byKey(const Key('share-visibility-public')), findsNothing);
  });

  testWidgets('refresh button re-runs both loaders', (tester) async {
    var manifestLoads = 0;
    var grantLoads = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare('share-a', name: 'Docs', kind: 'private'),
          loadManifest: (_) async {
            manifestLoads++;
            return null;
          },
          loadGrants: (_) async {
            grantLoads++;
            return const [];
          },
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(manifestLoads, 1);
    expect(grantLoads, 1);

    await tester.tap(find.byKey(const Key('share-detail-refresh')));
    await tester.pumpAndSettle();
    expect(manifestLoads, 2);
    expect(grantLoads, 2);
  });

  testWidgets('detail without edit callbacks stays read-only', (tester) async {
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [
          MobileShareGrant(userId: 'user-friend', mode: 'readonly'),
        ],
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Grants'), findsOneWidget);
    expect(find.byKey(const Key('share-grant-add')), findsNothing);
    expect(
      find.byKey(const Key('share-grant-revoke-user-friend')),
      findsNothing,
    );
    expect(find.text('Network'), findsNothing);
    expect(find.text('Publish revision'), findsNothing);
    expect(find.text('Local files'), findsNothing);
  });

  testWidgets('network actions reload the detail after success', (
    tester,
  ) async {
    var manifestLoads = 0;
    var grantLoads = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare('share-a', name: 'Docs', kind: 'private'),
          loadManifest: (_) async {
            manifestLoads++;
            return null;
          },
          loadGrants: (_) async {
            grantLoads++;
            return const [];
          },
          peerIds: const ['peer-1'],
          onRequestManifest: (_, _) async {},
          onReadvertise: (_, _) async {},
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Network'), findsOneWidget);
    expect(find.byKey(const Key('share-network-refresh')), findsOneWidget);
    expect(find.byKey(const Key('share-network-readvertise')), findsOneWidget);
    expect(manifestLoads, 1);
    expect(grantLoads, 1);

    await tester.ensureVisible(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-network-refresh')));
    await tester.pumpAndSettle();
    expect(manifestLoads, 2);
    expect(grantLoads, 2);
  });

  testWidgets('publish editor submits the loaded manifest revision', (
    tester,
  ) async {
    final manifest = ShareManifest(
      shareId: 'share-a',
      name: 'Docs',
      revision: BigInt.from(2),
      entries: [
        ShareEntry(
          path: 'docs/readme.md',
          fileId: 'abcdef0123456789',
          size: BigInt.from(12),
          sizeLabel: '12 B',
        ),
        ShareEntry(
          path: 'docs/old.md',
          fileId: 'abcdef0123456788',
          size: BigInt.from(3),
          sizeLabel: '3 B',
        ),
      ],
    );
    final calls = <(String, BigInt, ShareManifest)>[];
    final revisions = <(String, List<String>)>[];
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare(
            'share-a',
            name: 'Docs',
            kind: 'private',
            revision: 2,
          ),
          loadManifest: (_) async => manifest,
          loadGrants: (_) async => const [],
          peerIds: const ['peer-1'],
          onReviseManifest: (shareId, removedPaths) async {
            revisions.add((shareId, removedPaths));
            return ShareManifest(
              shareId: shareId,
              name: 'Docs',
              revision: BigInt.from(3),
              entries: [
                ShareEntry(
                  path: 'docs/readme.md',
                  fileId: 'abcdef0123456789',
                  size: BigInt.from(12),
                  sizeLabel: '12 B',
                ),
              ],
            );
          },
          onPublish: (peerId, baseRevision, revised) async {
            calls.add((peerId, baseRevision, revised));
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Publish revision'), findsOneWidget);
    await tester.ensureVisible(
      find.byKey(const Key('share-publish-delete-docs/old.md')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-publish-delete-docs/old.md')));
    await tester.ensureVisible(find.byKey(const Key('share-publish-submit')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-publish-submit')));
    await tester.pumpAndSettle();

    expect(calls, hasLength(1));
    expect(calls.single.$1, 'peer-1');
    expect(calls.single.$2, BigInt.from(2));
    expect(calls.single.$3.entries.map((e) => e.path), ['docs/readme.md']);
  });

  testWidgets('publish editor submits the cached snapshot revision', (
    tester,
  ) async {
    final manifest = ShareManifest(
      shareId: 'share-a',
      name: 'Docs',
      revision: BigInt.from(2),
      entries: [
        ShareEntry(
          path: 'docs/readme.md',
          fileId: 'abcdef0123456789',
          size: BigInt.from(12),
          sizeLabel: '12 B',
        ),
      ],
    );
    final calls = <(String, BigInt, ShareManifest)>[];
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: makeShare(
            'share-a',
            name: 'Docs',
            kind: 'private',
            revision: 2,
          ),
          loadManifest: (_) async => manifest,
          loadGrants: (_) async => const [],
          peerIds: const ['peer-1'],
          onReviseManifest: (_, _) async => manifest,
          onPublish: (peerId, baseRevision, candidate) async {
            calls.add((peerId, baseRevision, candidate));
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.ensureVisible(
      find.byKey(const Key('share-publish-snapshot-submit')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-publish-snapshot-submit')));
    await tester.pumpAndSettle();

    expect(calls, hasLength(1));
    expect(calls.single.$1, 'peer-1');
    expect(calls.single.$2, BigInt.one);
    expect(calls.single.$3, same(manifest));
  });

  testWidgets('add grant sends the trimmed user and selected mode', (
    tester,
  ) async {
    final calls = <List<String>>[];
    var grants = <MobileShareGrant>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => List.unmodifiable(grants),
        onSetGrant: (shareId, userId, mode) async {
          calls.add([shareId, userId, mode]);
          grants = [MobileShareGrant(userId: userId, mode: mode)];
        },
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-grant-add')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('share-grant-user-id')),
      '  user-friend  ',
    );
    await tester.tap(find.byKey(const Key('share-grant-mode')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('readwrite').last);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-grant-submit')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', 'user-friend', 'readwrite'],
    ]);
    expect(find.text('user-friend'), findsOneWidget);
    expect(find.text('readwrite'), findsOneWidget);
  });

  testWidgets('empty user ID never calls the editor', (tester) async {
    final calls = <List<String>>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        onSetGrant: (shareId, userId, mode) async {
          calls.add([shareId, userId, mode]);
        },
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-grant-add')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('share-grant-user-id')), '   ');
    await tester.tap(find.byKey(const Key('share-grant-submit')));
    await tester.pumpAndSettle();

    expect(calls, isEmpty);
    expect(find.text('Add share grant'), findsOneWidget);
  });

  testWidgets('revoke grant calls the editor and reloads the list', (
    tester,
  ) async {
    final calls = <List<String>>[];
    var grants = [
      const MobileShareGrant(userId: 'user-friend', mode: 'readonly'),
    ];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => List.unmodifiable(grants),
        onRemoveGrant: (shareId, userId) async {
          calls.add([shareId, userId]);
          grants = [];
        },
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-grant-revoke-user-friend')));
    await tester.pumpAndSettle();

    expect(calls, [
      ['share-a', 'user-friend'],
    ]);
    expect(find.text('No explicit grants.'), findsOneWidget);
  });

  testWidgets('add failure stays in the dialog with an error', (tester) async {
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        onSetGrant: (_, _, _) async => throw Exception('unknown user'),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-grant-add')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('share-grant-user-id')),
      'user-friend',
    );
    await tester.tap(find.byKey(const Key('share-grant-submit')));
    await tester.pumpAndSettle();

    expect(find.text('Add share grant'), findsOneWidget);
    expect(find.byKey(const Key('share-grant-dialog-error')), findsOneWidget);
    expect(find.textContaining('Could not set grant:'), findsOneWidget);
  });

  testWidgets('revoke failure shows an inline error', (tester) async {
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [
          MobileShareGrant(userId: 'user-friend', mode: 'readonly'),
        ],
        onRemoveGrant: (_, _) async => throw Exception('database locked'),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-grant-revoke-user-friend')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-grant-error')), findsOneWidget);
    expect(
      find.textContaining('Could not revoke user-friend:'),
      findsOneWidget,
    );
    expect(find.text('user-friend'), findsOneWidget);
  });

  testWidgets('delete action is hidden without a Home callback', (
    tester,
  ) async {
    await tester.pumpWidget(detailApp(loadGrants: (_) async => const []));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-detail-delete')), findsNothing);
  });

  testWidgets('cancel keeps the share and never calls the deleter', (
    tester,
  ) async {
    final fake = nodeApi as FakeNodeApi;
    fake.shareDeleteConfirmTitleOverride = ({required String name}) =>
        Future.value('Really delete $name?');
    fake.shareDeleteConfirmBodyOverride = () =>
        Future.value('Custom delete body');
    final ids = <String>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        onDeleteShare: (id) async => ids.add(id),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-detail-delete')));
    await tester.pumpAndSettle();
    expect(find.text('Really delete Docs?'), findsOneWidget);
    expect(find.text('Custom delete body'), findsOneWidget);

    await tester.tap(find.byKey(const Key('share-delete-cancel')));
    await tester.pumpAndSettle();

    expect(ids, isEmpty);
    expect(find.text('Share ID'), findsOneWidget);
  });

  testWidgets('confirmed delete calls the seam and leaves the detail route', (
    tester,
  ) async {
    final ids = <String>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        onDeleteShare: (id) async => ids.add(id),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-detail-delete')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-delete-submit')));
    await tester.pumpAndSettle();

    expect(ids, ['share-a']);
    expect(find.byKey(const Key('share-detail-delete')), findsNothing);
    expect(find.text('Share ID'), findsNothing);
  });

  testWidgets('delete failure stays in the dialog with an error', (
    tester,
  ) async {
    final ids = <String>[];
    await tester.pumpWidget(
      detailApp(
        loadGrants: (_) async => const [],
        onDeleteShare: (id) async {
          ids.add(id);
          throw Exception('database locked');
        },
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-detail-delete')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-delete-submit')));
    await tester.pumpAndSettle();

    expect(ids, ['share-a']);
    expect(find.text('Delete share "Docs"?'), findsOneWidget);
    expect(find.byKey(const Key('share-delete-dialog-error')), findsOneWidget);
    expect(
      find.text('Could not delete share: Exception: database locked'),
      findsOneWidget,
    );
    expect(find.text('Share ID'), findsOneWidget);
  });

  testWidgets('connectedPeerDropdown renders peers and forwards selection', (
    tester,
  ) async {
    String? selected;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: connectedPeerDropdown(
            fieldKey: const Key('peer-picker'),
            value: 'peer-a',
            peerIds: const ['peer-a', 'peer-b'],
            onChanged: (value) => selected = value,
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('peer-picker')), findsOneWidget);
    await tester.tap(find.byKey(const Key('peer-picker')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('peer-b').last);
    await tester.pumpAndSettle();
    expect(selected, 'peer-b');
  });
}
