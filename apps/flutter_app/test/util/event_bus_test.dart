import 'package:flutter_test/flutter_test.dart';

import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/util/event_bus.dart';
import 'package:p2p_app_flutter/src/util/notifications.dart';

void main() {
  tearDown(() {
    soundDelivery = () async {};
    systemDelivery = ({required String title, required String body}) async {};
    setFocusedConversation(null);
    setEventSink(null);
  });

  test('publishEvent delivers to the current sink', () async {
    soundDelivery = () async {};
    systemDelivery = ({required String title, required String body}) async {};

    final received = <SwarmEventJson>[];
    setEventSink(received.add);

    final event = SwarmEventJson(
      eventType: 'message',
      peerId: 'peer-1',
      content: 'hello',
      encrypted: false,
    );
    publishEvent(event);

    expect(received, hasLength(1));
    expect(received.single.peerId, 'peer-1');
    expect(received.single.content, 'hello');
  });

  test('pushEventSink restores previous sink', () {
    final a = <SwarmEventJson>[];
    final b = <SwarmEventJson>[];
    setEventSink(a.add);
    final previous = pushEventSink(b.add);

    final event = SwarmEventJson(
      eventType: 'message',
      peerId: 'peer-2',
      content: 'hi',
      encrypted: false,
    );
    publishEvent(event);
    expect(a, isEmpty);
    expect(b, hasLength(1));

    setEventSink(previous);
    publishEvent(event);
    expect(a, hasLength(1));
  });

  test('publishEvent is safe when no sink is installed', () {
    soundDelivery = () async {};
    systemDelivery = ({required String title, required String body}) async {};
    setEventSink(null);

    final event = SwarmEventJson(
      eventType: 'message',
      peerId: 'peer-3',
      content: 'ignored',
      encrypted: false,
    );

    expect(() => publishEvent(event), returnsNormally);
  });
}
