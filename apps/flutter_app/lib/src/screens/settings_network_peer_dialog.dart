part of 'settings.dart';

/// Result of [_NetworkPeerDialog]: the chosen kind + raw multiaddr text.
class _NewNetworkPeer {
  const _NewNetworkPeer(this.kind, this.multiaddr);

  final String kind;
  final String multiaddr;
}

/// Add-a-network-peer dialog: kind selector (bootstrap/relay) + multiaddr.
///
/// Validation happens in Rust ([NodeApi.addNetworkPeer]) exactly like the TUI
/// path, so the dialog only checks that the field is non-empty; a validation
/// error comes back to the Settings page as a SnackBar.
class _NetworkPeerDialog extends StatefulWidget {
  const _NetworkPeerDialog({
    this.initialKind = 'bootstrap',
    this.initialAddress = '',
    this.errorText,
  });

  final String initialKind;
  final String initialAddress;
  final String? errorText;

  @override
  State<_NetworkPeerDialog> createState() => _NetworkPeerDialogState();
}

class _NetworkPeerDialogState extends State<_NetworkPeerDialog> {
  late String _kind = widget.initialKind;
  late final TextEditingController _addr = TextEditingController(
    text: widget.initialAddress,
  );
  String? _error;

  @override
  void initState() {
    super.initState();
    _error = widget.errorText;
  }

  @override
  void dispose() {
    _addr.dispose();
    super.dispose();
  }

  void _clearError(String _) {
    if (_error == null) return;
    setState(() => _error = null);
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Add network peer'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          DropdownButtonFormField<String>(
            key: const Key('network-peer-kind'),
            initialValue: _kind,
            decoration: const InputDecoration(labelText: 'Kind'),
            items: const [
              DropdownMenuItem(value: 'bootstrap', child: Text('Bootstrap')),
              DropdownMenuItem(value: 'relay', child: Text('Relay')),
            ],
            onChanged: (value) {
              if (value != null) setState(() => _kind = value);
            },
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('network-peer-multiaddr'),
            controller: _addr,
            autofocus: true,
            onChanged: _clearError,
            decoration: InputDecoration(
              labelText: 'Multiaddr',
              errorText: _error,
              hintText: _kind == 'relay'
                  ? '/ip4/…/tcp/4001/p2p/<peer-id>'
                  : '/ip4/…/tcp/4001',
            ),
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('network-peer-save'),
          onPressed: () {
            final addr = _addr.text.trim();
            if (addr.isEmpty) return;
            Navigator.pop(context, _NewNetworkPeer(_kind, addr));
          },
          child: const Text('Add'),
        ),
      ],
    );
  }
}

/// A single accent swatch in the Settings palette picker. The colour comes
/// from Rust's canonical ARGB value; Dart only renders it.
class _AccentSwatch extends StatelessWidget {
  const _AccentSwatch({
    required this.swatch,
    required this.selected,
    required this.onTap,
  });

  final AccentOption swatch;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      selected: selected,
      label: 'Accent ${swatch.name}',
      child: GestureDetector(
        key: Key('accent-${swatch.name}'),
        onTap: onTap,
        child: Container(
          width: 36,
          height: 36,
          decoration: BoxDecoration(
            color: Color(swatch.argb),
            shape: BoxShape.circle,
            border: selected
                ? Border.all(
                    color: Theme.of(context).colorScheme.onSurface,
                    width: 3,
                  )
                : null,
          ),
        ),
      ),
    );
  }
}
