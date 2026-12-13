import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/data/http_node_api.dart';

void main() {
  test('networkDetailsFromJson reads cached DHT routing hint count', () {
    final details = HttpNodeApi.networkDetailsFromJson({
      'interfaces': const [],
      'listenAddrs': const ['/ip4/127.0.0.1/tcp/1'],
      'externalAddrs': const [],
      'externalCandidates': const [],
      'reachability': 'Unknown',
      'natStatus': 'Unknown',
      'natPublicAddr': null,
      'natProbeSuccesses': 0,
      'natProbeFailures': 0,
      'holePunchAttempts': 0,
      'holePunchSuccesses': 0,
      'relayReservations': const [],
      'relayStatus': 'No relay reservation',
      'dhtMode': 'Server',
      'dhtConnected': true,
      'dhtRoutingPeers': 4,
      'dhtBootstrapSuccesses': 1,
      'dhtBootstrapFailures': 0,
      'dhtRoutingCacheHints': 7,
      'dhtStatus':
          'connected (Server, 4 routing peers, 7 cached hints; bootstrap 1 ok / 0 failed)',
      'autonatStatus':
          'Public (/ip4/203.0.113.7/tcp/4001) — probes 1 ok / 0 failed',
      'holePunchStatus': '1/2 succeeded',
      'relaySummary': 'Reserved via 12D3KooWRelay (12D3KooWRelay)',
      'dhtAnnouncementSummary': 'Not announced yet',
      'dhtAnnounced': false,
      'dhtAnnounceStatus': 'Not announced yet',
      'dhtAnnounceAt': null,
    });

    expect(details.dhtRoutingPeers, 4);
    expect(details.dhtRoutingCacheHints, 7);
    expect(
      details.dhtStatus,
      'connected (Server, 4 routing peers, 7 cached hints; bootstrap 1 ok / 0 failed)',
    );
    expect(
      details.autonatStatus,
      'Public (/ip4/203.0.113.7/tcp/4001) — probes 1 ok / 0 failed',
    );
    expect(details.holePunchStatus, '1/2 succeeded');
    expect(details.relaySummary, 'Reserved via 12D3KooWRelay (12D3KooWRelay)');
    expect(details.dhtAnnouncementSummary, 'Not announced yet');
  });

  test('networkDetailsFromJson defaults missing cached hint count to zero', () {
    final details = HttpNodeApi.networkDetailsFromJson({
      'interfaces': const [],
      'listenAddrs': const [],
      'externalAddrs': const [],
      'externalCandidates': const [],
      'reachability': 'Unknown',
      'natStatus': 'Unknown',
      'natPublicAddr': null,
      'natProbeSuccesses': 0,
      'natProbeFailures': 0,
      'holePunchAttempts': 0,
      'holePunchSuccesses': 0,
      'relayReservations': const [],
      'relayStatus': 'No relay reservation',
      'dhtMode': 'Client',
      'dhtConnected': false,
      'dhtRoutingPeers': 0,
      'dhtBootstrapSuccesses': 0,
      'dhtBootstrapFailures': 0,
      'dhtAnnounced': false,
      'dhtAnnounceStatus': 'Not announced yet',
      'dhtAnnounceAt': null,
    });

    expect(details.dhtRoutingCacheHints, 0);
    expect(details.dhtStatus, '');
    expect(details.autonatStatus, '');
    expect(details.holePunchStatus, '');
    expect(details.relaySummary, '');
    expect(details.dhtAnnouncementSummary, '');
  });

  test('lastConnectionFromJson reads Rust-owned display field', () {
    final last = HttpNodeApi.lastConnectionFromJson({
      'peerId': '12D3KooWpeer',
      'label': 'Brave Otter (er9)',
      'timestamp': '2026-11-28 09:41:12',
      'display': '2026-11-28 09:41:12 · Brave Otter (er9)',
    });

    expect(last, isNotNull);
    expect(last!.peerId, '12D3KooWpeer');
    expect(last.display, '2026-11-28 09:41:12 · Brave Otter (er9)');
  });

  test('lastConnectionFromJson defaults missing display to empty string', () {
    final last = HttpNodeApi.lastConnectionFromJson({
      'peerId': '12D3KooWpeer',
      'label': 'Brave Otter (er9)',
      'timestamp': '2026-11-28 09:41:12',
    });

    expect(last, isNotNull);
    expect(last!.display, '');
  });
}
