// Incoming messages refresh Home's canonical roster even when the event has no
// nickname. The TUI re-sorts and updates last-seen on every message; these tests
// drive the real Home event sink and assert the Contacts rows follow the write.

import 'dart:async' show Completer;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart'
    show MobileContactDevice, MobileContactRow, MobilePeerStatus, PeerWithStats;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart'
    show ChatMessage, ChatMessageOrigin, MobileGroup, SwarmEventJson;
import 'package:p2p_app_flutter/src/screens/home.dart';

import '../helpers/fake_node_api.dart';

ChatMessage _message(String content, String peerId, {required bool isDirect}) =>
    ChatMessage(
      id: 1,
      content: content,
      peerId: peerId,
      origin: ChatMessageOrigin(isBroadcast: !isDirect, sent: false),
      createdAt: '2026-01-01 10:00:00',
      encrypted: false,
      confirmed: false,
      edited: false,
      reactions: const [],
    );

MobileContactRow _contact({
  required String peerId,
  int dm = 0,
  int broadcast = 0,
}) => MobileContactRow(
  contactId: peerId,
  isUser: false,
  displayName: 'Peer $peerId',
  deviceCount: BigInt.from(1),
  deviceRows: [
    MobileContactDevice(
      peerId: peerId,
      displayName: 'Peer $peerId',
      firstSeen: '',
      lastSeen: '',
    ),
  ],
  firstSeen: '',
  lastSeen: '',
  dmCount: dm,
  broadcastSentToPeer: broadcast,
);

MobileGroup _group(
  String id, {
  String name = 'Invited group',
  int members = 1,
}) => MobileGroup(
  groupId: id,
  displayName: name,
  memberCount: members,
  isPrivate: false,
);

FakeNodeApi _fakeWithRoster(
  Future<List<MobileContactRow>> Function() contacts,
) {
  final fake = FakeNodeApi(isRemoteTransport: true);
  fake.mobilePeerStatus = const MobilePeerStatus(
    databaseUrl: ':memory:',
    localPeerId: 'me',
  );
  fake.getPeersWithStatsOverride = () async => [
    PeerWithStats(
      peerId: 'peer-1',
      displayName: 'Peer peer-1',
      firstSeen: '',
      lastSeen: '',
      dmCount: 0,
      broadcastSentToPeer: 0,
    ),
  ];
  fake.getContactsWithStatsOverride = contacts;
  fake.networkSizeLabelOverride = (_) async => 'Small';
  return fake;
}

/// Read the rendered count from a `DataTable` cell. `DataRow`'s key is not
/// exposed to widget finders, so tests inspect the table widget itself.
String _contactCell(WidgetTester tester, int column) {
  final row = tester.widget<DataTable>(find.byType(DataTable)).rows.single;
  final cell = row.cells[column].child;
  return cell is Text ? cell.data ?? '' : '';
}

Future<void> _pumpHome(WidgetTester tester) async {
  await tester.pumpWidget(const MaterialApp(home: HomeScreen()));
  // Init chains status -> history -> roster -> groups -> shares.
  await tester.pump();
  await tester.pump();
  await tester.pump();
}

Future<void> _prepareContactsTab(WidgetTester tester) async {
  tester.view.physicalSize = const Size(1000, 4000);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
  await _pumpHome(tester);
  await tester.tap(find.byIcon(Icons.people));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('outgoing call failure is visible from the Contacts action', (
    tester,
  ) async {
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);

    final fake = _fakeWithRoster(() async => [_contact(peerId: 'peer-1')]);
    var startedPeerId = '';
    fake.startCallOverride = (peerId) async {
      startedPeerId = peerId;
      throw Exception('node stopped');
    };
    nodeApi = fake;
    await _prepareContactsTab(tester);

    final callButton = find.byKey(const Key('call-peer-1.best'));
    await tester.ensureVisible(callButton);
    await tester.tap(callButton);
    await tester.pumpAndSettle();

    expect(startedPeerId, 'peer-1');
    expect(
      find.text('Failed to start call: Exception: node stopped'),
      findsOneWidget,
    );
    expect(find.text('Incoming call'), findsNothing);
  });

  testWidgets('a nickname-less broadcast refreshes the Contacts counts', (
    tester,
  ) async {
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);

    var broadcasts = 0;
    final fake = _fakeWithRoster(
      () async => [_contact(peerId: 'peer-1', broadcast: broadcasts)],
    );
    fake.saveIncomingMessageOverride =
        (
          content,
          peerId,
          isDirect,
          nickname,
          latency,
          msgId,
          replyTo,
          encrypted,
          attachment,
        ) {
          broadcasts = 1;
          return _message(content, peerId, isDirect: isDirect);
        };
    nodeApi = fake;

    await _prepareContactsTab(tester);
    fake.calls.clear();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'broadcast',
        peerId: 'peer-1',
        content: 'hello all',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();

    final methods = fake.calls.map((call) => call.method).toList();
    final savedAt = methods.indexOf('saveIncomingMessage');
    expect(savedAt, isNonNegative);
    expect(methods.indexOf('getPeersWithStats', savedAt + 1), isNonNegative);
    expect(methods.indexOf('getContactsWithStats', savedAt + 1), isNonNegative);
    expect(methods.indexOf('listBlockedPeers', savedAt + 1), isNonNegative);

    expect(_contactCell(tester, 2), '1');
  });

  testWidgets('a nickname-less DM refreshes the Contacts counts', (
    tester,
  ) async {
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);

    var dms = 0;
    final fake = _fakeWithRoster(
      () async => [_contact(peerId: 'peer-1', dm: dms)],
    );
    fake.saveIncomingMessageOverride =
        (
          content,
          peerId,
          isDirect,
          nickname,
          latency,
          msgId,
          replyTo,
          encrypted,
          attachment,
        ) {
          dms = 1;
          return _message(content, peerId, isDirect: isDirect);
        };
    nodeApi = fake;

    await _prepareContactsTab(tester);
    fake.calls.clear();

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'dm',
        peerId: 'peer-1',
        content: 'private hello',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();

    final methods = fake.calls.map((call) => call.method).toList();
    final savedAt = methods.indexOf('saveIncomingMessage');
    expect(savedAt, isNonNegative);
    expect(methods.indexOf('getContactsWithStats', savedAt + 1), isNonNegative);

    expect(_contactCell(tester, 1), '1');
  });

  testWidgets('a stale roster load cannot overwrite a newer one', (
    tester,
  ) async {
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);

    var broadcasts = 0;
    var dms = 0;
    final gates = <Completer<List<MobileContactRow>>>[];
    var gateNextLoad = false;

    final fake = _fakeWithRoster(() {
      if (!gateNextLoad) {
        return Future.value([
          _contact(peerId: 'peer-1', dm: dms, broadcast: broadcasts),
        ]);
      }
      gateNextLoad = false;
      final gate = Completer<List<MobileContactRow>>();
      gates.add(gate);
      return gate.future;
    });
    fake.saveIncomingMessageOverride =
        (
          content,
          peerId,
          isDirect,
          nickname,
          latency,
          msgId,
          replyTo,
          encrypted,
          attachment,
        ) {
          if (isDirect) {
            dms = 2;
          } else {
            broadcasts = 1;
          }
          return _message(content, peerId, isDirect: isDirect);
        };
    nodeApi = fake;

    await _prepareContactsTab(tester);

    // Hold the refresh after the first message open, then let a newer refresh
    // finish with the latest snapshot before releasing the stale one.
    gateNextLoad = true;
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'broadcast',
        peerId: 'peer-1',
        content: 'first',
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();
    expect(gates, hasLength(1));

    dms = 2;
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'dm',
        peerId: 'peer-1',
        content: 'newer',
        encrypted: false,
      ),
    );
    await tester.pumpAndSettle();

    expect(_contactCell(tester, 1), '2');

    gates[0].complete([_contact(peerId: 'peer-1', dm: 0, broadcast: 1)]);
    await tester.pumpAndSettle();

    // The stale load (sequence 2) finishes after the newer one (sequence 3)
    // and must not replace its row.
    expect(_contactCell(tester, 1), '2');
  });

  testWidgets('a stale group load cannot overwrite a newer invite', (
    tester,
  ) async {
    final previousApi = nodeApi;
    addTearDown(() => nodeApi = previousApi);

    final gates = <Completer<List<MobileGroup>>>[];
    final invited = _group('group-new');
    final fake = _fakeWithRoster(() async => [_contact(peerId: 'peer-1')]);
    var loads = 0;
    fake.listGroupsOverride = () {
      loads += 1;
      // Let startup finish so events reach Home, then hold every later load.
      if (loads == 1) return Future.value(<MobileGroup>[]);
      final gate = Completer<List<MobileGroup>>();
      gates.add(gate);
      return gate.future;
    };
    fake.acceptGroupInviteOverride = (_) async => invited;
    nodeApi = fake;

    await _pumpHome(tester);
    await tester.tap(find.byIcon(Icons.groups));
    await tester.pumpAndSettle();
    expect(gates, isEmpty);
    expect(find.text('Groups (0)'), findsOneWidget);

    // A message refresh starts first and stays in flight while the invite is
    // accepted directly.
    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'group_message',
        groupId: 'group-other',
        encrypted: false,
      ),
    );
    await tester.pump();
    expect(gates, hasLength(1));

    fake.deliverEvent(
      const SwarmEventJson(
        eventType: 'group_invite',
        groupId: 'group-new',
        encrypted: false,
      ),
    );
    await tester.pump();
    await tester.pump();
    // The direct invite write owns a newer sequence than the held message load;
    // the refresh it schedules after accepting is held too.
    expect(gates, hasLength(2));
    expect(find.text('Invited group'), findsOneWidget);

    gates[1].complete([invited]);
    await tester.pumpAndSettle();
    expect(find.text('Groups (1)'), findsOneWidget);

    gates[0].complete([]);
    await tester.pumpAndSettle();

    // The older message load finishes last with an empty list and must not
    // evict the group the invite added.
    expect(find.text('Groups (1)'), findsOneWidget);
    expect(find.text('Invited group'), findsOneWidget);
  });
}
