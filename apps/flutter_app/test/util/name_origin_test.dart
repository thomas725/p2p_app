import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

import '../helpers/fake_node_api.dart';

void main() {
  group('nameOrigin', () {
    test('prefers local nickname', () {
      final origin = nameOrigin(
        localNickname: 'Local',
        receivedNickname: 'Remote',
      );
      expect(origin.label, 'Local nickname');
      expect(origin.detail, 'You set this nickname for the peer.');
    });

    test('uses received nickname when no local nickname exists', () {
      final origin = nameOrigin(receivedNickname: 'Remote');
      expect(origin.label, 'Received nickname');
      expect(
        origin.detail,
        'Announced by the peer. (Receipt time is not tracked.)',
      );
    });

    test('falls back to generated petname', () {
      final origin = nameOrigin();
      expect(origin.label, 'Generated petname');
      expect(
        origin.detail,
        'No nickname was known, so a petname was assigned locally.',
      );
    });

    test('treats explicit empty string as present (presence semantics)', () {
      final origin = nameOrigin(localNickname: '', receivedNickname: null);
      expect(origin.label, 'Local nickname');
      expect(origin.detail, 'You set this nickname for the peer.');
    });
  });

  test('FakeNodeApi.nameOrigin uses canonical fallback', () async {
    final api = FakeNodeApi();
    final origin = await api.nameOrigin(
      localNickname: 'Local',
      receivedNickname: 'Remote',
    );
    expect(origin.label, 'Local nickname');
    expect(origin.detail, 'You set this nickname for the peer.');
  });

  test('FakeNodeApi.nameOriginSync mirrors canonical fallback', () {
    final api = FakeNodeApi();
    final origin = api.nameOriginSync(
      localNickname: null,
      receivedNickname: 'Remote',
    );
    expect(origin, isNotNull);
    expect(origin!.label, 'Received nickname');
    expect(
      origin.detail,
      'Announced by the peer. (Receipt time is not tracked.)',
    );
  });
}
