part of 'settings.dart';

/// Owns the nickname dialog's controller and in-flight flag.
///
/// The controller must live until the dialog route is gone: disposing it as
/// soon as the `showDialog` future completes is too early, because the text
/// field is still rebuilding during the route's exit transition.
class _NicknameDialog extends StatefulWidget {
  const _NicknameDialog({
    required this.initialNickname,
    required this.getError,
    required this.save,
  });

  final String initialNickname;
  final String? Function() getError;
  final Future<void> Function(
    BuildContext ctx,
    TextEditingController ctrl,
    StateSetter setDialogState,
    bool Function() isSubmitting,
    void Function(bool) setSubmitting,
  )
  save;

  @override
  State<_NicknameDialog> createState() => _NicknameDialogState();
}

class _NicknameDialogState extends State<_NicknameDialog> {
  late final TextEditingController _ctrl = TextEditingController(
    text: widget.initialNickname,
  );
  bool _submitting = false;

  @override
  void dispose() {
    _ctrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return StatefulBuilder(
      builder: (ctx, setDialogState) {
        Future<void> save() =>
            widget.save(ctx, _ctrl, setDialogState, () => _submitting, (value) {
              if (ctx.mounted) setDialogState(() => _submitting = value);
            });
        return AlertDialog(
          title: const Text('Edit Nickname'),
          content: TextField(
            controller: _ctrl,
            autofocus: true,
            onSubmitted: (_) => save(),
            decoration: InputDecoration(
              hintText: 'Enter nickname',
              border: const OutlineInputBorder(),
              errorText: widget.getError(),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: _submitting ? null : () => save(),
              child: const Text('Save'),
            ),
          ],
        );
      },
    );
  }
}

/// Direct-invite address picker: one checkbox per Rust-proposed candidate plus
/// a free-text field for an address the user knows about.
///
/// It owns the manual-address controller and the selected set for the route's
/// lifetime. Rust still validates every address; this dialog only collects
/// the raw strings the user picked or typed.
class _DirectInviteCandidatesDialog extends StatefulWidget {
  const _DirectInviteCandidatesDialog({required this.candidates});

  final List<String> candidates;

  @override
  State<_DirectInviteCandidatesDialog> createState() =>
      _DirectInviteCandidatesDialogState();
}

class _DirectInviteCandidatesDialogState
    extends State<_DirectInviteCandidatesDialog> {
  late final Set<String> _selected = {...widget.candidates};
  final TextEditingController _manual = TextEditingController();

  @override
  void dispose() {
    _manual.dispose();
    super.dispose();
  }

  void _addManual() {
    final value = _manual.text.trim();
    if (value.isEmpty) return;
    setState(() {
      _selected.add(value);
      _manual.clear();
    });
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Generate direct invite'),
      content: SizedBox(
        width: 480,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text(
                'Select reachable addresses. The invite is signed, '
                'time-limited, and dials only; it does not add a contact or '
                'send a friend request.',
              ),
              const SizedBox(height: 12),
              if (widget.candidates.isEmpty)
                const Text(
                  'No reachable candidates detected. Add a public IP:port or '
                  'multiaddr.',
                ),
              for (final candidate in widget.candidates)
                CheckboxListTile(
                  dense: true,
                  contentPadding: EdgeInsets.zero,
                  value: _selected.contains(candidate),
                  title: Text(candidate, style: const TextStyle(fontSize: 12)),
                  onChanged: (checked) => setState(() {
                    if (checked ?? false) {
                      _selected.add(candidate);
                    } else {
                      _selected.remove(candidate);
                    }
                  }),
                ),
              const SizedBox(height: 8),
              TextField(
                key: const Key('direct-invite-manual-address'),
                controller: _manual,
                onSubmitted: (_) => _addManual(),
                decoration: const InputDecoration(
                  labelText: 'Add public IP:port or multiaddr',
                  hintText: '203.0.113.9:4001',
                  border: OutlineInputBorder(),
                ),
              ),
              const SizedBox(height: 8),
              Align(
                alignment: Alignment.centerLeft,
                child: OutlinedButton(
                  key: const Key('direct-invite-add-manual'),
                  onPressed: _addManual,
                  child: const Text('Add address'),
                ),
              ),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('direct-invite-generate-confirm'),
          onPressed: () => Navigator.pop(context, _selected.toList()),
          child: const Text('Generate'),
        ),
      ],
    );
  }
}
