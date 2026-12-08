// Unit tests for the Linux PipeWire call-audio adapter.
//
// No real audio device is needed: the adapter's command names are pointed at
// tiny shell scripts that emit or consume raw s16le PCM on stdout/stdin. The
// test only runs on Linux (the adapter is Linux-only by design).

import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:p2p_app_flutter/src/util/call_audio.dart';
import 'package:p2p_app_flutter/src/util/call_audio_platform_linux.dart';

void main() {
  group('LinuxCallAudio', () {
    late Directory tempDir;
    late String originalRecord;
    late String originalPlay;

    setUp(() async {
      originalRecord = linuxPwRecordCommand;
      originalPlay = linuxPwPlayCommand;
      tempDir = await Directory.systemTemp.createTemp('p2p_call_audio_test_');
    });

    tearDown(() async {
      linuxPwRecordCommand = originalRecord;
      linuxPwPlayCommand = originalPlay;
      if (tempDir.existsSync()) {
        await tempDir.delete(recursive: true);
      }
    });

    Future<String> writeScript(String name, String body) async {
      final file = File('${tempDir.path}/$name');
      await file.writeAsString(body);
      await Process.run('chmod', <String>['+x', file.path]);
      return file.path;
    }

    test(
      'captures 320-sample frames and plays pcm to the playback process',
      () async {
        // Emit exactly two 20 ms frames (320 samples * 2 bytes * 2 = 1280 bytes)
        // of silence, then exit.
        final record = await writeScript('fake_record.sh', '''#!/bin/sh
dd if=/dev/zero bs=1280 count=1 2>/dev/null
''');
        // Copy stdin to a file so the test can inspect what was played.
        final playedPath = '${tempDir.path}/played.raw';
        final play = await writeScript('fake_play.sh', '''#!/bin/sh
cat > "$playedPath"
''');

        linuxPwRecordCommand = record;
        linuxPwPlayCommand = play;

        final adapter = LinuxCallAudio();
        final frames = <List<int>>[];
        final done = Completer<void>();
        await adapter.start(
          onPcm: (List<int> pcm) {
            frames.add(List<int>.from(pcm));
            if (frames.length >= 2 && !done.isCompleted) {
              done.complete();
            }
          },
        );

        adapter.play(List<int>.filled(callAudioFrameSamples, 1000));
        await done.future.timeout(const Duration(seconds: 2));
        await adapter.stop();

        expect(frames.length, greaterThanOrEqualTo(2));
        expect(frames[0].length, callAudioFrameSamples);
        expect(frames[1].length, callAudioFrameSamples);
        expect(frames[0].every((int s) => s == 0), isTrue);

        final played = File(playedPath);
        expect(played.existsSync(), isTrue);
        final bytes = await played.readAsBytes();
        expect(bytes.length, callAudioFrameSamples * 2);
        // 1000 in little-endian s16 is e8 03.
        expect(bytes[0], 0xe8);
        expect(bytes[1], 0x03);
      },
    );

    test(
      'reports a capture error when the record command is missing',
      () async {
        final play = await writeScript('fake_play.sh', '''#!/bin/sh
cat >/dev/null
''');
        linuxPwRecordCommand = '${tempDir.path}/no_such_pw_record';
        linuxPwPlayCommand = play;

        final adapter = LinuxCallAudio();
        await adapter.start(onPcm: (_) {});

        expect(adapter.captureError, isNotNull);
        expect(adapter.captureError, contains('Microphone unavailable'));

        await adapter.stop();
      },
    );

    test('stop is safe before start and safe to call twice', () async {
      final adapter = LinuxCallAudio();
      await adapter.stop();
      await adapter.stop();
    });
  });
}
