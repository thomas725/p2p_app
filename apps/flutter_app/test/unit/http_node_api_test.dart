// Unit tests for the web transport ([HttpNodeApi]) — the browser client half
// of docs/web_frontend.md. A fake [RemoteTransport] stands in for
// the WebSocket + HTTP routes, so these tests pin the wire contract without a
// network: request frames ({id, method, params}), response handling
// ({id, ok|err}), pushed event frames, attachment upload, and reconnect.

import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

// ignore_for_file: invalid_use_of_internal_member
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show PlatformInt64Util;
import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/data/chat_message_ext.dart';
import 'package:p2p_app_flutter/src/data/http_node_api.dart';
import 'package:p2p_app_flutter/src/data/node_transport.dart';
import 'package:p2p_app_flutter/src/rust/api.dart'
    show CreateShareParams, MobileShare, ReviseShareManifestForDeletionParams;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/reply.dart';
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareEntry, ShareKind;

/// In-memory stand-in for `WsRemoteTransport`: records outbound frames and
/// uploads, and lets tests inject response/event frames.
class FakeRemoteTransport implements RemoteTransport {
  final List<String> sentFrames = [];
  final List<(String, Uint8List)> uploads = [];
  final List<String> closedFileIds = [];

  /// Called with every outbound frame (after recording); tests use it to
  /// answer requests synchronously.
  void Function(String frame)? onSend;

  final StreamController<String> _controller = StreamController<String>();

  @override
  Stream<String> get frames => _controller.stream;

  @override
  Future<void> get ready async {}

  @override
  Future<void> send(String frame) async {
    sentFrames.add(frame);
    onSend?.call(frame);
  }

  @override
  Future<Map<String, dynamic>> upload({
    required String name,
    required Uint8List bytes,
  }) async {
    uploads.add((name, bytes));
    return {
      'attachment': {
        'file_id': 'sha-$name',
        'name': name,
        'size': bytes.length,
        'mime': null,
      },
    };
  }

  @override
  String downloadUrl(String fileId) {
    closedFileIds.add(fileId);
    return 'http://node.test/api/files/$fileId';
  }

  @override
  void close() {
    unawaited(_controller.close());
  }

  // --- test injection helpers ---

  /// Decode the frame at [index] of the recorded outbound frames.
  Map<String, dynamic> frame(int index) =>
      jsonDecode(sentFrames[index]) as Map<String, dynamic>;

  /// Push a `{id, ok}` response for a previously captured request frame.
  void respond(Map<String, dynamic> request, {required Object? ok}) {
    _controller.add(jsonEncode({'id': request['id'], 'ok': ok}));
  }

  /// Push a `{id, err}` response for a previously captured request frame.
  void respondError(Map<String, dynamic> request, String error) {
    _controller.add(jsonEncode({'id': request['id'], 'err': error}));
  }

  /// Push a server-side swarm event.
  void pushEvent(Map<String, dynamic> event) {
    _controller.add(jsonEncode({'event': event}));
  }

  /// Push arbitrary raw text (e.g. a non-protocol frame).
  void pushRaw(String raw) => _controller.add(raw);

  /// Simulate a dropped connection (all streams end; pending calls fail).
  void drop() => unawaited(_controller.close());

  /// Let queued frames + completers settle.
  static Future<void> pump() => Future<void>.delayed(Duration.zero);
}

/// The camelCase reply shape Rust's `ReplyRef` serializes to.
Map<String, dynamic> replyJson() => {
  'msgId': 'm0',
  'sender': 'Alice',
  'preview': 'the original line',
};

const ReplyRef replyRef = ReplyRef(
  msgId: 'm0',
  sender: 'Alice',
  preview: 'the original line',
);

/// Wire fixture: a camelCase-serialized `ChatMessage` with a descriptor.
Map<String, dynamic> chatMessageJson({
  bool withAttachment = false,
  Map<String, dynamic>? replyTo,
}) => {
  'id': 7,
  'content': 'hello',
  'peerId': null,
  'isBroadcast': true,
  'targetPeer': null,
  'sent': true,
  'msgId': 'm1',
  'replyTo': ?replyTo,
  'sentAt': '2026-10-19 10:00:00',
  'createdAt': '2026-10-19 10:00:00',
  'senderNickname': null,
  'attachment': withAttachment
      ? {
          'fileId': 'abc123',
          'name': 'notes.txt',
          'size': 2048,
          'sizeLabel': '2 KiB',
          'chip': '[file] notes.txt (2 KiB)',
          'mime': 'text/plain',
        }
      : null,
};

/// Wire fixture for a persisted group row (no receipts/latency fields).
Map<String, dynamic> groupMessageJson({Map<String, dynamic>? replyTo}) => {
  'id': 8,
  'content': 'group answer',
  'peerId': 'peer-1',
  'sent': false,
  'msgId': 'g1',
  'replyTo': ?replyTo,
  'sentAt': '2026-10-19 10:00:00',
  'createdAt': '2026-10-19 10:00:00',
  'senderNickname': 'Bob',
  'attachment': null,
};

void main() {
  group('HttpNodeApi request frames', () {
    test(
      'loadBroadcastMessages sends method + params and parses messages',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(0);
          fake.respond(
            request,
            ok: [chatMessageJson(), chatMessageJson(withAttachment: true)],
          );
        };
        final api = HttpNodeApi(connect: () async => fake);

        final messages = await api.loadBroadcastMessages(limit: 200);

        final request = fake.frame(0);
        expect(request['method'], 'loadBroadcastMessages');
        expect(request['params'], {'limit': 200});
        expect(request['id'], isA<int>());
        expect(messages, hasLength(2));
        final first = messages.first;
        expect(first.id, 7);
        expect(first.content, 'hello');
        expect(first.isBroadcast, isTrue);
        expect(first.peerId, isNull);
        final attachment = messages.last.attachment!;
        expect(attachment.fileId, 'abc123');
        expect(attachment.size.toInt(), 2048);
        expect(attachment.sizeLabel, '2 KiB');
        expect(attachment.chip, '[file] notes.txt (2 KiB)');
        expect(attachment.mime, 'text/plain');
      },
    );

    test(
      'loadDmMessages and saveOutgoingDm route peer-specific params',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          // loadDmMessages returns a list; saveOutgoingDm returns one message.
          fake.respond(
            request,
            ok: request['method'] == 'loadDmMessages'
                ? [chatMessageJson()]
                : chatMessageJson(),
          );
        };
        final api = HttpNodeApi(connect: () async => fake);

        await api.loadDmMessages(peerId: 'peer-x', limit: 50);
        await api.saveOutgoingDm(peerId: 'peer-x', content: 'yo');

        expect(fake.frame(0)['method'], 'loadDmMessages');
        expect(fake.frame(0)['params'], {'peerId': 'peer-x', 'limit': 50});
        expect(fake.frame(1)['method'], 'saveOutgoingDm');
        expect(fake.frame(1)['params'], {'peerId': 'peer-x', 'content': 'yo'});
      },
    );

    test(
      'all four save methods serialize replyTo as a camelCase object',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          fake.respond(
            request,
            ok: request['method'] == 'saveOutgoingGroup'
                ? groupMessageJson()
                : chatMessageJson(),
          );
        };
        final api = HttpNodeApi(connect: () async => fake);

        await api.saveOutgoingBroadcast(content: 'a', replyTo: replyRef);
        await api.saveOutgoingDm(
          peerId: 'peer-x',
          content: 'b',
          replyTo: replyRef,
        );
        await api.saveIncomingMessage(
          content: 'c',
          peerId: 'peer-x',
          isDirect: true,
          msgId: 'm1',
          replyTo: replyRef,
          encrypted: true,
        );
        await api.saveOutgoingGroup(
          groupId: 'g1',
          content: 'd',
          replyTo: replyRef,
        );

        final expected = replyJson();
        for (var i = 0; i < 4; i++) {
          final params = fake.frame(i)['params']! as Map<String, dynamic>;
          expect(params['replyTo'], expected);
        }
        expect(fake.frame(2)['params']['msgId'], 'm1');
        expect(fake.frame(2)['params']['encrypted'], isTrue);
        // Ordinary sends omit the key entirely (the Rust params are Option).
        await api.saveOutgoingBroadcast(content: 'plain');
        expect(
          (fake.frame(4)['params']! as Map<String, dynamic>).containsKey(
            'replyTo',
          ),
          isFalse,
        );
      },
    );

    test(
      'error frames surface as exceptions with the server message',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          fake.respondError(fake.frame(0), 'boom');
        };
        final api = HttpNodeApi(connect: () async => fake);

        await expectLater(
          api.getLogs(),
          throwsA(
            isA<Exception>().having(
              (e) => e.toString(),
              'message',
              contains('boom'),
            ),
          ),
        );
      },
    );

    test('null results (void methods) complete with null', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        fake.respond(fake.frame(fake.sentFrames.length - 1), ok: null);
      };
      final api = HttpNodeApi(connect: () async => fake);

      await api.clearLogs();
      await api.stopNode();
      expect(fake.frame(0)['method'], 'clearLogs');
      expect(fake.frame(1)['method'], 'stopNode');
    });

    test('deleteMessage routes the local tombstone params', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        fake.respond(fake.frame(fake.sentFrames.length - 1), ok: null);
      };
      final api = HttpNodeApi(connect: () async => fake);

      await api.deleteMessage(messageId: 42, isGroup: true);

      expect(fake.frame(0)['method'], 'deleteMessage');
      expect(fake.frame(0)['params'], {'messageId': 42, 'isGroup': true});
    });

    test(
      'deleteGroup and setPeerLocalNickname route camelCase params',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          fake.respond(fake.frame(fake.sentFrames.length - 1), ok: null);
        };
        final api = HttpNodeApi(connect: () async => fake);

        await api.deleteGroup(groupId: 'g-1');
        await api.setPeerLocalNickname(peerId: 'peer-x', nickname: 'bob');

        expect(fake.frame(0)['method'], 'deleteGroup');
        expect(fake.frame(0)['params'], {'groupId': 'g-1'});
        expect(fake.frame(1)['method'], 'setPeerLocalNickname');
        expect(fake.frame(1)['params'], {
          'peerId': 'peer-x',
          'nickname': 'bob',
        });
      },
    );

    test(
      'setContactNickname sends camelCase params, including null clears',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          fake.respond(fake.frame(fake.sentFrames.length - 1), ok: null);
        };
        final api = HttpNodeApi(connect: () async => fake);

        await api.setContactNickname(contactUserId: 'user-1', nickname: 'Bob');
        await api.setContactNickname(contactUserId: 'user-1', nickname: null);

        expect(fake.frame(0)['method'], 'setContactNickname');
        expect(fake.frame(0)['params'], {
          'contactUserId': 'user-1',
          'nickname': 'Bob',
        });
        expect(fake.frame(1)['method'], 'setContactNickname');
        expect(fake.frame(1)['params'], {
          'contactUserId': 'user-1',
          'nickname': null,
        });
      },
    );

    test('non-protocol frames are ignored, not fatal', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        fake.pushRaw('this is not json');
        fake.pushRaw('[1,2,3]');
        fake.respond(fake.frame(0), ok: <String>[]);
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(await api.getLogs(), isEmpty);
    });
  });

  group('HttpNodeApi pushed events', () {
    test('event frames reach the pump callback as SwarmEventJson', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        fake.respond(fake.frame(0), ok: null);
      };
      final api = HttpNodeApi(connect: () async => fake);

      SwarmEventJson? received;
      api.startEventPump((event) => received = event);

      fake.pushEvent({
        'eventType': 'device_binding_intro',
        'peerId': 'peer-9',
        'devicePubkey': [4, 5, 6],
      });
      await FakeRemoteTransport.pump();

      expect(received, isNotNull);
      expect(received!.eventType, 'device_binding_intro');
      expect(received!.peerId, 'peer-9');
      expect(received!.devicePubkey, [4, 5, 6]);

      api.stopEventPump();
      fake.pushEvent({'eventType': 'peer_found', 'peerId': 'peer-10'});
      await FakeRemoteTransport.pump();
      expect(received!.eventType, 'device_binding_intro'); // unchanged
    });

    test('pushed live messages carry their reply snapshot', () async {
      final fake = FakeRemoteTransport();
      final api = HttpNodeApi(connect: () async => fake);
      SwarmEventJson? received;
      api.startEventPump((event) => received = event);

      fake.pushEvent({
        'eventType': 'broadcast',
        'peerId': 'peer-9',
        'content': 'answer',
        'msgId': 'm2',
        'replyTo': replyJson(),
      });
      await FakeRemoteTransport.pump();

      expect(received!.msgId, 'm2');
      expect(received!.replyTo, replyRef);
      api.stopEventPump();
    });

    test('share events carry the Rust-rendered notice verbatim', () async {
      final fake = FakeRemoteTransport();
      final api = HttpNodeApi(connect: () async => fake);
      SwarmEventJson? received;
      api.startEventPump((event) => received = event);

      fake.pushEvent({
        'eventType': 'share_updated',
        'peerId': 'peer-9',
        'notice': 'share-9 updated to rev 4 by peer-9 (2 written, 1 removed)',
      });
      await FakeRemoteTransport.pump();

      expect(received!.eventType, 'share_updated');
      expect(
        received!.notice,
        'share-9 updated to rev 4 by peer-9 (2 written, 1 removed)',
      );
      api.stopEventPump();
    });

    test('response frames are not delivered as events', () async {
      final fake = FakeRemoteTransport();
      final delivered = <SwarmEventJson>[];
      fake.onSend = (frame) {
        fake.respond(fake.frame(0), ok: <String>[]);
      };
      final api = HttpNodeApi(connect: () async => fake)
        ..startEventPump(delivered.add);

      await api.getLogs();
      await FakeRemoteTransport.pump();
      expect(delivered, isEmpty);
    });
  });

  group('HttpNodeApi attachments', () {
    test(
      'byte sends upload first, then pass the descriptor to the save call',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          if (request['method'] == 'saveOutgoingBroadcast') {
            fake.respond(request, ok: chatMessageJson(withAttachment: true));
          }
        };
        final api = HttpNodeApi(connect: () async => fake);
        final bytes = Uint8List.fromList([1, 2, 3, 4]);

        final message = await api.saveOutgoingBroadcast(
          content: '',
          attachmentBytes: bytes,
          attachmentName: 'photo.png',
        );

        expect(fake.uploads.single.$1, 'photo.png');
        expect(fake.uploads.single.$2, bytes);
        // Uploads travel over HTTP, not the WS protocol — the save call is the
        // only frame.
        final request = fake.frame(0);
        expect(request['method'], 'saveOutgoingBroadcast');
        final params = request['params']! as Map<String, dynamic>;
        expect(params['content'], '');
        // The descriptor rides in the persisted snake_case shape.
        expect(params['attachment'], {
          'file_id': 'sha-photo.png',
          'name': 'photo.png',
          'size': 4,
          'mime': null,
        });
        expect(message.attachment!.name, 'notes.txt');
      },
    );

    test(
      'resolveAttachmentLocation returns the transport download URL',
      () async {
        final fake = FakeRemoteTransport();
        final api = HttpNodeApi(connect: () async => fake);

        final url = await api.resolveAttachmentLocation('abc123');
        expect(url, 'http://node.test/api/files/abc123');
        // Pure URL resolution — no frame should have been sent.
        expect(fake.sentFrames, isEmpty);
      },
    );
  });

  group('HttpNodeApi model conversion', () {
    test('chat, group and event JSON parse replyTo snapshots', () {
      final chat = HttpNodeApi.chatMessageFromJson(
        chatMessageJson(replyTo: replyJson()),
      );
      expect(chat.replyTo, replyRef);

      final group = HttpNodeApi.groupMessageFromJson(
        groupMessageJson(replyTo: replyJson()),
      );
      expect(group.replyTo, replyRef);

      final event = HttpNodeApi.eventFromJson({
        'eventType': 'group_message',
        'replyTo': replyJson(),
      });
      expect(event.replyTo, replyRef);

      // Ordinary rows stay quote-free.
      expect(
        HttpNodeApi.chatMessageFromJson(chatMessageJson()).replyTo,
        isNull,
      );
      expect(
        HttpNodeApi.eventFromJson({'eventType': 'peer_connected'}).replyTo,
        isNull,
      );
    });

    test('live attachment descriptors are parsed and echoed on save', () async {
      final descriptor = chatMessageJson(withAttachment: true)['attachment'];
      final event = HttpNodeApi.eventFromJson({
        'eventType': 'broadcast',
        'peerId': 'peer-x',
        'content': '',
        'attachment': descriptor,
      });
      expect(event.attachment?.fileId, 'abc123');
      expect(event.attachment?.sizeLabel, '2 KiB');
      expect(event.attachment?.chip, '[file] notes.txt (2 KiB)');

      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = fake.frame(fake.sentFrames.length - 1);
        fake.respond(request, ok: chatMessageJson(withAttachment: true));
      };
      final api = HttpNodeApi(connect: () async => fake);
      await api.saveIncomingMessage(
        content: '',
        peerId: 'peer-x',
        isDirect: false,
        encrypted: false,
        attachment: event.attachment,
      );
      expect(fake.frame(0)['params']['attachment'], descriptor);
    });

    test('share_offered events carry the Rust-built typed offer', () {
      final event = HttpNodeApi.eventFromJson({
        'eventType': 'share_offered',
        'peerId': 'peer-7',
        'shareOffer': {
          'shareId': 'share-42',
          'name': 'Photos',
          'kind': 'public',
          'revision': 3,
          'publicWrite': true,
          'ownerUserId': 'owner',
        },
      });
      final offer = event.shareOffer;
      expect(offer, isNotNull);
      expect(offer!.shareId, 'share-42');
      expect(offer.name, 'Photos');
      expect(offer.kind, ShareKind.public);
      expect(offer.revision, BigInt.from(3));
      expect(offer.publicWrite, isTrue);
      expect(offer.ownerUserId, 'owner');

      // Non-offer events (including an explicit null) stay quote-free.
      expect(
        HttpNodeApi.eventFromJson({'eventType': 'peer_connected'}).shareOffer,
        isNull,
      );
      expect(
        HttpNodeApi.eventFromJson({
          'eventType': 'share_offered',
          'shareOffer': null,
        }).shareOffer,
        isNull,
      );
    });

    test(
      'call_media events preserve decoded PCM audio on the web transport',
      () {
        final event = HttpNodeApi.eventFromJson({
          'eventType': 'call_media',
          'peerId': 'peer-a',
          'audio': [0, 128, -128, 32767, -32768],
        });
        expect(event.eventType, 'call_media');
        expect(event.audio, isA<Int16List>());
        expect(event.audio, [0, 128, -128, 32767, -32768]);

        // Events without audio (including a null from Rust) stay null, so the
        // call screen's `_acceptPeerAudio` still no-ops for non-media events.
        expect(
          HttpNodeApi.eventFromJson({'eventType': 'peer_connected'}).audio,
          isNull,
        );
        expect(
          HttpNodeApi.eventFromJson({
            'eventType': 'call_media',
            'audio': null,
          }).audio,
          isNull,
        );
      },
    );

    test(
      'getContactsWithStats parses rows, devices, and stat counts',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          fake.respond(
            fake.frame(0),
            ok: [
              {
                'contactId': 'user-1',
                'isUser': true,
                'displayName': 'Alice',
                'deviceCount': 2,
                'deviceRows': [
                  {
                    'peerId': 'peer-a',
                    'displayName': 'Alice phone',
                    'firstSeen': '2026-10-01 00:00:00',
                    'lastSeen': '2026-10-02 00:00:00',
                    'receivedNickname': null,
                    'localNickname': 'Al',
                  },
                ],
                'firstSeen': '2026-10-01 00:00:00',
                'lastSeen': '2026-10-02 00:00:00',
                'dmCount': 3,
                'broadcastSentToPeer': 1,
              },
            ],
          );
        };
        final api = HttpNodeApi(connect: () async => fake);

        final rows = await api.getContactsWithStats();
        final row = rows.single;
        expect(row.contactId, 'user-1');
        expect(row.deviceCount, BigInt.two);
        expect(row.dmCount.toInt(), 3);
        expect(row.broadcastSentToPeer.toInt(), 1);
        expect(row.deviceRows.single.localNickname, 'Al');
      },
    );

    test('sortContacts round-trips rows with integer counts', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = fake.frame(0);
        // Answer with the same rows the client sent (server echoes order).
        fake.respond(
          request,
          ok: (request['params']! as Map<String, dynamic>)['contacts'],
        );
      };
      final api = HttpNodeApi(connect: () async => fake);
      final row = ContactSortInput(
        contactId: 'user-1',
        displayName: 'Alice',
        lastSeen: '2026-10-02 00:00:00',
        firstSeen: '2026-10-01 00:00:00',
        dmCount: 5,
        broadcastSentToPeer: 2,
      );

      final sorted = await api.sortContacts(
        contacts: [row],
        sortColumn: 1,
        ascending: false,
      );

      final params = fake.frame(0)['params']! as Map<String, dynamic>;
      expect(params['sortColumn'], 1);
      expect(params['ascending'], isFalse);
      // i64 fields travel as plain JSON numbers.
      expect((params['contacts'] as List).single['dmCount'], 5);
      final parsed = sorted.single;
      expect(parsed.contactId, 'user-1');
      expect(parsed.dmCount.toInt(), 5);
      expect(parsed.broadcastSentToPeer.toInt(), 2);
    });

    test('getPeersWithStats parses nullable nicknames and counts', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        fake.respond(
          fake.frame(0),
          ok: [
            {
              'peerId': 'peer-1',
              'displayName': 'Alice',
              'firstSeen': '2026-10-01 00:00:00',
              'lastSeen': '2026-10-02 00:00:00',
              'nickname': 'received',
              'localNickname': null,
              'dmCount': 4,
              'broadcastSentToPeer': 0,
            },
          ],
        );
      };
      final api = HttpNodeApi(connect: () async => fake);

      final rows = await api.getPeersWithStats();
      expect(rows.single.nickname, 'received');
      expect(rows.single.localNickname, isNull);
      expect(rows.single.dmCount.toInt(), 4);
    });

    test('status, identity, and pure-helper shapes parse', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = fake.frame(fake.sentFrames.length - 1);
        switch (request['method']) {
          case 'getMobilePeerStatus':
            fake.respond(
              request,
              ok: {
                'databaseUrl': 'sqlite:///tmp/x.db',
                'localPeerId': '12D3KooWTEST',
                'selfNickname': 'Me',
              },
            );
          case 'getMyUserId':
            fake.respond(request, ok: 'user-42');
          case 'validateNickname':
            fake.respond(request, ok: true);
          case 'networkSizeLabel':
            fake.respond(request, ok: 'Small');
          default:
            fail('unexpected method ${request['method']}');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      final status = await api.getMobilePeerStatus();
      expect(status.databaseUrl, 'sqlite:///tmp/x.db');
      expect(status.localPeerId, '12D3KooWTEST');
      expect(status.selfNickname, 'Me');

      // initMobileDatabase mirrors the server status (server owns the DB).
      final init = await api.initMobileDatabase(dbPath: 'ignored');
      expect(init.localPeerId, '12D3KooWTEST');
      expect(init.databaseUrl, 'sqlite:///tmp/x.db');

      expect(await api.getMyUserId(), 'user-42');
      expect(await api.validateNickname(nickname: 'ok'), isTrue);
      expect(await api.networkSizeLabel(peerCount: 3), 'Small');
    });
  });

  group('HttpNodeApi pure-helper memo', () {
    test('formatTimeHhmm caches Rust answers for synchronous reads', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = fake.frame(0);
        final dt =
            (request['params']! as Map<String, dynamic>)['dt']! as String;
        // Mirror the Rust rule: HH:MM when the string is long enough.
        fake.respond(request, ok: dt.length >= 16 ? dt.substring(11, 16) : dt);
      };
      final api = HttpNodeApi(connect: () async => fake);
      const dt = '2026-10-19 08:42:00';

      expect(api.formatTimeHhmmSync(dt: dt), isNull); // cold miss
      expect(await api.formatTimeHhmm(dt: dt), '08:42');
      // Memo hit is synchronous and identical to Rust's answer.
      expect(api.formatTimeHhmmSync(dt: dt), '08:42');
      expect(
        fake.sentFrames,
        hasLength(1),
      ); // memo prevents a second round trip
    });

    test('isAtBottom forwards the geometry as integers', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = fake.frame(0);
        fake.respond(request, ok: true);
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(
        await api.isAtBottom(scrollOffset: 500, total: 580, visible: 80),
        isTrue,
      );
      expect(fake.frame(0)['params'], {
        'scrollOffset': 500,
        'total': 580,
        'visible': 80,
      });
    });
  });

  group('HttpNodeApi connection lifecycle', () {
    test('pending calls fail on drop; the next call reconnects', () async {
      final fakes = <FakeRemoteTransport>[];
      final api = HttpNodeApi(
        connect: () async {
          final fake = FakeRemoteTransport();
          fakes.add(fake);
          return fake;
        },
      );

      // First call hangs (no response), then the connection drops.
      final hanging = api.getLogs();
      await FakeRemoteTransport.pump();
      fakes.single.drop();
      await expectLater(hanging, throwsA(isA<Exception>()));

      // A fresh connection is established transparently for the next call.
      // (The factory runs synchronously inside the call's first step, so the
      // second fake exists before its request frame is sent.)
      final second = api.getLogs();
      fakes[1].onSend = (frame) {
        fakes[1].respond(fakes[1].frame(0), ok: ['log line']);
      };
      expect(await second, ['log line']);
      expect(fakes, hasLength(2));
    });

    test('repeated calls reuse one connection', () async {
      var connects = 0;
      late FakeRemoteTransport fake;
      final api = HttpNodeApi(
        connect: () async {
          connects++;
          fake = FakeRemoteTransport();
          fake.onSend = (frame) {
            fake.respond(fake.frame(fake.sentFrames.length - 1), ok: []);
          };
          return fake;
        },
      );

      await api.clearLogs();
      await api.stopNode();
      api.startEventPump((_) {}); // pump registration is transport-local

      expect(connects, 1);
      expect(fake.sentFrames, hasLength(2));
      expect(fake.frame(1)['method'], 'stopNode');
    });
  });

  group('HttpNodeApi share facade', () {
    const shareJson = {
      'shareId': 'share-1',
      'ownerUserId': 'user-1',
      'name': 'Photos',
      'kind': 'private',
      'publicWrite': false,
      'localRoot': null,
      'revision': 4,
    };
    const manifestJson = {
      'shareId': 'share-1',
      'name': 'Photos',
      'revision': 4,
      'entries': [
        {
          'path': 'a.txt',
          'fileId': 'sha-a',
          'size': 3,
          'mime': 'text/plain',
          'sizeLabel': '3 B',
        },
      ],
    };

    test(
      'list/get/create parse the Rust DTOs and forward camelCase params',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          switch (request['method']) {
            case 'listShares':
            case 'createShare':
              fake.respond(request, ok: [shareJson]);
            case 'getShare':
              fake.respond(request, ok: shareJson);
            default:
              fail('unexpected method ${request['method']}');
          }
        };
        final api = HttpNodeApi(connect: () async => fake);

        final listed = await api.listShares();
        expect(listed.single, isA<MobileShare>());
        expect(listed.single.shareId, 'share-1');
        expect(listed.single.revision.toInt(), 4);

        final one = await api.getShare('share-1');
        expect(one?.name, 'Photos');
        expect(fake.frame(1)['params'], {'shareId': 'share-1'});

        // The server answers createShare with one object, not a list.
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          fake.respond(request, ok: shareJson);
        };
        final created = await api.createShare(
          params: CreateShareParams(
            name: 'Photos',
            kind: 'private',
            publicWrite: false,
          ),
        );
        expect(created.shareId, 'share-1');
        expect(fake.frame(2)['params'], {
          'name': 'Photos',
          'kind': 'private',
          'publicWrite': false,
        });
      },
    );

    test(
      'setShareVisibility sends camelCase params and parses the row',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          expect(request['method'], 'setShareVisibility');
          fake.respond(
            request,
            ok: {...shareJson, 'kind': 'public', 'publicWrite': true},
          );
        };
        final api = HttpNodeApi(connect: () async => fake);

        final updated = await api.setShareVisibility(
          shareId: 'share-1',
          kind: 'public',
          publicWrite: true,
        );
        expect(updated.kind, 'public');
        expect(updated.publicWrite, isTrue);
        expect(fake.frame(0)['params'], {
          'shareId': 'share-1',
          'kind': 'public',
          'publicWrite': true,
        });
      },
    );

    test(
      'deletion revision forwards camelCase params and parses the result',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          expect(request['method'], 'reviseShareManifestForDeletion');
          expect(request['params'], {
            'shareId': 'share-1',
            'removedPaths': ['docs/a.md', 'docs/b.md'],
          });
          fake.respond(request, ok: manifestJson);
        };
        final api = HttpNodeApi(connect: () async => fake);

        final revised = await api.reviseShareManifestForDeletion(
          params: ReviseShareManifestForDeletionParams(
            shareId: 'share-1',
            removedPaths: const ['docs/a.md', 'docs/b.md'],
          ),
        );
        expect(revised.revision, BigInt.from(4));
        expect(revised.entries.single.path, 'a.txt');
      },
    );

    test(
      'manifest/readvertise/publish shapes round-trip through JSON',
      () async {
        final fake = FakeRemoteTransport();
        fake.onSend = (frame) {
          final request = fake.frame(fake.sentFrames.length - 1);
          switch (request['method']) {
            case 'loadShareManifest':
            case 'snapshotShare':
            case 'addFilesToShare':
              fake.respond(request, ok: manifestJson);
            default:
              fake.respond(request, ok: null);
          }
        };
        final api = HttpNodeApi(connect: () async => fake);

        final manifest = await api.loadShareManifest('share-1');
        expect(manifest?.revision, BigInt.from(4));
        expect(manifest?.entries.single.path, 'a.txt');
        expect(manifest?.entries.single.size, BigInt.from(3));

        await api.readvertiseShare(shareId: 'share-1', peerId: 'peer-2');
        final readvertiseParams =
            fake.frame(1)['params']! as Map<String, dynamic>;
        expect(readvertiseParams, {'shareId': 'share-1', 'peerId': 'peer-2'});

        final added = await api.addFilesToShare(
          shareId: 'share-1',
          paths: ['/tmp/a.txt'],
        );
        expect(fake.frame(2)['method'], 'addFilesToShare');
        expect(fake.frame(2)['params'], {
          'shareId': 'share-1',
          'paths': ['/tmp/a.txt'],
          'allowSymlinks': false,
        });
        expect(added.revision, BigInt.from(4));

        await api.publishShareSnapshot(
          peerId: 'peer-1',
          baseRevision: PlatformInt64Util.from(4),
          manifest: manifest!,
        );
        final publishParams = fake.frame(3)['params']! as Map<String, dynamic>;
        expect(publishParams['baseRevision'], 4);
        expect(
          (publishParams['manifest'] as Map)['entries'],
          manifestJson['entries'],
        );
        expect(publishParams['manifest'], manifestJson);

        // An unused ShareEntry import is a compile-time guard here.
        expect(
          ShareEntry(
            path: 'a.txt',
            fileId: 'sha-a',
            size: BigInt.from(3),
            mime: 'text/plain',
            sizeLabel: '3 B',
          ),
          manifest.entries.single,
        );
      },
    );
  });

  group('HttpNodeApi sync cache warmup', () {
    test('messageSenderLabelSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'messageSenderLabel') {
          fake.respond(request, ok: 'Alice');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(
        api.messageSenderLabelSync(
          senderNickname: 'Alice',
          peerId: 'p1',
          isOwn: false,
        ),
        isNull,
      );
      // A second cold miss before the response must not send a duplicate.
      expect(
        api.messageSenderLabelSync(
          senderNickname: 'Alice',
          peerId: 'p1',
          isOwn: false,
        ),
        isNull,
      );
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(
        api.messageSenderLabelSync(
          senderNickname: 'Alice',
          peerId: 'p1',
          isOwn: false,
        ),
        'Alice',
      );
      // Deduped: only one warmup request was sent.
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'messageSenderLabel'),
        hasLength(1),
      );
    });

    test('formatTimeHhmmSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'formatTimeHhmm') {
          fake.respond(request, ok: '10:00');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.formatTimeHhmmSync(dt: '2026-01-01 10:00:00'), isNull);
      expect(api.formatTimeHhmmSync(dt: '2026-01-01 10:00:00'), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.formatTimeHhmmSync(dt: '2026-01-01 10:00:00'), '10:00');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'formatTimeHhmm'),
        hasLength(1),
      );
    });

    test('quotedHeaderSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'quotedHeader') {
          fake.respond(request, ok: '↳ Alice: hi');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);
      const reply = ReplyRef(msgId: 'm1', sender: 'Alice', preview: 'hi');

      expect(api.quotedHeaderSync(reply: reply), isNull);
      expect(api.quotedHeaderSync(reply: reply), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.quotedHeaderSync(reply: reply), '↳ Alice: hi');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'quotedHeader'),
        hasLength(1),
      );
    });

    test('filterContactsSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      const input = ContactFilterInput(
        contactId: 'user-1',
        contactDisplayName: 'Alice',
        devicePeerIds: ['peer-a'],
        deviceDisplayNames: ['Phone'],
      );
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'filterContacts') {
          fake.respond(request, ok: [HttpNodeApi.contactFilterToJson(input)]);
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(
        api.filterContactsSync(contacts: const [input], query: 'ali'),
        isNull,
      );
      expect(
        api.filterContactsSync(contacts: const [input], query: 'ali'),
        isNull,
      );
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      final warmed = api.filterContactsSync(
        contacts: const [input],
        query: 'ali',
      );
      expect(warmed, isNotNull);
      expect(warmed!.single.contactId, 'user-1');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'filterContacts'),
        hasLength(1),
      );
    });

    test('circuitListenAddrsSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      const addrs = [
        '/ip4/192.168.1.2/tcp/4001',
        '/ip4/203.0.113.10/tcp/4001/p2p/relay/p2p-circuit',
      ];
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'circuitListenAddrs') {
          fake.respond(request, ok: [addrs[1]]);
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.circuitListenAddrsSync(listenAddrs: addrs), isNull);
      expect(api.circuitListenAddrsSync(listenAddrs: addrs), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.circuitListenAddrsSync(listenAddrs: addrs), [addrs[1]]);
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'circuitListenAddrs'),
        hasLength(1),
      );
    });

    test('editedMarkerSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'editedMarker') {
          fake.respond(request, ok: ' (edited)');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.editedMarkerSync(), isNull);
      expect(api.editedMarkerSync(), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.editedMarkerSync(), ' (edited)');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'editedMarker'),
        hasLength(1),
      );
    });

    test('formatLogsForCopySync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'formatLogsForCopy') {
          fake.respond(request, ok: 'line one\nline two');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.formatLogsForCopySync(logs: const []), isNull);
      expect(
        api.formatLogsForCopySync(logs: const ['line one', 'line two']),
        isNull,
      );
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(
        api.formatLogsForCopySync(logs: const ['line one', 'line two']),
        'line one\nline two',
      );
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'formatLogsForCopy'),
        hasLength(1),
      );
    });

    test('formatClipboardMessageSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'formatClipboardMessage') {
          fake.respond(request, ok: 'Alice: hello');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(
        api.formatClipboardMessageSync(
          isOwn: true,
          content: 'hello',
          edited: false,
          timestamp: '10:00',
        ),
        isNull,
      );
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(
        api.formatClipboardMessageSync(
          isOwn: true,
          content: 'hello',
          edited: false,
          timestamp: '10:00',
        ),
        'Alice: hello',
      );
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'formatClipboardMessage'),
        hasLength(1),
      );
    });

    test('isShareOwnerSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'isShareOwner') {
          fake.respond(request, ok: true);
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.isShareOwnerSync(ownerUserId: 'u1', ownUserId: 'u1'), isNull);
      expect(api.isShareOwnerSync(ownerUserId: 'u1', ownUserId: 'u1'), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.isShareOwnerSync(ownerUserId: 'u1', ownUserId: 'u1'), isTrue);
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'isShareOwner'),
        hasLength(1),
      );
    });

    test('sharePublicWriteLabelSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'sharePublicWriteLabel') {
          fake.respond(request, ok: 'yes');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.sharePublicWriteLabelSync(publicWrite: true), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.sharePublicWriteLabelSync(publicWrite: true), 'yes');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'sharePublicWriteLabel'),
        hasLength(1),
      );
    });

    test('share label sync helpers warm Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        switch (request['method']) {
          case 'shareKindLabel':
            fake.respond(request, ok: 'public');
          case 'shareModeLabel':
            fake.respond(request, ok: 'readonly');
          case 'shareLocalRootLabel':
            fake.respond(request, ok: 'Not bound on this device');
          case 'shareListMeta':
            fake.respond(request, ok: 'public · rev 2');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.shareKindLabelSync(kind: 'public'), isNull);
      expect(api.shareModeLabelSync(mode: 'readonly'), isNull);
      expect(api.shareLocalRootLabelSync(), isNull);
      expect(
        api.shareListMetaSync(kind: 'public', revision: 2, hasLocalRoot: false),
        isNull,
      );
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.shareKindLabelSync(kind: 'public'), 'public');
      expect(api.shareModeLabelSync(mode: 'readonly'), 'readonly');
      expect(api.shareLocalRootLabelSync(), 'Not bound on this device');
      expect(
        api.shareListMetaSync(kind: 'public', revision: 2, hasLocalRoot: false),
        'public · rev 2',
      );
      for (final method in [
        'shareKindLabel',
        'shareModeLabel',
        'shareLocalRootLabel',
        'shareListMeta',
      ]) {
        expect(
          fake.sentFrames
              .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
              .where((m) => m == method),
          hasLength(1),
        );
      }
    });

    test('dhtModeLabelSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'dhtModeLabel') {
          fake.respond(request, ok: 'Public');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.dhtModeLabelSync(mode: 'public'), isNull);
      expect(api.dhtModeLabelSync(mode: 'public'), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.dhtModeLabelSync(mode: 'public'), 'Public');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'dhtModeLabel'),
        hasLength(1),
      );
    });

    test('dhtModeSubtitleSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'dhtModeSubtitle') {
          fake.respond(request, ok: 'Public: join the public IPFS DHT');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.dhtModeSubtitleSync(mode: 'public'), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(
        api.dhtModeSubtitleSync(mode: 'public'),
        'Public: join the public IPFS DHT',
      );
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'dhtModeSubtitle'),
        hasLength(1),
      );
    });

    test('chatTopic returns Rust-owned topic', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'chatTopic') {
          fake.respond(request, ok: 'test-net');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(await api.chatTopic(), 'test-net');
      expect(await api.chatTopic(), 'test-net');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'chatTopic'),
        hasLength(1),
      );
    });

    test('peerDisplayNameOrShort calls Rust-owned method', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'peerDisplayNameOrShort') {
          fake.respond(request, ok: 'Alice (abc)');
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(await api.peerDisplayNameOrShort('12D3KooWPeer'), 'Alice (abc)');
      final request =
          jsonDecode(fake.sentFrames.single) as Map<String, dynamic>;
      expect(request['method'], 'peerDisplayNameOrShort');
      expect(
        (request['params'] as Map<String, dynamic>)['peerId'],
        '12D3KooWPeer',
      );
    });

    test('nameOriginSync warms Rust cache on cold miss', () async {
      final fake = FakeRemoteTransport();
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'nameOrigin') {
          fake.respond(
            request,
            ok: {
              'label': 'Local nickname',
              'detail': 'You set this nickname for the peer.',
            },
          );
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(
        api.nameOriginSync(localNickname: 'L', receivedNickname: 'R'),
        isNull,
      );
      expect(
        api.nameOriginSync(localNickname: 'L', receivedNickname: 'R'),
        isNull,
      );
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      final warmed = api.nameOriginSync(
        localNickname: 'L',
        receivedNickname: 'R',
      );
      expect(warmed, isNotNull);
      expect(warmed!.label, 'Local nickname');
      expect(warmed.detail, 'You set this nickname for the peer.');
      expect(
        fake.sentFrames
            .map((f) => (jsonDecode(f) as Map<String, dynamic>)['method'])
            .where((m) => m == 'nameOrigin'),
        hasLength(1),
      );
    });

    test('formatTimeHhmmSync retries warmup after a failed request', () async {
      final fake = FakeRemoteTransport();
      var calls = 0;
      fake.onSend = (frame) {
        final request = jsonDecode(frame) as Map<String, dynamic>;
        if (request['method'] == 'formatTimeHhmm') {
          calls += 1;
          if (calls == 1) {
            fake.respondError(request, 'boom');
          } else {
            fake.respond(request, ok: '10:00');
          }
        }
      };
      final api = HttpNodeApi(connect: () async => fake);

      expect(api.formatTimeHhmmSync(dt: '2026-01-01 10:00:00'), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();
      // Failed warmup must not poison the key.
      expect(api.formatTimeHhmmSync(dt: '2026-01-01 10:00:00'), isNull);
      await FakeRemoteTransport.pump();
      await FakeRemoteTransport.pump();

      expect(api.formatTimeHhmmSync(dt: '2026-01-01 10:00:00'), '10:00');
      expect(calls, 2);
    });
  });
}
