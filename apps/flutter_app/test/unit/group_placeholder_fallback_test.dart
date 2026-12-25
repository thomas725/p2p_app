import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';

void main() {
  test('emptyGroupListPlaceholderFallback matches Rust-owned string', () {
    expect(
      emptyGroupListPlaceholderFallback(),
      'No groups yet. Create or join one!',
    );
  });
}
