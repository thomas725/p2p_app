import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/http_node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';

void main() {
  test('contact filter JSON round-trips through HttpNodeApi helpers', () {
    final input = ContactFilterInput(
      contactId: 'user-1',
      contactDisplayName: 'Alice',
      devicePeerIds: const ['peer-a', 'peer-b'],
      deviceDisplayNames: const ['Phone', 'Laptop'],
    );

    final json = HttpNodeApi.contactFilterToJson(input);
    final decoded = HttpNodeApi.contactFilterFromJson(json);

    expect(decoded.contactId, input.contactId);
    expect(decoded.contactDisplayName, input.contactDisplayName);
    expect(decoded.devicePeerIds, input.devicePeerIds);
    expect(decoded.deviceDisplayNames, input.deviceDisplayNames);
  });
}
