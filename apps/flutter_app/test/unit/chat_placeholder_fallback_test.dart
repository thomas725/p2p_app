import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';

void main() {
  test('chat placeholder fallbacks match Rust-owned strings', () {
    expect(noMessagesYetFallback(), 'No messages yet. Send one!');
    expect(serviceNotRunningFallback(), 'Start the service to chat.');
    expect(offlineFallback(), 'Offline');
    expect(noDmMessagesFallback(), 'No messages with this peer.');
    expect(noGroupMessagesFallback(), 'No messages in this group yet.');
  });
}
