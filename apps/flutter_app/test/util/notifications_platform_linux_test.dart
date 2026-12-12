import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/notifications_platform.dart';

void main() {
  group('Linux notification platform (integration on Linux host)', () {
    test('platformShowNotification uses notify-send when available', () async {
      final calls = <List<String>>[];
      Future<int> runner(String exe, List<String> args) async {
        calls.add(<String>[exe, ...args]);
        return 0;
      }

      await platformShowNotification('Hello', 'World', runProcess: runner);

      expect(calls, hasLength(1));
      expect(calls.single[0], 'notify-send');
      expect(calls.single, contains('--app-name=P2P-Chat'));
      expect(calls.single, contains('Hello'));
      expect(calls.single, contains('World'));
    });

    test('falls back to gdbus when notify-send fails', () async {
      final calls = <List<String>>[];
      Future<int> runner(String exe, List<String> args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'notify-send') {
          return 1;
        }
        return 0;
      }

      await platformShowNotification('Title', 'Body', runProcess: runner);

      expect(calls.map((c) => c.first).toList(), <String>[
        'notify-send',
        'gdbus',
      ]);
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
      Future<int> runner(String exe, List<String> args) async {
        calls.add(<String>[exe, ...args]);
        if (exe == 'notify-send') {
          throw StateError('boom');
        }
        return 0;
      }

      await platformShowNotification('T', 'B', runProcess: runner);

      expect(calls.map((c) => c.first).toList(), <String>[
        'notify-send',
        'gdbus',
      ]);
    });

    test('does nothing when every command fails', () async {
      final calls = <List<String>>[];
      Future<int> runner(String exe, List<String> args) async {
        calls.add(<String>[exe, ...args]);
        return 1;
      }

      await platformShowNotification('T', 'B', runProcess: runner);

      expect(calls.map((c) => c.first).toList(), <String>[
        'notify-send',
        'gdbus',
      ]);
    });

    test(
      'platformBeep tries candidates in order and stops on success',
      () async {
        final calls = <List<String>>[];
        Future<int> runner(String exe, List<String> args) async {
          calls.add(<String>[exe, ...args]);
          if (exe == 'canberra-gtk-play') return 127;
          if (exe == 'pw-play') return 0;
          return 1;
        }

        await platformBeep(runProcess: runner);

        expect(calls.map((c) => c.first).toList(), <String>[
          'canberra-gtk-play',
          'pw-play',
        ]);
      },
    );

    test('platformBeep falls back through all candidates', () async {
      final calls = <List<String>>[];
      Future<int> runner(String exe, List<String> args) async {
        calls.add(<String>[exe, ...args]);
        return 1;
      }

      await platformBeep(runProcess: runner);

      expect(calls.map((c) => c.first).toList(), <String>[
        'canberra-gtk-play',
        'pw-play',
        'paplay',
      ]);
    });
  });
}
