import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' as mobile;
import 'dart:io' show Platform;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';

/// Android service method channel used by the app shell and settings screen.
const serviceChannel = MethodChannel('com.example.p2p_app_flutter/service');

/// Platform detection for the native targets; always false on web (where
/// `dart:io`'s `Platform` would throw — the `kIsWeb` const folds the
/// web build to `false` before `Platform` is ever evaluated).
final bool isAndroid = kIsWeb ? false : Platform.isAndroid;

/// True on native Linux desktop (not web, not Android).
final bool isLinux = kIsWeb ? false : Platform.isLinux;

/// Short display form of a stable id (peer id, group id, file id): the **last**
/// [max] characters, unchanged when the id already fits.
///
/// The tail rule mirrors Rust's `fmt::short_peer_id` (which the TUI uses for
/// every short-id label), so a truncated id reads as the same distinctive end
/// marker in both frontends instead of a prefix here and a suffix there. Ids in
/// this codebase are ASCII (base58/multibase, hex, UUID), so UTF-16 indexing is
/// safe.
String shortIdTail(String id, {int max = 8}) {
  try {
    return mobile.shortIdTail(id: id, max: BigInt.from(max));
  } catch (_) {
    return id.length <= max ? id : id.substring(id.length - max);
  }
}

/// Canonical label/details for where a peer's displayed name came from.
///
/// Mirrors Rust `nickname::name_origin` (TUI/web canonical source).
class NameOrigin {
  const NameOrigin({required this.label, required this.detail});
  final String label;
  final String detail;
}

/// Classify peer-name origin: local nickname > received nickname > generated.
///
/// Prefers the Rust-owned rule (same as TUI/web); falls back to the local
/// mirror when RustLib is unavailable (e.g. widget tests).
NameOrigin nameOrigin({String? localNickname, String? receivedNickname}) {
  try {
    final origin = nodeApi.nameOriginSync(
      localNickname: localNickname,
      receivedNickname: receivedNickname,
    );
    if (origin != null) return origin;
  } catch (_) {}
  try {
    final origin = mobile.nameOrigin(
      localNickname: localNickname,
      receivedNickname: receivedNickname,
    );
    return NameOrigin(label: origin.label, detail: origin.detail);
  } catch (_) {
    return _nameOriginFallback(
      localNickname: localNickname,
      receivedNickname: receivedNickname,
    );
  }
}

NameOrigin _nameOriginFallback({
  String? localNickname,
  String? receivedNickname,
}) {
  if (localNickname != null) {
    return const NameOrigin(
      label: 'Local nickname',
      detail: 'You set this nickname for the peer.',
    );
  }
  if (receivedNickname != null) {
    return const NameOrigin(
      label: 'Received nickname',
      detail: 'Announced by the peer. (Receipt time is not tracked.)',
    );
  }
  return const NameOrigin(
    label: 'Generated petname',
    detail: 'No nickname was known, so a petname was assigned locally.',
  );
}

/// SQLite database path passed to the Rust node (Android app-private dir on
/// Android, a local file elsewhere).
String get defaultDbPath => isAndroid
    ? '/data/data/com.example.p2p_app_flutter/databases/p2p.db'
    : 'p2p.db';

/// Resolves a Rust-owned notice, falling back to a local string only when the
/// notice lookup itself fails (e.g. FRB not initialized in tests).
Future<String> resolveNotice(
  Future<String> Function() load, {
  required String fallback,
}) async {
  try {
    return await load();
  } catch (_) {
    return fallback;
  }
}
