// Native-only directory and file pickers for file shares.
//
// Rust owns every policy decision here: `bindShare` canonicalises the root,
// `snapshotShare` walks it into content-addressed blobs with a revision bump,
// and `addFilesToShare` validates/stages explicit files. Dart only asks the
// operating system which paths the user chose, so plugin calls sit behind
// injectable seams for FFI-free widget tests.
library;

import 'package:file_picker/file_picker.dart';

/// Returns the chosen directory, or `null` when the user cancels.
typedef PickDirectoryOverride = Future<String?> Function();

PickDirectoryOverride pickDirectoryOverride = _pickViaPlugin;

Future<String?> _pickViaPlugin() => FilePicker.getDirectoryPath();

/// Returns chosen file paths, or `null` when the user cancels.
typedef PickFilesOverride = Future<List<String>?> Function();

PickFilesOverride pickFilesOverride = _pickFilesViaPlugin;

Future<List<String>?> _pickFilesViaPlugin() async {
  final files = await FilePicker.pickFiles();
  if (files.isEmpty) return null;
  final paths = files.map((file) => file.path).whereType<String>().toList();
  return paths.isEmpty ? null : paths;
}
