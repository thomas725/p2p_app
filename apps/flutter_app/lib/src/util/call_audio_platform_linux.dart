// Linux desktop device adapter for the call screen (US-044).
//
// Uses PipeWire's `pw-record`/`pw-play` to capture and play raw 16 kHz mono
// signed-16 PCM — exactly the wire format `call_media.rs` expects, so no
// resampling is needed. Both processes are started on [start] and killed on
// [stop]; capture failure leaves playback running and reports a user-facing
// reason (the same contract as the Android adapter).
//
// This runs only on the native Linux Flutter desktop (dart:io). The web build
// selects `call_audio_platform_web.dart` through the conditional import in
// `call_audio_device.dart`, so this file never enters a browser build.

import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'call_audio.dart';

/// PipeWire record/playback commands. Overridable in tests to point at a fake
/// binary without spawning real audio devices.
String linuxPwRecordCommand = 'pw-record';
String linuxPwPlayCommand = 'pw-play';

/// Native Linux (PipeWire) call audio adapter.
class LinuxCallAudio implements CallAudioAdapter {
  Process? _record;
  Process? _play;
  StreamSubscription<List<int>>? _recordSub;
  String? _captureError;
  bool _stopping = false;
  // Carry bytes across stdout chunks so every emitted frame is exactly
  // [callAudioFrameSamples] samples (640 bytes, s16le).
  final BytesBuilder _carry = BytesBuilder(copy: false);

  @override
  String? get captureError => _captureError;

  @override
  Future<void> start({required void Function(List<int> pcm) onPcm}) async {
    _stopping = false;
    _captureError = null;
    _carry.clear();

    await _startPlayback();
    await _startCapture(onPcm);
  }

  Future<void> _startPlayback() async {
    try {
      _play = await Process.start(linuxPwPlayCommand, _pwArgs());
      // Drain stdin errors so a broken pipe doesn't surface as an unhandled
      // async error when the process exits mid-call.
      unawaited(_play!.exitCode.then((_) {}, onError: (_) {}));
    } on Object catch (e) {
      // Playback unavailable: keep going so capture can still send audio.
      _play = null;
      _captureError ??= 'Speaker unavailable ($e)';
    }
  }

  Future<void> _startCapture(void Function(List<int> pcm) onPcm) async {
    try {
      _record = await Process.start(linuxPwRecordCommand, _pwArgs());
    } on Object catch (e) {
      _captureError = 'Microphone unavailable ($e)';
      return;
    }

    _recordSub = _record!.stdout.listen(
      (List<int> chunk) => _onCaptureChunk(chunk, onPcm),
      onError: (Object e) {
        if (_stopping) return;
        _captureError ??= 'Microphone capture failed ($e)';
      },
      onDone: () {
        if (_stopping) return;
        _captureError ??= 'Microphone capture stopped';
      },
      cancelOnError: false,
    );

    // If the process exits immediately (missing device / bad args), surface it.
    unawaited(_record!.exitCode.then((int code) {
      if (_stopping || code == 0) return;
      _captureError ??= 'Microphone capture exited (code $code)';
    }));
  }

  static List<String> _pwArgs() => const <String>[
        '--rate',
        '16000',
        '--channels',
        '1',
        '--format',
        's16',
        '--raw',
        '-',
      ];

  void _onCaptureChunk(List<int> chunk, void Function(List<int> pcm) onPcm) {
    if (_stopping) return;
    _carry.add(chunk);
    final bytes = _carry.takeBytes();
    final frameBytes = callAudioFrameSamples * 2;
    var offset = 0;
    while (offset + frameBytes <= bytes.length) {
      final frame = bytes.sublist(offset, offset + frameBytes);
      onPcm(_s16leToPcm(frame));
      offset += frameBytes;
    }
    if (offset < bytes.length) {
      _carry.add(bytes.sublist(offset));
    }
  }

  static List<int> _s16leToPcm(List<int> bytes) {
    final data = ByteData.sublistView(Uint8List.fromList(bytes));
    final out = List<int>.filled(callAudioFrameSamples, 0);
    for (var i = 0; i < callAudioFrameSamples; i++) {
      out[i] = data.getInt16(i * 2, Endian.little);
    }
    return out;
  }

  static Uint8List _pcmToS16le(List<int> pcm) {
    final out = Uint8List(pcm.length * 2);
    final data = ByteData.view(out.buffer);
    for (var i = 0; i < pcm.length; i++) {
      var sample = pcm[i];
      if (sample > 32767) sample = 32767;
      if (sample < -32768) sample = -32768;
      data.setInt16(i * 2, sample, Endian.little);
    }
    return out;
  }

  @override
  void play(List<int> pcm) {
    final proc = _play;
    if (proc == null || _stopping) return;
    try {
      proc.stdin.add(_pcmToS16le(pcm));
    } on Object {
      // The playback process exited; ignore further frames.
      _play = null;
    }
  }

  @override
  Future<void> stop() async {
    _stopping = true;
    await _recordSub?.cancel();
    _recordSub = null;

    final record = _record;
    _record = null;
    final play = _play;
    _play = null;

    if (record != null) {
      _kill(record);
      try {
        await record.exitCode.timeout(const Duration(milliseconds: 200));
      } on Object {
        // Already exited or timed out.
      }
    }
    if (play != null) {
      try {
        await play.stdin.close();
      } on Object {
        // Ignore; process may already be gone.
      }
      try {
        await play.exitCode.timeout(const Duration(milliseconds: 300));
      } on Object {
        _kill(play);
      }
    }
  }

  static void _kill(Process process) {
    try {
      process.kill(ProcessSignal.sigterm);
    } on Object {
      // Already exited.
    }
  }
}
