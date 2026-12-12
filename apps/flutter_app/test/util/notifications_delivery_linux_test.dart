@TestOn('linux')
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/rust/notifications.dart' as rust;
import 'package:p2p_app_flutter/src/util/notifications.dart';
import 'package:p2p_app_flutter/src/util/notifications_platform.dart'
    as platform;

void main() {
  group('Linux desktop notification delivery integration', () {
    tearDown(() {
      soundDelivery = platform.platformBeep;
      systemDelivery = ({required String title, required String body}) =>
          platform.platformShowNotification(title, body);
      setFocusedConversation(null);
      setAppInForeground(true);
    });

    test(
      'deliverNotification sends desktop notification via gdbus fallback',
      () async {
        final calls = <List<String>>[];
        Future<int> runner(String exe, List<String> args) async {
          calls.add(<String>[exe, ...args]);
          if (exe == 'gdbus') return 0;
          return 127;
        }

        systemDelivery = ({required String title, required String body}) =>
            platform.platformShowNotification(title, body, runProcess: runner);
        soundDelivery = () => platform.platformBeep(runProcess: runner);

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
      },
    );

    test(
      'focused conversation suppresses notification (real focus logic)',
      () async {
        final calls = <List<String>>[];
        Future<int> runner(String exe, List<String> args) async {
          calls.add(<String>[exe, ...args]);
          return 0;
        }

        systemDelivery = ({required String title, required String body}) =>
            platform.platformShowNotification(title, body, runProcess: runner);
        soundDelivery = () => platform.platformBeep(runProcess: runner);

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
      },
    );

    test('background app delivers even when conversation is focused', () async {
      final calls = <List<String>>[];
      Future<int> runner(String exe, List<String> args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'gdbus') return 0;
        return 127;
      }

      systemDelivery = ({required String title, required String body}) =>
          platform.platformShowNotification(title, body, runProcess: runner);
      soundDelivery = () => platform.platformBeep(runProcess: runner);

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
      Future<int> runner(String exe, List<String> args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'pw-play') return 0;
        return 127;
      }

      systemDelivery = ({required String title, required String body}) =>
          platform.platformShowNotification(title, body, runProcess: runner);
      soundDelivery = () => platform.platformBeep(runProcess: runner);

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
