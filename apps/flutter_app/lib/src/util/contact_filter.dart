import 'package:p2p_app_flutter/src/rust/mobile_api.dart' as mobile;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart'
    show ContactFilterInput;

/// Local mirror of Rust's `state::contact_matches` rule.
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
  final peerIds = devicePeerIds.toList(growable: false);
  final deviceNames = deviceDisplayNames.toList(growable: false);
  try {
    final out = mobile.filterContacts(
      contacts: [
        ContactFilterInput(
          contactId: contactId,
          contactDisplayName: contactDisplayName,
          devicePeerIds: peerIds,
          deviceDisplayNames: deviceNames,
        ),
      ],
      query: query,
    );
    return out.isNotEmpty;
  } catch (_) {
    final q = query.trim().toLowerCase();
    if (q.isEmpty) return true;
    bool has(String s) => s.toLowerCase().contains(q);
    return has(contactId) ||
        has(contactDisplayName) ||
        peerIds.any(has) ||
        deviceNames.any(has);
  }
}
