import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';

import '../helpers/fake_node_api.dart';

void main() {
  test('dhtModeLabel sync API matches Rust-owned labels', () {
    final api = FakeNodeApi();
    expect(api.dhtModeLabelSync(mode: 'off'), 'Off');
    expect(api.dhtModeLabelSync(mode: 'private'), 'Private');
    expect(api.dhtModeLabelSync(mode: 'public'), 'Public');
    expect(api.dhtModeLabelSync(mode: ' OFF '), 'Off');
    expect(api.dhtModeLabelSync(mode: 'unknown'), 'Public');
  });

  test('dhtModeSubtitleFallback matches Rust-owned subtitles', () {
    expect(dhtModeSubtitleFallback('off'), contains('disable DHT'));
    expect(dhtModeSubtitleFallback('private'), contains('Private:'));
    expect(dhtModeSubtitleFallback('public'), contains('public IPFS DHT'));
  });
}
