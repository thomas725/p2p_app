import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';

void main() {
  test('contact placeholder fallbacks match Rust-owned strings', () {
    expect(noFriendsYetFallback(), 'No friends yet.');
    expect(noPendingFriendRequestsFallback(), 'No pending friend requests.');
    expect(noDiscoveredPeersFallback(), 'No discovered peers.');
    expect(noContactsYetFallback(), 'No contacts yet.');
    expect(noContactsMatchFallback(), 'No contacts match.');
  });
}
