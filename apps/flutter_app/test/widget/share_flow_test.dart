// Usage-simulation widget test for a multi-step share flow on ShareDetailScreen:
// upload a file, then publish a deletion revision, through the injected seams.

import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/api.dart' show MobileShare;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart' show MobileAttachment;
import 'package:p2p_app_flutter/src/rust/shares.dart' show ShareEntry, ShareManifest;
import 'package:p2p_app_flutter/src/screens/share_detail.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart'
    show pickFileOverride, PickedAttachment;

import '../helpers/fake_node_api.dart';

MobileShare _share() => MobileShare(
  shareId: 'share-a',
  ownerUserId: 'user-owner',
  name: 'Docs',
  kind: 'private',
  publicWrite: false,
  localRoot: null,
  revision: 2,
);

ShareManifest _manifest() => ShareManifest(
  shareId: 'share-a',
  name: 'Docs',
  revision: BigInt.from(2),
  entries: [
    ShareEntry(
      path: 'docs/a.md',
      fileId: 'abcdef0123456789',
      size: BigInt.from(12),
      mime: 'text/plain',
      sizeLabel: '12 B',
    ),
    ShareEntry(
      path: 'docs/b.md',
      fileId: '1234567890abcdef',
      size: BigInt.from(8),
      mime: 'text/plain',
      sizeLabel: '8 B',
    ),
  ],
);

Future<void> _selectPeer(WidgetTester tester, String peerId) async {
  final dropdown = find.byKey(const Key('share-publish-peer'));
  await tester.tap(dropdown);
  await tester.pumpAndSettle();
  await tester.tap(find.text(peerId).last);
  await tester.pumpAndSettle();
}

Future<void> _submit(WidgetTester tester) async {
  await tester.tap(find.byKey(const Key('share-publish-submit')));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('multi-step share flow: upload then publish deletion', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 5000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final previousPicker = pickFileOverride;
    final previousApi = nodeApi;
    addTearDown(() => pickFileOverride = previousPicker);
    addTearDown(() => nodeApi = previousApi);

    pickFileOverride = () async => PickedAttachment(
      bytes: Uint8List.fromList([1, 2, 3]),
      name: 'note.txt',
    );

    final fake = FakeNodeApi(isRemoteTransport: true)
      ..loadShareManifestOverride = ((_) async => _manifest())
      ..listShareGrantsOverride = ((_) async => const [])
      ..uploadBytesOverride = ((bytes, name) async => MobileAttachment(
            fileId: 'file-new',
            name: name,
            size: bytes.length,
            sizeLabel: '3 B',
            chip: '[file] $name (3 B)',
            mime: 'text/plain',
          ))
      ..addUploadedFileToShareOverride = ((shareId, fileId, path, mime) async =>
          ShareManifest(
            shareId: shareId,
            name: 'Docs',
            revision: BigInt.from(3),
            entries: [
              ..._manifest().entries,
              ShareEntry(
                path: path,
                fileId: fileId,
                size: BigInt.from(3),
                mime: mime,
                sizeLabel: '3 B',
              ),
            ],
          ));
    nodeApi = fake;

    final published = <String>[];
    final revised = <List<String>>[];
    await tester.pumpWidget(
      MaterialApp(
        home: ShareDetailScreen(
          share: MobileShare(
            shareId: 'share-a',
            ownerUserId: 'user-owner',
            name: 'Docs',
            kind: 'private',
            publicWrite: false,
            localRoot: null,
            revision: 2,
          ),
          loadManifest: nodeApi.loadShareManifest,
          loadGrants: nodeApi.listShareGrants,
          peerIds: const ['peer-1'],
          onUploadFile: (shareId, attachment) async {
            return nodeApi.addUploadedFileToShare(
              shareId: shareId,
              fileId: attachment.fileId,
              path: attachment.name,
              mime: attachment.mime,
            );
          },
          onReviseManifest: (shareId, removedPaths) async {
            revised.add(removedPaths);
            return ShareManifest(
              shareId: shareId,
              name: 'Docs',
              revision: BigInt.from(3),
              entries: [
                for (final e in _manifest().entries)
                  if (!removedPaths.contains(e.path)) e,
              ],
            );
          },
          onPublish: (peerId, base, manifest) async {
            published.add(peerId);
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Step 1: upload a file.
    await tester.tap(find.byKey(const Key('share-upload-file')));
    await tester.pumpAndSettle();
    expect(fake.calls.any((c) => c.method == 'uploadBytes'), isTrue);
    expect(
      fake.calls.any((c) => c.method == 'addUploadedFileToShare'),
      isTrue,
    );

    // Step 2: mark an entry for deletion and publish.
    final checkbox = find.byType(Checkbox).first;
    await tester.tap(checkbox);
    await tester.pumpAndSettle();
    await _selectPeer(tester, 'peer-1');
    await _submit(tester);

    expect(revised, isNotEmpty);
    expect(published, ['peer-1']);
  });
}
