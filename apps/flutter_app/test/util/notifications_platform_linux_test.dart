import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/notifications_platform.dart';

void main() {
  group('Linux notification platform (integration on Linux host)', () {
    tearDown(() {
      setProcessRunnerForTest(null);
    });

    test('platformShowNotification uses notify-send when available', () async {
      final calls = <List<String>>[];
      setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        return ProcessResult(0, 0, '', '');
      });

      await platformShowNotification('Hello', 'World');

      expect(calls, hasLength(1));
      expect(calls.single[0], 'notify-send');
      expect(calls.single, contains('--app-name=P2P-Chat'));
      expect(calls.single, contains('Hello'));
      expect(calls.single, contains('World'));
    });

    test('falls back to gdbus when notify-send fails', () async {
      final calls = <List<String>>[];
      setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'notify-send') {
          return ProcessResult(0, 1, '', 'not found');
        }
        return ProcessResult(0, 0, '(uint32 1,)', '');
      });

      await platformShowNotification('Title', 'Body');

      expect(calls.map((c) => c.first).toList(), <String>['notify-send', 'gdbus']);
      final gdbus = calls.last;
      expect(gdbus, contains('call'));
      expect(gdbus, contains('--session'));
      expect(gdbus, contains('--dest'));
      expect(gdbus, contains('org.freedesktop.Notifications'));
      expect(gdbus, contains('--object-path'));
      expect(gdbus, contains('/org/freedesktop/Notifications'));
      expect(gdbus, contains('--method'));
      expect(gdbus, contains('org.freedesktop.Notifications.Notify'));
      expect(gdbus, contains('P2P-Chat'));
      expect(gdbus, contains('Title'));
      expect(gdbus, contains('Body'));
      expect(gdbus, contains('5000'));
    });

    test('falls back to gdbus when notify-send throws', () async {
      final calls = <List<String>>[];
      setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'notify-send') {
          throw const ProcessException('notify-send', <String>[]);
        }
        return ProcessResult(0, 0, '', '');
      });

      await platformShowNotification('A', 'B');
      expect(calls.map((c) => c.first).toList(), <String>['notify-send', 'gdbus']);
    });

    test('swallows errors when no notification tool is available', () async {
      setProcessRunnerForTest((exe, args) async {
        throw ProcessException(exe, args);
      });

      await platformShowNotification('A', 'B'); // should not throw
    });

    test('platformBeep uses first successful sound command', () async {
      final calls = <List<String>>[];
      setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'canberra-gtk-play') {
          return ProcessResult(0, 1, '', 'missing');
        }
        if (exe == 'pw-play') {
          return ProcessResult(0, 0, '', '');
        }
        return ProcessResult(0, 1, '', 'missing');
      });

      await platformBeep();

      expect(calls.map((c) => c.first).toList(), <String>[
        'canberra-gtk-play',
        'pw-play',
      ]);
    });

    test('platformBeep falls back through candidates then gives up silently', () async {
      final calls = <List<String>>[];
      setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        throw ProcessException(exe, args);
      });

      await platformBeep(); // should not throw
      expect(calls.map((c) => c.first), containsAll(<String>[
        'canberra-gtk-play',
        'pw-play',
        'paplay',
      ]));
    });

    test('requestPermission is a no-op on native targets', () async {
      await platformRequestPermission();
    });
  });
}
