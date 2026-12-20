part of 'peer_info.dart';

/// Modal dialog for setting a per-peer local nickname. Submitting calls
/// [onSave] (which persists through Rust and returns the refreshed record) and
/// pops with the nickname on success, or shows an error snackbar (and stays
/// open) on failure. Validation is Rust's (`setPeerLocalNickname` rejects
/// names the canonical rules disallow), so the rules live in one place.
class _NicknameDialog extends StatefulWidget {
  const _NicknameDialog({required this.initial, required this.onSave});
  final String initial;
  final Future<MobilePeerRecord?> Function(String nickname) onSave;

  @override
  State<_NicknameDialog> createState() => _NicknameDialogState();
}

class _NicknameDialogState extends State<_NicknameDialog> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.initial,
  );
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
    final name = _controller.text.trim();
    if (name.isEmpty || name == widget.initial) {
      Navigator.of(context).pop();
      return;
    }
    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      final refreshed = await widget.onSave(name);
      if (mounted) Navigator.of(context).pop((name, refreshed));
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _submitting = false;
        _error = 'Invalid nickname: $e';
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Set local nickname'),
      content: TextField(
        controller: _controller,
        autofocus: true,
        onChanged: _clearError,
        decoration: InputDecoration(
          labelText: 'Nickname',
          hintText: 'letters, digits and dashes',
          errorText: _error,
        ),
        onSubmitted: (_) => _submitting ? null : _submit(),
        enabled: !_submitting,
      ),
      actions: [
        TextButton(
          onPressed: _submitting ? null : () => Navigator.of(context).pop(),
          child: const Text('Cancel'),
        ),
        FilledButton(
          onPressed: _submitting ? null : _submit,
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
