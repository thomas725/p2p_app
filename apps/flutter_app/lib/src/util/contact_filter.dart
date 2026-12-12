/// Local mirror of Rust's `contacts::contact_matches_fields` rule.
///
/// The canonical filter lives in Rust (`mobile_api::filterContacts`); this is
/// used only as a synchronous/last-resort fallback when the Rust API is
/// unavailable (e.g. first render before async resolve, or FRB-less tests).
bool contactFilterMatches({
  required String query,
  required String contactId,
  required String contactDisplayName,
  required Iterable<String> devicePeerIds,
  required Iterable<String> deviceDisplayNames,
}) {
  final q = query.trim().toLowerCase();
  if (q.isEmpty) return true;
  bool has(String s) => s.toLowerCase().contains(q);
  return has(contactId) ||
      has(contactDisplayName) ||
      devicePeerIds.any(has) ||
      deviceDisplayNames.any(has);
}
