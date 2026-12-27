import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/util/chat_placeholders.dart';

import '../helpers/fake_node_api.dart';

void main() {
  test('ChatPlaceholders prefers Rust-backed NodeApi sync values', () {
    final fake = FakeNodeApi();
    nodeApi = fake;

    expect(ChatPlaceholders.noMessagesYet, noMessagesYetFallback());
    expect(ChatPlaceholders.serviceNotRunning, serviceNotRunningFallback());
    expect(ChatPlaceholders.offline, offlineFallback());
    expect(ChatPlaceholders.noDmMessages, noDmMessagesFallback());
    expect(ChatPlaceholders.noGroupMessages, noGroupMessagesFallback());
  });
}
