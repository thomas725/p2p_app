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
}
