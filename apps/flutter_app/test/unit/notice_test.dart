import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

void main() {
  test('resolveNotice returns loaded notice', () async {
    final result = await resolveNotice(
      () async => 'canonical',
      fallback: 'fallback',
    );
    expect(result, 'canonical');
  });

  test('resolveNotice falls back when lookup throws', () async {
    final result = await resolveNotice(
      () async => throw StateError('boom'),
      fallback: 'fallback',
    );
    expect(result, 'fallback');
  });
}
