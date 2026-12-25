import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';

void main() {
  test('dhtModeLabelFallback matches Rust-owned labels', () {
    expect(dhtModeLabelFallback('off'), 'Off');
    expect(dhtModeLabelFallback('private'), 'Private');
    expect(dhtModeLabelFallback('public'), 'Public');
    expect(dhtModeLabelFallback(' OFF '), 'Off');
    expect(dhtModeLabelFallback('unknown'), 'Public');
  });

  test('dhtModeSubtitleFallback matches Rust-owned subtitles', () {
    expect(dhtModeSubtitleFallback('off'), contains('disable DHT'));
    expect(dhtModeSubtitleFallback('private'), contains('Private:'));
    expect(dhtModeSubtitleFallback('public'), contains('public IPFS DHT'));
  });
}
