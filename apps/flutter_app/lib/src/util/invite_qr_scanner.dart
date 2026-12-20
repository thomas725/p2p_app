// Camera QR scanning for direct invites, behind a seam like the attachment
// picker seams in attachments.dart (deliberately NOT @visibleForTesting:
// settings.dart in another library calls it). Tests substitute the override;
// production shows a mobile_scanner dialog and returns the first decoded
// QR payload (or null when cancelled / camera unavailable).

import 'package:flutter/material.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

typedef ScanInviteQr = Future<String?> Function(BuildContext context);

Future<String?> _scanInviteQrViaCamera(BuildContext context) =>
    showDialog<String>(
      context: context,
      builder: (_) => const _InviteQrScannerDialog(),
    );

/// Swap in tests / non-camera platforms; production default opens the camera.
ScanInviteQr scanInviteQrOverride = _scanInviteQrViaCamera;

Future<String?> scanInviteQr(BuildContext context) =>
    scanInviteQrOverride(context);

class _InviteQrScannerDialog extends StatefulWidget {
  const _InviteQrScannerDialog();

  @override
  State<_InviteQrScannerDialog> createState() => _InviteQrScannerDialogState();
}

class _InviteQrScannerDialogState extends State<_InviteQrScannerDialog> {
  String? _error;
  bool _done = false;

  void _onDetect(BarcodeCapture capture) {
    if (_done) return;
    final raw = capture.barcodes.isEmpty
        ? null
        : capture.barcodes.first.rawValue;
    if (raw != null && raw.isNotEmpty) {
      _done = true;
      Navigator.pop(context, raw);
    }
  }

  void _onDetectError(Object error, StackTrace _) {
    if (!mounted || _done) return;
    setState(() => _error = 'Camera unavailable: $error');
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Scan direct invite QR'),
      content: SizedBox(
        width: 280,
        height: 280,
        child: _error != null
            ? Center(child: Text(_error!, key: const Key('invite-qr-error')))
            : MobileScanner(onDetect: _onDetect, onDetectError: _onDetectError),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
      ],
    );
  }
}
