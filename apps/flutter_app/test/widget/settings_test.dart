import 'dart:async' show Completer;
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/connected.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' hide shortIdTail;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag.dart';
import 'package:p2p_app_flutter/src/screens/settings.dart';
import 'package:p2p_app_flutter/src/util/notifications.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart' show shortIdTail;

import '../helpers/fake_node_api.dart';

const _live = LiveStatus(
  connectedCount: 0,
  connectedPeerIds: [],
  listenAddresses: [],
);

Widget _app({
  required String? userId,
  required List<MobileDeviceInfo> devices,
  List<String> peerInfoOpened = const [],
  ValueNotifier<NetworkDetails?>? networkDetails,
  LiveStatus liveStatus = _live,
  ValueNotifier<LiveStatus>? liveStatusNotifier,
  List<MobilePeerRecord> peers = const [],
  String networkName = 'test',
}) {
  return MaterialApp(
    home: Scaffold(
      body: Settings(
        liveStatus: liveStatusNotifier ?? ValueNotifier(liveStatus),
        status: ValueNotifier<MobilePeerStatus?>(null),
        serviceRunning: false,
        onToggleService: () {},
        onShareApk: () {},
        isAndroid: false,
        peers: peers,
        networkName: networkName,
        onOpenPeerInfo: (id) => peerInfoOpened.add(id),
        userId: userId,
        devices: devices,
        networkDetails: networkDetails,
      ),
    ),
  );
}

final _network = NetworkDetails(
  interfaces: const [
    NetworkInterfaceInfo(
      name: 'eth0',
      mac: 'aa:bb:cc:dd:ee:ff',
      ipv4: ['192.168.1.2'],
      ipv6: ['fe80::1'],
      internal: false,
      heading: 'eth0 — aa:bb:cc:dd:ee:ff',
      ipv4Summary: '192.168.1.2',
      ipv6Summary: 'fe80::1',
    ),
    NetworkInterfaceInfo(
      name: 'lo',
      mac: null,
      ipv4: ['127.0.0.1'],
      ipv6: ['::1'],
      internal: true,
      heading: 'lo — no MAC (loopback)',
      ipv4Summary: '127.0.0.1',
      ipv6Summary: '::1',
    ),
  ],
  listenAddrs: const ['/ip4/192.168.1.2/tcp/4001'],
  externalAddrs: const ['/ip4/203.0.113.7/tcp/4001'],
  externalCandidates: const [],
  reachability: 'Public (directly reachable)',
  natStatus: 'Public',
  natPublicAddr: '/ip4/198.51.100.9/tcp/4001',
  natProbeSuccesses: 2,
  natProbeFailures: 1,
  holePunchAttempts: 3,
  holePunchSuccesses: 1,
  relayReservations: const ['12D3KooWRelay'],
  relayStatus: 'Reserved via 12D3KooWRelay',
  upnpMappings: const [],
  upnpStatus: 'No UPnP mappings',
  upnpSummary: 'No UPnP mappings',
  dhtMode: 'Server',
  dhtConnected: true,
  dhtRoutingPeers: 7,
  dhtBootstrapSuccesses: 2,
  dhtBootstrapFailures: 0,
  dhtRoutingCacheHints: 3,
  dhtStatus:
      'connected (Server, 7 routing peers, 3 cached hints; bootstrap 2 ok / 0 failed)',
  autonatStatus: 'Public (/ip4/198.51.100.9/tcp/4001) — probes 2 ok / 1 failed',
  // Rust snapshot hides DCUtR status (empty) once AutoNAT is Public.
  holePunchStatus: '',
  relaySummary: 'Reserved via 12D3KooWRelay (12D3KooWRelay)',
  dhtAnnouncementSummary: 'Announced (Published to DHT)',
  dhtAnnounced: true,
  dhtAnnounceStatus: 'Published to DHT',
  dhtAnnounceAt: 1700000000,
  candidatePublicDhtIps: const ['192.168.1.2', 'fe80::1'],
);

NetworkDetails _networkWithListenAddrs(
  List<String> listenAddrs, {
  String? natStatus,
  String? holePunchStatus,
  String? dhtAnnouncementSummary,
}) {
  return NetworkDetails(
    interfaces: _network.interfaces,
    listenAddrs: listenAddrs,
    externalAddrs: _network.externalAddrs,
    externalCandidates: _network.externalCandidates,
    reachability: _network.reachability,
    natStatus: natStatus ?? _network.natStatus,
    natPublicAddr: _network.natPublicAddr,
    natProbeSuccesses: _network.natProbeSuccesses,
    natProbeFailures: _network.natProbeFailures,
    holePunchAttempts: _network.holePunchAttempts,
    holePunchSuccesses: _network.holePunchSuccesses,
    relayReservations: _network.relayReservations,
    relayStatus: _network.relayStatus,
    upnpMappings: _network.upnpMappings,
    upnpStatus: _network.upnpStatus,
    upnpSummary: _network.upnpSummary,
    dhtMode: _network.dhtMode,
    dhtConnected: _network.dhtConnected,
    dhtRoutingPeers: _network.dhtRoutingPeers,
    dhtBootstrapSuccesses: _network.dhtBootstrapSuccesses,
    dhtBootstrapFailures: _network.dhtBootstrapFailures,
    dhtRoutingCacheHints: _network.dhtRoutingCacheHints,
    dhtStatus: _network.dhtStatus,
    autonatStatus: _network.autonatStatus,
    holePunchStatus: holePunchStatus ?? _network.holePunchStatus,
    relaySummary: _network.relaySummary,
    dhtAnnouncementSummary:
        dhtAnnouncementSummary ?? _network.dhtAnnouncementSummary,
    dhtAnnounced: _network.dhtAnnounced,
    dhtAnnounceStatus: _network.dhtAnnounceStatus,
    dhtAnnounceAt: _network.dhtAnnounceAt,
    candidatePublicDhtIps: _network.candidatePublicDhtIps,
  );
}

MobileDeviceInfo _device({
  String peerId = '12D3KooWpeer-1',
  String? displayName,
  String boundAt = '2026-09-25 10:00:00',
}) {
  return MobileDeviceInfo(
    claimId: 'c1',
    userId: 'user-abc',
    peerId: peerId,
    displayName: displayName ?? peerId,
    devicePubkey: Uint8List.fromList([1, 2, 3]),
    boundAt: boundAt,
  );
}

Finder _inNetworkDetails(String text) {
  return find.descendant(
    of: find.byKey(const Key('network-details-card')),
    matching: find.text(text),
  );
}

/// Give the test a tall viewport so the whole Settings list (including the
/// network-details card near the bottom) is laid out without scrolling.
void _useTallSurface(WidgetTester tester) {
  tester.view.physicalSize = const Size(1000, 4000);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
}

/// Local fake that parks [validateNickname] on a completer, so a nickname save
/// can be held in flight (and cancelled) without touching the shared helper.
class _GatedNicknameApi extends FakeNodeApi {
  _GatedNicknameApi() {
    networkSizeLabelOverride = (_) async => 'Small';
  }

  final validation = Completer<bool>();
  final savedNicknames = <String>[];

  @override
  Future<bool> validateNickname({required String nickname}) =>
      validation.future;

  @override
  Future<void> setSelfNickname({required String nickname}) async {
    savedNicknames.add(nickname);
  }
}

void main() {
  testWidgets('Settings shows User ID when provisioned', (tester) async {
    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pump();
    expect(find.text('User ID'), findsOneWidget);
    expect(find.text('user-abc'), findsOneWidget);
    expect(find.textContaining('Bound devices'), findsNothing);
  });

  testWidgets('Settings shows Not provisioned before provisioning', (
    tester,
  ) async {
    await tester.pumpWidget(_app(userId: null, devices: const []));
    await tester.pump();
    expect(find.text('Not provisioned'), findsOneWidget);
  });

  testWidgets('Settings renders live network details', (tester) async {
    _useTallSurface(tester);
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    nodeApi = FakeNodeApi()..dhtMode = 'private';
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        networkDetails: ValueNotifier(_network),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Network details'), findsOneWidget);
    expect(find.text('Public (directly reachable)'), findsOneWidget);
    expect(
      find.text('Public (/ip4/198.51.100.9/tcp/4001) — probes 2 ok / 1 failed'),
      findsOneWidget,
    );
    // Hole-punch status is hidden once AutoNAT confirms public reachability.
    expect(find.text('1/3 succeeded'), findsNothing);
    expect(find.byKey(const Key('network-hole-punching')), findsNothing);
    expect(
      find.text('Reserved via 12D3KooWRelay (12D3KooWRelay)'),
      findsOneWidget,
    );
    expect(
      find.text(
        'connected (Server, 7 routing peers, 3 cached hints; bootstrap 2 ok / 0 failed)',
      ),
      findsOneWidget,
    );
    expect(find.text('Announced (Published to DHT)'), findsOneWidget);
    expect(find.text('/ip4/203.0.113.7/tcp/4001'), findsOneWidget);
    expect(_inNetworkDetails('Listen addresses'), findsOneWidget);
    expect(_inNetworkDetails('/ip4/192.168.1.2/tcp/4001'), findsOneWidget);

    // Interface rows carry the MAC and both address families.
    expect(find.text('eth0 — aa:bb:cc:dd:ee:ff'), findsOneWidget);
    expect(find.text('IPv4: 192.168.1.2'), findsOneWidget);
    expect(find.text('IPv6: fe80::1'), findsOneWidget);
    expect(find.text('lo — no MAC (loopback)'), findsOneWidget);
  });

  testWidgets('Settings shows hole-punch status when not public', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        networkDetails: ValueNotifier(
          _networkWithListenAddrs(
            _network.listenAddrs,
            natStatus: 'Private',
            holePunchStatus: '1/3 succeeded',
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('network-hole-punching')), findsOneWidget);
    expect(find.text('1/3 succeeded'), findsOneWidget);
  });

  testWidgets('Settings shows relay circuit listen addresses', (tester) async {
    _useTallSurface(tester);
    const circuit = '/ip4/203.0.113.10/tcp/4001/p2p/relay/p2p-circuit';
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        networkDetails: ValueNotifier(
          _networkWithListenAddrs([..._network.listenAddrs, circuit]),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Relay circuit listen addresses'), findsOneWidget);
    // Also listed under Listen addresses.
    expect(find.text(circuit), findsNWidgets(2));
  });

  testWidgets('Settings shows Rust candidate public DHT IPs', (tester) async {
    _useTallSurface(tester);
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    nodeApi = FakeNodeApi()
      ..dhtMode = 'public'
      ..publicDhtAddresses = const ['203.0.113.7'];
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        networkDetails: ValueNotifier(_network),
      ),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('public-dht-address-192.168.1.2')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('public-dht-address-fe80::1')), findsOneWidget);
    expect(find.byKey(const Key('public-dht-address-127.0.0.1')), findsNothing);
  });

  testWidgets('Settings hides DHT announcement for non-Private snapshot', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        networkDetails: ValueNotifier(
          _networkWithListenAddrs(
            _network.listenAddrs,
            dhtAnnouncementSummary: '',
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('network-dht-announcement')), findsNothing);
  });

  testWidgets('Network details repaint when the notifier updates', (
    tester,
  ) async {
    _useTallSurface(tester);
    final notifier = ValueNotifier<NetworkDetails?>(null);
    await tester.pumpWidget(
      _app(userId: 'user-abc', devices: const [], networkDetails: notifier),
    );
    await tester.pump();
    expect(find.text('Network details'), findsNothing);

    notifier.value = _network;
    await tester.pump();
    expect(find.text('Network details'), findsOneWidget);
    expect(find.text('Public (directly reachable)'), findsOneWidget);
  });

  testWidgets('Network details mark an empty listen-address list', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        networkDetails: ValueNotifier(_networkWithListenAddrs(const [])),
      ),
    );
    await tester.pump();

    expect(_inNetworkDetails('Listen addresses'), findsOneWidget);
    expect(_inNetworkDetails('—'), findsOneWidget);
  });

  // Rust supplies the canonical display name; Dart never resolves it from a
  // roster (the local bound device is deliberately not a roster row).
  testWidgets('Bound devices show Rust display name and open PeerInfo on tap', (
    tester,
  ) async {
    final opened = <String>[];
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: [_device(displayName: 'Laptop (pee-1)')],
        peerInfoOpened: opened,
      ),
    );
    await tester.pump();
    expect(find.text('Bound devices (1)'), findsOneWidget);
    expect(
      find.text('Laptop (pee-1) · bound 2026-09-25 10:00:00'),
      findsOneWidget,
    );

    await tester.tap(find.text('Laptop (pee-1) · bound 2026-09-25 10:00:00'));
    expect(opened, ['12D3KooWpeer-1']);
  });

  testWidgets('Settings orders bound devices by peer ID', (tester) async {
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: [
          _device(peerId: 'peer-z', boundAt: '2026-01-03 00:00:00'),
          _device(peerId: 'peer-a', boundAt: '2026-01-01 00:00:00'),
          _device(peerId: 'peer-m', boundAt: '2026-01-02 00:00:00'),
        ],
      ),
    );
    await tester.pump();

    final rows = tester
        .widgetList<Text>(find.textContaining(' · bound '))
        .map((text) => text.data ?? '')
        .toList();
    expect(rows, [
      'peer-a · bound 2026-01-01 00:00:00',
      'peer-m · bound 2026-01-02 00:00:00',
      'peer-z · bound 2026-01-03 00:00:00',
    ]);
  });

  testWidgets('Settings orders connected peers by peer ID', (tester) async {
    _useTallSurface(tester);
    final opened = <String>[];
    await tester.pumpWidget(
      _app(
        userId: null,
        devices: const [],
        peerInfoOpened: opened,
        liveStatus: const LiveStatus(
          connectedCount: 3,
          connectedPeerIds: ['peer-z', 'peer-a', 'peer-m'],
          listenAddresses: [],
        ),
        peers: const [
          MobilePeerRecord(
            peerId: 'peer-a',
            firstSeen: '',
            lastSeen: '',
            displayName: 'Zulu peer',
          ),
          MobilePeerRecord(
            peerId: 'peer-m',
            firstSeen: '',
            lastSeen: '',
            displayName: 'Alpha peer',
          ),
          MobilePeerRecord(
            peerId: 'peer-z',
            firstSeen: '',
            lastSeen: '',
            displayName: 'Middle peer',
          ),
        ],
      ),
    );
    await tester.pump();

    final labels = {'Zulu peer', 'Alpha peer', 'Middle peer'};
    final rows = tester
        .widgetList<Text>(
          find.byWidgetPredicate((widget) {
            return widget is Text && labels.contains(widget.data);
          }),
        )
        .map((text) => text.data)
        .toList();
    expect(rows, ['Zulu peer', 'Alpha peer', 'Middle peer']);

    await tester.tap(find.text('Zulu peer'));
    expect(opened, ['peer-a']);
  });

  testWidgets('Last connection lost renders the Rust DTO verbatim', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        liveStatus: const LiveStatus(
          connectedCount: 0,
          connectedPeerIds: [],
          listenAddresses: [],
          lastConnection: LastConnection(
            peerId: '12D3KooWLastPeer',
            label: 'Brave Otter (er9)',
            timestamp: '2026-11-28 09:41:12',
            display: '2026-11-28 09:41:12 · Brave Otter (er9)',
          ),
        ),
        // A stale roster name must not override the snapshot Rust minted when
        // the connection closed.
        peers: const [
          MobilePeerRecord(
            peerId: '12D3KooWLastPeer',
            firstSeen: '2026-11-20 10:00:00',
            lastSeen: '2026-11-21 09:00:00',
            displayName: 'Renamed Otter (zz9)',
          ),
        ],
      ),
    );
    await tester.pump();

    expect(find.text('Last connection lost'), findsOneWidget);
    expect(
      find.text('2026-11-28 09:41:12 · Brave Otter (er9)'),
      findsOneWidget,
    );
    expect(find.text('Renamed Otter (zz9)'), findsNothing);
  });

  testWidgets('Last connection lost keeps the Rust label for a departed peer', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        liveStatus: const LiveStatus(
          connectedCount: 0,
          connectedPeerIds: [],
          listenAddresses: [],
          lastConnection: LastConnection(
            peerId: '12D3KooWDepartedPeer',
            label: 'Brave Otter (er9)',
            timestamp: '2026-11-28 09:41:12',
            display: '2026-11-28 09:41:12 · Brave Otter (er9)',
          ),
        ),
        // No roster row: the label came from Rust at disconnect time and must
        // survive the peer leaving the roster.
        peers: const [],
      ),
    );
    await tester.pump();

    expect(find.text('Last connection lost'), findsOneWidget);
    expect(
      find.text('2026-11-28 09:41:12 · Brave Otter (er9)'),
      findsOneWidget,
    );
    expect(find.text('12D3KooWDepartedPeer'), findsNothing);
  });

  testWidgets('Last connection lost uses the Rust fallback after a restart', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        liveStatus: const LiveStatus(
          connectedCount: 0,
          connectedPeerIds: [],
          listenAddresses: [],
          lastConnection: LastConnection(
            peerId: '12D3KooWRestartedPeer',
            label: 'Calm Falcon (k2m)',
            timestamp: '2026-11-28 09:41:12',
            display: '2026-11-28 09:41:12 · Calm Falcon (k2m)',
          ),
        ),
        // No roster row and no live event: after a restart Rust resolves the
        // newest known peer and formats its timestamp; Dart just renders it.
        peers: const [],
      ),
    );
    await tester.pump();

    expect(find.text('Last connection lost'), findsOneWidget);
    expect(
      find.text('2026-11-28 09:41:12 · Calm Falcon (k2m)'),
      findsOneWidget,
    );
    expect(find.text('Never'), findsNothing);
  });

  testWidgets('Last connection lost shows Never when no connection was seen', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        liveStatus: const LiveStatus(
          connectedCount: 0,
          connectedPeerIds: [],
          listenAddresses: [],
        ),
        peers: const [],
      ),
    );
    await tester.pump();

    expect(find.text('Connected peers'), findsOneWidget);
    expect(find.text('Last connection lost'), findsOneWidget);
    expect(find.text('Never'), findsOneWidget);
  });

  testWidgets('Help card opens and closes the controls dialog', (tester) async {
    _useTallSurface(tester);
    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pump();

    await tester.tap(find.byKey(const Key('settings-help')));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsOneWidget);
    final dialog = find.byType(AlertDialog);
    expect(
      find.descendant(of: dialog, matching: find.text('Navigate')),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: dialog,
        matching: find.textContaining('Double-tap a message'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: dialog,
        matching: find.text(
          'No custom letter or Ctrl shortcuts are installed here.',
        ),
      ),
      findsOneWidget,
    );

    await tester.tap(find.descendant(of: dialog, matching: find.text('Close')));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets(
    'Notification toggles persist both channels through the transport',
    (tester) async {
      _useTallSurface(tester);
      final fake = FakeNodeApi();
      nodeApi = fake;
      await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
      await tester.pumpAndSettle();

      // Defaults from the persisted settings (sound on, desktop off).
      final sound = find.byKey(const Key('notification-sound-toggle'));
      final desktop = find.byKey(const Key('notification-desktop-toggle'));
      expect(sound, findsOneWidget);
      expect(desktop, findsOneWidget);
      expect(tester.widget<SwitchListTile>(sound).value, isTrue);
      expect(tester.widget<SwitchListTile>(desktop).value, isFalse);

      // Toggle the desktop channel on; only that flag changes.
      await tester.tap(desktop);
      await tester.pumpAndSettle();
      expect(fake.notificationSettings.sound, isTrue);
      expect(fake.notificationSettings.desktop, isTrue);

      // Toggle sound off; both writes go through the shared transport.
      await tester.tap(sound);
      await tester.pumpAndSettle();
      expect(fake.notificationSettings.sound, isFalse);
      expect(fake.notificationSettings.desktop, isTrue);

      expect(
        fake.calls.where((c) => c.method == 'setNotificationSettings').length,
        2,
      );
    },
  );

  testWidgets('Test notification button sends enabled channels', (
    tester,
  ) async {
    _useTallSurface(tester);
    final fake = FakeNodeApi();
    nodeApi = fake;
    final previousSound = soundDelivery;
    final previousSystem = systemDelivery;
    addTearDown(() {
      soundDelivery = previousSound;
      systemDelivery = previousSystem;
    });

    var soundCount = 0;
    String? gotTitle;
    String? gotBody;
    soundDelivery = () async {
      soundCount++;
    };
    systemDelivery = ({required String title, required String body}) async {
      gotTitle = title;
      gotBody = body;
    };

    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pumpAndSettle();

    // Default: sound on, desktop off -> only sound is sent.
    await tester.tap(find.byKey(const Key('notification-test-button')));
    await tester.pumpAndSettle();
    expect(soundCount, 1);
    expect(gotTitle, isNull);
    expect(find.text('Test notification sent.'), findsOneWidget);

    // Enable desktop, then test -> both channels.
    await tester.tap(find.byKey(const Key('notification-desktop-toggle')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('notification-test-button')));
    await tester.pumpAndSettle();
    expect(soundCount, 2);
    expect(gotTitle, 'P2P-Chat');
    expect(gotBody, 'Test notification from P2P-Chat.');
  });

  testWidgets('Network size follows the live connected peer count', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = FakeNodeApi();
    final requestedCounts = <int>[];
    fake.networkSizeLabelOverride = (peerCount) async {
      requestedCounts.add(peerCount);
      if (peerCount < 4) return 'Small';
      if (peerCount < 16) return 'Medium';
      return 'Large';
    };
    nodeApi = fake;

    final notifier = ValueNotifier(
      const LiveStatus(
        connectedCount: 4,
        connectedPeerIds: ['p1', 'p2', 'p3', 'p4'],
        listenAddresses: [],
      ),
    );
    addTearDown(notifier.dispose);
    await tester.pumpWidget(
      _app(userId: 'user-abc', devices: const [], liveStatusNotifier: notifier),
    );
    await tester.pumpAndSettle();

    expect(find.text('Network size'), findsOneWidget);
    expect(find.text('Medium'), findsOneWidget);
    expect(requestedCounts, [4]);

    notifier.value = const LiveStatus(
      connectedCount: 16,
      connectedPeerIds: [
        'p1',
        'p2',
        'p3',
        'p4',
        'p5',
        'p6',
        'p7',
        'p8',
        'p9',
        'p10',
        'p11',
        'p12',
        'p13',
        'p14',
        'p15',
        'p16',
      ],
      listenAddresses: [],
    );
    await tester.pumpAndSettle();
    expect(find.text('Large'), findsOneWidget);
    expect(requestedCounts, [4, 16]);

    notifier.value = const LiveStatus(
      connectedCount: 0,
      connectedPeerIds: [],
      listenAddresses: [],
    );
    await tester.pumpAndSettle();
    expect(find.text('Small'), findsOneWidget);
    expect(requestedCounts, [4, 16, 0]);
  });

  testWidgets('Nickname dialog ignores a pending save after it closes', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = _GatedNicknameApi();
    nodeApi = fake;

    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.edit));
    await tester.pumpAndSettle();

    final field = find.descendant(
      of: find.byType(AlertDialog),
      matching: find.byType(TextField),
    );
    await tester.enterText(field, 'Brave Otter');
    await tester.tap(find.text('Save'));
    await tester.pump();

    // Cancel while validation is still in flight; completing it later must not
    // rebuild a dialog that is already gone.
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(find.text('Edit Nickname'), findsNothing);

    fake.validation.complete(false);
    await tester.pump();
    await tester.pump();

    expect(tester.takeException(), isNull);
    expect(fake.savedNicknames, isEmpty);
  });

  testWidgets('Nickname dialog writes the nickname only once on double Save', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = _GatedNicknameApi();
    nodeApi = fake;

    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.edit));
    await tester.pumpAndSettle();

    final field = find.descendant(
      of: find.byType(AlertDialog),
      matching: find.byType(TextField),
    );
    await tester.enterText(field, 'Brave Otter');
    final save = find.text('Save');
    await tester.tap(save);
    await tester.pump();
    await tester.tap(save);
    await tester.pump();

    fake.validation.complete(true);
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(fake.savedNicknames, ['Brave Otter']);
    expect(find.text('Edit Nickname'), findsNothing);
  });

  testWidgets('Connected peers render in sorted peer-id order', (tester) async {
    _useTallSurface(tester);

    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        liveStatus: const LiveStatus(
          connectedCount: 2,
          connectedPeerIds: ['z-peer', 'a-peer'],
          listenAddresses: [],
        ),
      ),
    );
    await tester.pumpAndSettle();

    final aTop = tester.getTopLeft(find.text('a-peer'));
    final zTop = tester.getTopLeft(find.text('z-peer'));
    expect(aTop.dy, lessThan(zTop.dy));
  });

  testWidgets('Bound devices render in sorted peer-id order', (tester) async {
    _useTallSurface(tester);

    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: [
          MobileDeviceInfo(
            claimId: 'claim-z',
            userId: 'user-abc',
            peerId: 'z-peer',
            displayName: 'Zed',
            devicePubkey: Uint8List(0),
            boundAt: '2026-01-01 00:00:00',
          ),
          MobileDeviceInfo(
            claimId: 'claim-a',
            userId: 'user-abc',
            peerId: 'a-peer',
            displayName: 'Alpha',
            devicePubkey: Uint8List(0),
            boundAt: '2026-01-01 00:00:00',
          ),
        ],
      ),
    );
    await tester.pumpAndSettle();

    final aTop = tester.getTopLeft(find.textContaining('Alpha'));
    final zTop = tester.getTopLeft(find.textContaining('Zed'));
    expect(aTop.dy, lessThan(zTop.dy));
  });

  testWidgets('web encryption mode card calls setDbEncryptionMode', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);
    final fake = FakeNodeApi(isRemoteTransport: true)
      ..getDbEncryptionModeOverride = () async => 'identityDerived';
    nodeApi = fake;

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Settings(
            liveStatus: ValueNotifier(_live),
            status: ValueNotifier<MobilePeerStatus?>(null),
            serviceRunning: false,
            onToggleService: () {},
            onShareApk: () {},
            isAndroid: false,
            peers: const [],
            networkName: 'test',
            onOpenPeerInfo: (_) {},
            userId: 'user-abc',
            devices: const [],
            networkDetails: null,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('db-encryption-mode')), findsOneWidget);
    await tester.tap(find.byKey(const Key('db-encryption-mode')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Plain text (debugging)').last);
    await tester.pumpAndSettle();

    expect(fake.calls.any((c) => c.method == 'setDbEncryptionMode'), isTrue);
  });

  testWidgets('shows network name from Rust-owned topic value', (tester) async {
    await tester.pumpWidget(
      _app(userId: null, devices: const [], networkName: 'test-net'),
    );
    await tester.pumpAndSettle();

    await tester.dragUntilVisible(
      find.text('Network name'),
      find.byType(Scrollable).first,
      const Offset(0, -200),
    );
    await tester.pumpAndSettle();

    expect(find.text('Network name'), findsOneWidget);
    expect(find.text('test-net'), findsOneWidget);
    expect(find.text('Network size'), findsOneWidget);
  });

  testWidgets(
    'connected peer missing from roster uses short id tail fallback',
    (tester) async {
      _useTallSurface(tester);
      const peerId = '12D3KooWABCDEF1234567890';
      await tester.pumpWidget(
        _app(
          userId: null,
          devices: const [],
          liveStatus: const LiveStatus(
            connectedCount: 1,
            connectedPeerIds: [peerId],
            listenAddresses: [],
          ),
          peers: const [],
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Connected peers'), findsOneWidget);
      expect(find.text(shortIdTail(peerId)), findsOneWidget);
      expect(find.text(peerId), findsNothing);
    },
  );
  testWidgets(
    'connected peer missing from roster uses Rust-resolved display name',
    (tester) async {
      final previousApi = nodeApi;
      final fake = FakeNodeApi();
      addTearDown(() => nodeApi = previousApi);
      nodeApi = fake;
      const peerId = '12D3KooWABCDEF1234567890';
      fake.peerDisplayNames[peerId] = 'Alice (890)';

      _useTallSurface(tester);
      await tester.pumpWidget(
        _app(
          userId: null,
          devices: const [],
          liveStatus: const LiveStatus(
            connectedCount: 1,
            connectedPeerIds: [peerId],
            listenAddresses: [],
          ),
          peers: const [],
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Alice (890)'), findsOneWidget);
      expect(find.text(peerId), findsNothing);
    },
  );
  testWidgets('Connected peers count uses connected peer id list length', (
    tester,
  ) async {
    _useTallSurface(tester);
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        liveStatus: const LiveStatus(
          connectedCount: 5,
          connectedPeerIds: ['peer-a'],
          listenAddresses: [],
        ),
        peers: const [],
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Connected peers'), findsOneWidget);
    expect(find.text('1'), findsWidgets);
    expect(find.text('5'), findsNothing);
  });

  testWidgets('Connected peers rows dedupe repeated peer IDs', (tester) async {
    _useTallSurface(tester);
    const peerId = '12D3KooWABCDEF1234567890';
    await tester.pumpWidget(
      _app(
        userId: 'user-abc',
        devices: const [],
        liveStatus: const LiveStatus(
          connectedCount: 2,
          connectedPeerIds: [peerId, peerId],
          listenAddresses: [],
        ),
        peers: const [],
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byIcon(Icons.person), findsOneWidget);
  });

  testWidgets('shows Rust-sourced DHT mode subtitle from NodeApi', (
    tester,
  ) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    nodeApi = FakeNodeApi()..dhtMode = 'off';

    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('dht-mode-selector')), findsOneWidget);
    expect(
      find.text(
        'Off: disable DHT, relays and internet bootstrap. mDNS and direct dials still work. Applies immediately when the node is running.',
      ),
      findsOneWidget,
    );
  });

  testWidgets('changing DHT mode updates subtitle via NodeApi', (tester) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    final fake = FakeNodeApi()..dhtMode = 'off';
    nodeApi = fake;

    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pump();
    await tester.pump();

    await tester.tap(find.text('Public'));
    await tester.pump();
    await tester.pump();

    expect(
      fake.calls.any((c) => c.method == 'setDhtMode' && c.argument == 'public'),
      isTrue,
    );
    expect(
      find.text(
        'Public: join the public IPFS DHT for peer routing so friends can find this peer by ID. Applies immediately when the node is running.',
      ),
      findsOneWidget,
    );
  });

  testWidgets('DHT mode selector shows Rust-sourced labels', (tester) async {
    _useTallSurface(tester);
    final previous = nodeApi;
    addTearDown(() => nodeApi = previous);
    nodeApi = FakeNodeApi()..dhtMode = 'public';

    await tester.pumpWidget(_app(userId: 'user-abc', devices: const []));
    await tester.pump();
    await tester.pump();

    expect(find.byKey(const Key('dht-mode-selector')), findsOneWidget);
    expect(find.text('Off'), findsWidgets);
    expect(find.text('Public'), findsWidgets);
    expect(find.text('Private'), findsWidgets);
  });
}
