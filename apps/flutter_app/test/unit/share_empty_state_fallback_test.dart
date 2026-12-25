import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';

void main() {
  test('noSharesYetFallback matches Rust-owned placeholder', () {
    expect(noSharesYetFallback(), 'No shares yet.');
  });

  test('emptySharesHintNeutralFallback matches Rust-owned hint', () {
    expect(
      emptySharesHintNeutralFallback(hasDiscoveredOffers: false),
      'Create a private share or wait for a peer to offer one.',
    );
    expect(
      emptySharesHintNeutralFallback(hasDiscoveredOffers: true),
      'Create a private share or accept a discovered offer.',
    );
  });

  test('share detail fallbacks match Rust-owned strings', () {
    expect(
      shareLastEventLabelFallback('peer accepted'),
      'Last event: peer accepted',
    );
    expect(noShareManifestPlaceholderFallback(), 'No manifest yet.');
    expect(shareManifestEmptyPlaceholderFallback(), 'The manifest is empty.');
    expect(shareLocalRootNotBoundFallback(), 'Not bound on this device');
    expect(noShareGrantsPlaceholderFallback(), 'No explicit grants.');
  });

  test('sharePublicWriteLabelFallback matches Rust-owned label', () {
    expect(sharePublicWriteLabelFallback(publicWrite: true), 'yes');
    expect(sharePublicWriteLabelFallback(publicWrite: false), 'no');
  });

  test('shareKindLabelFallback matches Rust-owned label', () {
    expect(shareKindLabelFallback('private'), 'private');
    expect(shareKindLabelFallback('public'), 'public');
  });

  test('shareModeLabelFallback matches Rust-owned label', () {
    expect(shareModeLabelFallback('readonly'), 'readonly');
    expect(shareModeLabelFallback('readwrite'), 'readwrite');
  });

  test('isShareOwnerFallback matches Rust-owned rule', () {
    expect(isShareOwnerFallback(ownerUserId: 'u1', ownUserId: 'u1'), isTrue);
    expect(isShareOwnerFallback(ownerUserId: 'u1', ownUserId: 'u2'), isFalse);
    expect(isShareOwnerFallback(ownerUserId: 'u1', ownUserId: null), isFalse);
  });

  test('shareLocalRootLabelFallback matches Rust-owned rule', () {
    expect(shareLocalRootLabelFallback(null), 'Not bound on this device');
    expect(shareLocalRootLabelFallback('/tmp/share'), '/tmp/share');
  });

  test('shareListMetaFallback matches Rust-owned format', () {
    expect(
      shareListMetaFallback(kind: 'private', revision: 2, hasLocalRoot: false),
      'private · rev 2',
    );
    expect(
      shareListMetaFallback(kind: 'public', revision: 1, hasLocalRoot: true),
      'public · rev 1 · bound',
    );
  });
}
