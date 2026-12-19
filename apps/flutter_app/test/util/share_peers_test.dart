import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/util/share_peers.dart';

import '../helpers/fake_node_api.dart';

void main() {
  group('connectedShareActionPeerIds', () {
    test('dedupes and sorts peer ids', () {
      expect(connectedShareActionPeerIds(['peer-b', 'peer-a', 'peer-b']), [
        'peer-a',
        'peer-b',
      ]);
    });

    test('empty input returns empty list', () {
      expect(connectedShareActionPeerIds(const []), isEmpty);
    });
  });

  group('effectiveSharePeer', () {
    test('returns null when no peers are connected', () {
      expect(effectiveSharePeer(const [], 'peer-a'), isNull);
    });

    test('keeps preferred peer while connected', () {
      expect(effectiveSharePeer(['peer-a', 'peer-b'], 'peer-b'), 'peer-b');
    });

    test('falls back to first connected peer when preferred is stale', () {
      expect(effectiveSharePeer(['peer-a', 'peer-b'], 'peer-gone'), 'peer-a');
    });

    test('falls back to first connected peer when no preference', () {
      expect(effectiveSharePeer(['peer-a', 'peer-b'], null), 'peer-a');
    });

    test('sorts unsorted input before selecting first peer (Rust parity)', () {
      expect(effectiveSharePeer(['peer-b', 'peer-a'], null), 'peer-a');
      expect(effectiveSharePeer(['peer-b', 'peer-a'], 'missing'), 'peer-a');
      expect(effectiveSharePeer(['peer-b', 'peer-a'], 'peer-b'), 'peer-b');
    });
    test('empty preferred is treated as a value (no fallback)', () {
      expect(effectiveSharePeer(['', 'peer-a'], ''), '');
    });
  });

  group('NodeApi.selectConnectedPeer', () {
    test('uses fallback selection', () async {
      final api = FakeNodeApi();
      final selected = await api.selectConnectedPeer(
        peerIds: const ['peer-b', 'peer-a'],
        preferred: 'missing',
      );
      expect(selected, 'peer-a');
    });
  });

  group('canonicalConnectedPeerIds', () {
    test('uses NodeApi and falls back to local canonical rule', () async {
      final previous = nodeApi;
      final fake = FakeNodeApi();
      fake.canonicalPeerIdsOverride = ({required List<String> peerIds}) async =>
          ['peer-a', 'peer-b'];
      nodeApi = fake;
      addTearDown(() => nodeApi = previous);

      final ids = await canonicalConnectedPeerIds([
        'peer-b',
        'peer-a',
        'peer-b',
      ]);
      expect(ids, ['peer-a', 'peer-b']);
    });

    test('falls back locally when NodeApi throws', () async {
      final previous = nodeApi;
      final fake = FakeNodeApi();
      fake.canonicalPeerIdsOverride = ({required List<String> peerIds}) async =>
          throw Exception('boom');
      nodeApi = fake;
      addTearDown(() => nodeApi = previous);

      final ids = await canonicalConnectedPeerIds([
        'peer-b',
        'peer-a',
        'peer-b',
      ]);
      expect(ids, ['peer-a', 'peer-b']);
    });

    test('returns empty list for empty input', () async {
      final previous = nodeApi;
      final fake = FakeNodeApi();
      nodeApi = fake;
      addTearDown(() => nodeApi = previous);

      expect(await canonicalConnectedPeerIds(const []), isEmpty);
    });
  });

  group('resolveConnectedPeerId', () {
    test('uses NodeApi when available', () async {
      final previous = nodeApi;
      final fake = FakeNodeApi();
      fake.selectConnectedPeerOverride =
          ({required List<String> peerIds, String? preferred}) async =>
              'peer-b';
      nodeApi = fake;
      addTearDown(() => nodeApi = previous);

      final selected = await resolveConnectedPeerId(const [
        'peer-a',
        'peer-b',
      ], 'missing');
      expect(selected, 'peer-b');
    });

    test('falls back to local canonical rule when NodeApi throws', () async {
      final previous = nodeApi;
      final fake = FakeNodeApi();
      fake.selectConnectedPeerOverride =
          ({required List<String> peerIds, String? preferred}) async =>
              throw Exception('boom');
      nodeApi = fake;
      addTearDown(() => nodeApi = previous);

      final selected = await resolveConnectedPeerId(const [
        'peer-b',
        'peer-a',
      ], 'missing');
      expect(selected, 'peer-a');
    });

    test(
      'keeps preferred peer across changed peer lists when still connected',
      () async {
        final previous = nodeApi;
        final fake = FakeNodeApi();
        nodeApi = fake;
        addTearDown(() => nodeApi = previous);

        final first = await resolveConnectedPeerId(const [
          'peer-b',
          'peer-a',
        ], 'peer-b');
        final afterJoin = await resolveConnectedPeerId(const [
          'peer-c',
          'peer-a',
          'peer-b',
        ], 'peer-b');
        final afterDisconnect = await resolveConnectedPeerId(const [
          'peer-c',
          'peer-a',
        ], 'peer-b');

        expect(first, 'peer-b');
        expect(afterJoin, 'peer-b');
        expect(afterDisconnect, 'peer-a');
      },
    );
  });
}
