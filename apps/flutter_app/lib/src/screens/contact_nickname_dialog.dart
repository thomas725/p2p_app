part of 'contact_list.dart';

/// Modal editor for the owner-side nickname override of a user contact.
///
/// Validation and display-name resolution stay in Rust: this dialog only
/// collects trimmed text (empty means clear), calls [onSave], and surfaces a
/// rejection inline without closing the dialog so the text can be corrected.
class _ContactNicknameDialog extends StatefulWidget {
  const _ContactNicknameDialog({required this.onSave});

  /// Called with the trimmed nickname, or `null` for a clear request (either
  /// the Clear action or an empty Save). Throws when Rust rejects the write.
  final Future<void> Function(String? nickname) onSave;

  @override
  State<_ContactNicknameDialog> createState() => _ContactNicknameDialogState();
}

class _ContactNicknameDialogState extends State<_ContactNicknameDialog> {
  final TextEditingController _controller = TextEditingController();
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

  Future<void> _submit(String? nickname) async {
    if (_submitting) return;
    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      await widget.onSave(nickname);
      if (mounted) Navigator.of(context).pop(true);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _submitting = false;
        _error = 'Invalid nickname: $e';
      });
    }
  }

  void _submitFromField() {
    final text = _controller.text.trim();
    unawaited(_submit(text.isEmpty ? null : text));
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Set contact nickname'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(
            'Name shown for this contact on your device. Leave the field empty '
            'to use the default name.',
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('contact-nickname-field'),
            controller: _controller,
            autofocus: true,
            enabled: !_submitting,
            onChanged: _clearError,
            decoration: InputDecoration(
              labelText: 'Nickname',
              hintText: 'letters, digits and dashes',
              errorText: _error,
            ),
            onSubmitted: (_) {
              if (!_submitting) _submitFromField();
            },
          ),
        ],
      ),
      actions: [
        TextButton(
          key: const Key('contact-nickname-cancel'),
          onPressed: _submitting
              ? null
              : () => Navigator.of(context).pop(false),
          child: const Text('Cancel'),
        ),
        TextButton(
          key: const Key('contact-nickname-clear'),
          onPressed: _submitting ? null : () => _submit(null),
          child: const Text('Clear'),
        ),
        FilledButton(
          key: const Key('contact-nickname-save'),
          onPressed: _submitting ? null : _submitFromField,
          child: _submitting
              ? const SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : const Text('Save'),
        ),
      ],
    );
  }
}
