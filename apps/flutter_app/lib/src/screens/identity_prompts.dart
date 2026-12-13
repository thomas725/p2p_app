import 'dart:typed_data';

import 'package:flutter/material.dart';

/// Prompt whether to bind an incoming device into this account. Shown when a
/// peer's `device_binding_intro` arrives; accepting mints a signed claim that
/// adds that peer's device to our user's device-set.
///
/// [accept] performs the bind (defaults to the FFI-backed `acceptDeviceBinding`
/// in production; injectable for widget tests).
Future<void> promptDeviceBinding(
  BuildContext context, {
  required String peerId,
  required String displayName,
  required Uint8List devicePubkey,
  required Future<void> Function(String peerId, Uint8List devicePubkey) accept,
}) async {
  final allowed = await showDialog<bool>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: const Text('Link device to my account?'),
      content: Text('Allow $displayName to join your account as a device?'),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(ctx, false),
          child: const Text('Decline'),
        ),
        FilledButton(
          onPressed: () => Navigator.pop(ctx, true),
          child: const Text('Allow'),
        ),
      ],
    ),
  );
  if (allowed == true) {
    await accept(peerId, devicePubkey);
  }
}

/// Prompt the user to accept or decline a verified friend request.
///
/// [requestId] is the opaque, per-request correlation id; Rust resolves it and
/// matches it against the stored invite's sender before signing the decision.
/// It is deliberately not this install's own peer id.
///
/// [respond] performs the signed decision (defaults to the FFI-backed
/// `respondFriendRequest` in production; injectable for widget tests).
/// [activeDismissers] lets the caller dismiss a stale dialog when Rust resolves
/// the same request id out of band.
Future<bool?> promptFriendRequest(
  BuildContext context, {
  required String requestId,
  required String responder,
  required String notice,
  required Future<void> Function(
    String requestId,
    String responder,
    bool accepted,
  )
  respond,
  Map<String, VoidCallback>? activeDismissers,
}) async {
  var registered = false;
  final accepted = await showDialog<bool>(
    context: context,
    builder: (ctx) {
      if (!registered) {
        registered = true;
        activeDismissers?[requestId] = () {
          if (ctx.mounted) Navigator.of(ctx).pop();
        };
      }
      return AlertDialog(
        key: const Key('friend-request-dialog'),
        title: const Text('Friend request'),
        content: Text(notice),
        actions: [
          TextButton(
            key: const Key('friend-request-decline'),
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Decline'),
          ),
          FilledButton(
            key: const Key('friend-request-accept'),
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Accept'),
          ),
        ],
      );
    },
  );
  activeDismissers?.remove(requestId);
  if (accepted != null) {
    await respond(requestId, responder, accepted);
  }
  return accepted;
}
