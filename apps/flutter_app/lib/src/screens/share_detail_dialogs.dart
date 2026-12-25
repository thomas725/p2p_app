part of 'share_detail.dart';

/// Creates an empty private share. Rust validates the name and resolves the
/// local owner through the same facade the TUI uses; this dialog only collects
/// the name and shows the error Rust returns. No local root is supplied here:
/// binding a folder is a separate native-only action, so both transports
/// create the same rootless share.

class _DeleteShareDialog extends StatefulWidget {
  const _DeleteShareDialog({required this.shareName, required this.onSubmit});

  final String shareName;
  final Future<void> Function() onSubmit;

  @override
  State<_DeleteShareDialog> createState() => _DeleteShareDialogState();
}

class _DeleteShareDialogState extends State<_DeleteShareDialog> {
  bool _submitting = false;
  String? _error;
  String? _title;
  String? _body;
  String? _cancelLabel;
  String? _confirmLabel;

  @override
  void initState() {
    super.initState();
    unawaited(_loadLabels());
  }

  Future<void> _loadLabels() async {
    try {
      final title = await nodeApi.shareDeleteConfirmTitle(
        name: widget.shareName,
      );
      final body = await nodeApi.shareDeleteConfirmBody();
      final cancel = await nodeApi.deleteMessageCancelButton();
      final confirm = await nodeApi.deleteMessageConfirmButton();
      if (!mounted) return;
      setState(() {
        _title = title;
        _body = body;
        _cancelLabel = cancel;
        _confirmLabel = confirm;
      });
    } catch (_) {
      // Keep fallbacks.
    }
  }

  Future<void> _submit() async {
    if (_submitting) return;
    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      await widget.onSubmit();
      if (mounted) Navigator.of(context).pop(true);
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.shareDeleteFailedNotice(error: e.toString()),
        fallback: 'Could not delete share: $e',
      );
      if (!mounted) return;
      setState(() {
        _submitting = false;
        _error = message;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final title = _title ?? 'Delete share "${widget.shareName}"?';
    final body =
        _body ??
        'This removes the share, its entries and grants from this device. Files in the bound folder and stored blobs are kept; peers that already accepted the share keep their copy.';
    final cancelLabel = _cancelLabel ?? 'Cancel';
    final confirmLabel = _confirmLabel ?? 'Delete';
    return AlertDialog(
      title: Text(title),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(body),
          if (_error != null)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: Text(
                _error!,
                key: const Key('share-delete-dialog-error'),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ),
        ],
      ),
      actions: [
        TextButton(
          key: const Key('share-delete-cancel'),
          onPressed: _submitting
              ? null
              : () => Navigator.of(context).pop(false),
          child: Text(cancelLabel),
        ),
        FilledButton(
          key: const Key('share-delete-submit'),
          onPressed: _submitting ? null : _submit,
          child: _submitting
              ? const SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : Text(confirmLabel),
        ),
      ],
    );
  }
}

/// Adds one grant to a private share. The user ID must be a verified account
/// ID known to Rust; only the canonical `readonly`/`readwrite` modes are
/// offered because `parse_share_mode` rejects anything else.
class _AddGrantDialog extends StatefulWidget {
  const _AddGrantDialog({required this.onSubmit});

  final Future<void> Function(String userId, String mode) onSubmit;

  @override
  State<_AddGrantDialog> createState() => _AddGrantDialogState();
}

class _AddGrantDialogState extends State<_AddGrantDialog> {
  final _controller = TextEditingController();
  String _mode = 'readonly';
  bool _submitting = false;
  String? _error;

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _clearError(String _) {
    if (_error == null) return;
    setState(() => _error = null);
  }

  Future<void> _submit() async {
    final userId = _controller.text.trim();
    if (userId.isEmpty || _submitting) return;
    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      await widget.onSubmit(userId, _mode);
      if (mounted) Navigator.of(context).pop(true);
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.shareGrantSetFailedNotice(error: e.toString()),
        fallback: 'Could not set grant: $e',
      );
      if (!mounted) return;
      setState(() {
        _submitting = false;
        _error = message;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Add share grant'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          TextField(
            key: const Key('share-grant-user-id'),
            controller: _controller,
            autofocus: true,
            onChanged: _clearError,
            decoration: const InputDecoration(
              labelText: 'Verified user ID',
              hintText: 'user-…',
            ),
            enabled: !_submitting,
            onSubmitted: (_) => _submit(),
          ),
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            key: const Key('share-grant-mode'),
            initialValue: _mode,
            decoration: const InputDecoration(labelText: 'Access'),
            items: [
              DropdownMenuItem(
                value: 'readonly',
                child: Text(shareModeLabelFallback('readonly')),
              ),
              DropdownMenuItem(
                value: 'readwrite',
                child: Text(shareModeLabelFallback('readwrite')),
              ),
            ],
            onChanged: _submitting
                ? null
                : (mode) {
                    if (mode != null) setState(() => _mode = mode);
                  },
          ),
          if (_error != null)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: Text(
                _error!,
                key: const Key('share-grant-dialog-error'),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ),
        ],
      ),
      actions: [
        TextButton(
          key: const Key('share-grant-cancel'),
          onPressed: _submitting ? null : () => Navigator.of(context).pop(),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('share-grant-submit'),
          onPressed: _submitting ? null : _submit,
          child: _submitting
              ? const SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : const Text('Add grant'),
        ),
      ],
    );
  }
}
