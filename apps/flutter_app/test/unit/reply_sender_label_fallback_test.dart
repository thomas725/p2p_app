import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/util/reply.dart';

import '../helpers/fake_node_api.dart';

class _NullLabelNodeApi extends FakeNodeApi {
  @override
  String? messageSenderLabelSync({
    String? senderNickname,
    String? peerId,
    required bool isOwn,
  }) => null;
}

void main() {
  test('messageSenderLabelFromParts fallback matches Rust rule', () {
    final previous = nodeApi;
    nodeApi = _NullLabelNodeApi();
    addTearDown(() => nodeApi = previous);

    expect(
      messageSenderLabelFromParts(
        senderNickname: 'Alice',
        peerId: 'peer-1',
        isOwn: false,
      ),
      'Alice',
    );
    expect(
      messageSenderLabelFromParts(
        senderNickname: null,
        peerId: 'peer-1',
        isOwn: true,
      ),
      'Me',
    );
    expect(
      messageSenderLabelFromParts(
        senderNickname: null,
        peerId: 'peer-12345678',
        isOwn: false,
      ),
      '12345678',
    );
    expect(
      messageSenderLabelFromParts(
        senderNickname: null,
        peerId: null,
        isOwn: false,
      ),
      'Unknown',
    );
  });
}
