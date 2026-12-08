import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/shares_json.dart';
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareKind, ShareOffer;

void main() {
  test('discoveredShare JSON round trips the row shape', () {
    final offer = ShareOffer(
      shareId: 'share-1',
      name: 'Photos',
      kind: ShareKind.public,
      revision: BigInt.from(2),
      publicWrite: true,
      ownerUserId: 'owner',
    );
    final row = (peerId: 'peer-a', offer: offer);

    final json = discoveredShareToJson(row);
    expect(json['peerId'], 'peer-a');
    expect((json['offer'] as Map<String, dynamic>)['shareId'], 'share-1');

    final decoded = discoveredShareFromJson(json);
    expect(decoded.peerId, 'peer-a');
    expect(decoded.offer.shareId, 'share-1');
    expect(decoded.offer.name, 'Photos');
    expect(decoded.offer.revision, BigInt.from(2));
    expect(decoded.offer.publicWrite, isTrue);
  });
}
