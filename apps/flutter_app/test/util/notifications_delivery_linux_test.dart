@TestOn('linux')
library;

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/rust/notifications.dart' as rust;
import 'package:p2p_app_flutter/src/util/notifications.dart';
import 'package:p2p_app_flutter/src/util/notifications_platform.dart' as platform;

void main() {
  group('Linux desktop notification delivery integration', () {
    tearDown(() {
      platform.setProcessRunnerForTest(null);
      soundDelivery = platform.platformBeep;
      systemDelivery =
          ({required String title, required String body}) =>
              platform.platformShowNotification(title, body);
      setFocusedConversation(null);
      setAppInForeground(true);
    });

    test('deliverNotification sends desktop notification via gdbus fallback',
        () async {
      final calls = <List<String>>[];
      platform.setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'gdbus') {
          return ProcessResult(0, 0, '(uint32 7,)', '');
        }
        return ProcessResult(0, 127, '', 'not found');
      });

      setFocusedConversation('dm:other');
      await deliverNotification(
        const rust.Notification(
          title: 'Alice',
          body: 'hello from linux',
          conversationKey: 'dm:alice',
          sound: false,
          desktop: true,
        ),
      );

      expect(calls.any((c) => c.first == 'notify-send'), isTrue);
      final gdbus = calls.lastWhere((c) => c.first == 'gdbus');
      expect(gdbus, contains('Alice'));
      expect(gdbus, contains('hello from linux'));
      expect(gdbus, contains('org.freedesktop.Notifications.Notify'));
    });

    test('focused conversation suppresses notification (real focus logic)',
        () async {
      final calls = <List<String>>[];
      platform.setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        return ProcessResult(0, 0, '', '');
      });

      setFocusedConversation('dm:alice');
      await deliverNotification(
        const rust.Notification(
          title: 'Alice',
          body: 'hello',
          conversationKey: 'dm:alice',
          sound: true,
          desktop: true,
        ),
      );

      expect(calls, isEmpty);
    });

    test('background app delivers even when conversation is focused', () async {
      final calls = <List<String>>[];
      platform.setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'gdbus') return ProcessResult(0, 0, '(uint32 8,)', '');
        return ProcessResult(0, 127, '', 'not found');
      });

      setFocusedConversation('dm:alice');
      setAppInForeground(false);
      await deliverNotification(
        const rust.Notification(
          title: 'Alice',
          body: 'background hello',
          conversationKey: 'dm:alice',
          sound: false,
          desktop: true,
        ),
      );

      expect(calls.any((c) => c.first == 'gdbus'), isTrue);
    });

    test('sound uses real fallback command chain', () async {
      final calls = <List<String>>[];
      platform.setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'pw-play') return ProcessResult(0, 0, '', '');
        return ProcessResult(0, 127, '', 'missing');
      });

      setFocusedConversation(null);
      await deliverNotification(
        const rust.Notification(
          title: 'Alice',
          body: 'sound only',
          conversationKey: 'dm:alice',
          sound: true,
          desktop: false,
        ),
      );

      expect(calls.map((c) => c.first).toList(), contains('pw-play'));
      expect(calls.any((c) => c.first == 'gdbus'), isFalse);
    });
  });
}
