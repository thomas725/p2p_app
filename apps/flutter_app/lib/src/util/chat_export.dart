// Transcript-export seam for chat conversations.
//
// Rust renders the canonical transcript text (sender labels, bodies,
// timestamps); Dart only picks the scope, turns the returned UTF-8 text into
// bytes and hands it to the platform save dialog. The picker sits behind a
// seam so widget tests exercise the export without a platform channel,
// mirroring `location_export.dart`.

import 'dart:convert';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart' show shortIdTail;

/// Result of a transcript save: the URI chosen by the user, or `null` on
/// cancellation.
typedef SaveTranscriptOverride =
    Future<Uri?> Function({required String fileName, required Uint8List bytes});

/// Injectable platform seam. Replace in tests; production uses `file_picker`.
SaveTranscriptOverride saveTranscriptOverride = _saveViaFilePicker;

Future<Uri?> _saveViaFilePicker({
  required String fileName,
  required Uint8List bytes,
}) => FilePicker.saveFile(
  fileName: fileName,
  bytes: bytes,
  mimeType: 'text/plain',
);

/// Deterministic output file name: scope tag + epoch seconds, no user text.
String transcriptFileName({String? peerId, String? groupId}) {
  final scope = groupId ?? peerId;
  final tag = scope == null
      ? 'broadcast'
      : shortIdTail(groupId ?? peerId!).toLowerCase();
  final secs = DateTime.now().millisecondsSinceEpoch ~/ 1000;
  return 'transcript_${tag}_$secs.txt';
}

/// Export one conversation (scope: `groupId` wins, then `peerId`, both null =
/// broadcast) and save it through the seam. Returns the chosen URI, or `null`
/// when the user cancelled.
Future<Uri?> exportConversationTranscript(
  NodeApi api, {
  String? peerId,
  String? groupId,
  SaveTranscriptOverride? override,
}) async {
  final text = await api.exportChatTranscript(peerId: peerId, groupId: groupId);
  return (override ?? saveTranscriptOverride)(
    fileName: transcriptFileName(peerId: peerId, groupId: groupId),
    bytes: utf8.encode(text),
  );
}
