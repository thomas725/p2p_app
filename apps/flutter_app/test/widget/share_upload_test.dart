import 'dart:typed_data';
// Widget test for the web share upload flow on ShareDetailScreen.
//
// The detail page takes injected callbacks (same seam pattern as PeerInfoScreen),
// so the upload path can be exercised without FFI or a real NodeApi.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/rust/api.dart' show MobileShare;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart'
    show MobileAttachment;
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareEntry, ShareManifest;
import 'package:p2p_app_flutter/src/data/node_api.dart' show nodeApi;
import 'package:p2p_app_flutter/src/screens/share_detail.dart';
import '../helpers/fake_node_api.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart'
    show pickFileOverride, PickedAttachment;

MobileShare _share() => MobileShare(
  shareId: 'share-a',
  ownerUserId: 'user-owner',
  name: 'Docs',
  kind: 'private',
  publicWrite: false,
  localRoot: null,
  revision: 1,
);

ShareManifest _manifest() => ShareManifest(
  shareId: 'share-a',
  name: 'Docs',
  revision: BigInt.from(1),
  entries: const [],
);

void main() {
  final previousApi = nodeApi;
  setUp(() => nodeApi = FakeNodeApi(isRemoteTransport: true));
  tearDown(() => nodeApi = previousApi);

  testWidgets('upload file button calls onUploadFile and reloads manifest', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final previousPicker = pickFileOverride;
    addTearDown(() => pickFileOverride = previousPicker);

    pickFileOverride = () async => PickedAttachment(
      bytes: Uint8List.fromList([1, 2, 3]),
      name: 'note.txt',
    );

    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..uploadBytesOverride = ((bytes, name) async => MobileAttachment(
        fileId: 'file-1',
        name: name,
        size: bytes.length,
        sizeLabel: '3 B',
        chip: '[file] $name (3 B)',
        mime: 'text/plain',
      ));
    nodeApi = fake;

    final uploaded = <String>[];
    final reloaded = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: _share(),
          loadManifest: (id) async {
            reloaded.add(id);
            return _manifest();
          },
          loadGrants: (_) async => const [],
          onUploadFile: (shareId, attachment) async {
            uploaded.add(shareId);
            return _manifest();
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-upload-file')), findsOneWidget);
    await tester.tap(find.byKey(const Key('share-upload-file')));
    await tester.pumpAndSettle();

    expect(uploaded, ['share-a']);
    expect(reloaded, contains('share-a'));
  });

  testWidgets('upload button is hidden when onUploadFile is null', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: _share(),
          loadManifest: (_) async => _manifest(),
          loadGrants: (_) async => const [],
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-upload-file')), findsNothing);
  });

  testWidgets('rename entry builds a revised manifest and publishes it', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final manifest = ShareManifest(
      shareId: 'share-a',
      name: 'Docs',
      revision: BigInt.from(1),
      entries: [
        ShareEntry(
          path: 'docs/a.md',
          fileId: 'abcdef0123456789',
          size: BigInt.from(12),
          mime: 'text/plain',
          sizeLabel: '12 B',
        ),
      ],
    );

    final renameCalls = <(String, String, String)>[];
    final published = <(String, BigInt, String)>[];
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: _share(),
          loadManifest: (_) async => manifest,
          loadGrants: (_) async => const [],
          peerIds: const ['peer-a'],
          onRenameManifest: (shareId, oldPath, newPath) async {
            renameCalls.add((shareId, oldPath, newPath));
            return ShareManifest(
              shareId: shareId,
              name: manifest.name,
              revision: BigInt.from(2),
              entries: [
                ShareEntry(
                  path: newPath,
                  fileId: manifest.entries.first.fileId,
                  size: manifest.entries.first.size,
                  mime: manifest.entries.first.mime,
                  sizeLabel: manifest.entries.first.sizeLabel,
                ),
              ],
            );
          },
          onPublish: (peerId, baseRevision, revised) async {
            published.add((peerId, baseRevision, revised.entries.first.path));
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Tap the rename icon on the entry.
    await tester.tap(find.byKey(const Key('share-rename-docs/a.md')));
    await tester.pumpAndSettle();

    // Enter a new path and confirm.
    await tester.enterText(
      find.byKey(const Key('share-rename-input')),
      'docs/renamed.md',
    );
    await tester.tap(find.byKey(const Key('share-rename-confirm')));
    await tester.pumpAndSettle();

    expect(renameCalls, [('share-a', 'docs/a.md', 'docs/renamed.md')]);
    expect(published, [('peer-a', BigInt.from(1), 'docs/renamed.md')]);
  });

  testWidgets('rename failure stays on the page and publishes nothing', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 4000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final manifest = ShareManifest(
      shareId: 'share-a',
      name: 'Docs',
      revision: BigInt.from(1),
      entries: [
        ShareEntry(
          path: 'docs/a.md',
          fileId: 'abcdef0123456789',
          size: BigInt.from(12),
          mime: 'text/plain',
          sizeLabel: '12 B',
        ),
      ],
    );

    var published = false;
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: _share(),
          loadManifest: (_) async => manifest,
          loadGrants: (_) async => const [],
          peerIds: const ['peer-a'],
          onRenameManifest: (_, _, _) async => throw StateError('stale share'),
          onPublish: (_, _, _) async {
            published = true;
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('share-rename-docs/a.md')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('share-rename-input')),
      'docs/b.md',
    );
    await tester.tap(find.byKey(const Key('share-rename-confirm')));
    await tester.pumpAndSettle();

    expect(published, isFalse);
    expect(find.textContaining('Publish failed'), findsOneWidget);
  });
}
