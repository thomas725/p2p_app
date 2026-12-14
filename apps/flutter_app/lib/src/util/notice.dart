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
