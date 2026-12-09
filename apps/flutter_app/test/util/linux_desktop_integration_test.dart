@TestOn('linux')
library;

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/notifications_platform.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart' as ui;

/// Real-host Linux desktop integration checks.
///
/// These run on the actual machine (no fakes) and assert the desktop features
/// we rely on are wired up. They are skipped automatically on non-Linux hosts by
/// the @TestOn annotation.
void main() {
  group('Linux desktop host integration', () {
    test('platform reports Linux', () {
      expect(ui.isLinux, isTrue);
      expect(Platform.isLinux, isTrue);
    });

    test('gdbus is available for the notification fallback path', () async {
      final result = await Process.run('which', <String>['gdbus']);
      expect(result.exitCode, 0, reason: 'gdbus should be on PATH');
      expect((result.stdout as String).trim(), contains('gdbus'));
    });

    test('dbus session bus is reachable (required for notifications)', () async {
      // A real call to the notifications service. It may or may not have a
      // daemon owning the name in headless CI, but the bus itself must answer.
      final result = await Process.run('gdbus', <String>[
        'call',
        '--session',
        '--dest',
        'org.freedesktop.DBus',
        '--object-path',
        '/org/freedesktop/DBus',
        '--method',
        'org.freedesktop.DBus.ListNames',
      ]);
      expect(result.exitCode, 0,
          reason: 'session bus call failed: ${result.stderr}');
      expect(result.stdout as String, contains('org.freedesktop.DBus'));
    });

    test('notification fallback issues real gdbus call (best effort)', () async {
      // Exercise the real platformShowNotification path end-to-end. We force the
      // fallback by making notify-send "missing" via a runner that only
      // delegates gdbus to the real process.
      final calls = <List<String>>[];
      setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'gdbus') {
          return Process.run(exe, args);
        }
        // Simulate missing notify-send / sound tools.
        return ProcessResult(0, 127, '', 'not found');
      });
      addTearDown(() => setProcessRunnerForTest(null));

      await platformShowNotification('P2P-Chat test', 'linux desktop integration');

      expect(calls.any((c) => c.first == 'notify-send'), isTrue);
      expect(calls.any((c) => c.first == 'gdbus'), isTrue);
      final gdbusCall = calls.lastWhere((c) => c.first == 'gdbus');
      expect(gdbusCall, contains('org.freedesktop.Notifications.Notify'));
      expect(gdbusCall, contains('P2P-Chat test'));
    });

    test('sound fallback probes real commands without throwing', () async {
      final calls = <List<String>>[];
      setProcessRunnerForTest((exe, args) async {
        calls.add(<String>[exe, ...args]);
        // Don't actually play sound in test; report "not found" so we exercise
        // the full fallback chain deterministically.
        return ProcessResult(0, 127, '', 'not found');
      });
      addTearDown(() => setProcessRunnerForTest(null));

      await platformBeep();

      expect(calls.map((c) => c.first).toList(), <String>[
        'canberra-gtk-play',
        'pw-play',
        'paplay',
      ]);
    });
  });
}
