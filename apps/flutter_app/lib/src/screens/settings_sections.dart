part of 'settings.dart';

/// Settings sections extracted from `_SettingsState`.
extension _SettingsSections on _SettingsState {
  List<Widget> _discoverySection(BuildContext context) {
    return [
      const SizedBox(height: 8),
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'DHT / discovery mode',
                style: Theme.of(context).textTheme.titleSmall,
              ),
              const SizedBox(height: 8),
              SegmentedButton<String>(
                key: const Key('dht-mode-selector'),
                segments: const [
                  ButtonSegment(
                    value: 'off',
                    label: Text('Off'),
                    tooltip:
                        'LAN/manual only. No public DHT/bootstrap traffic. Use when you only connect on local networks or by direct address.',
                  ),
                  ButtonSegment(
                    value: 'public',
                    label: Text('Public'),
                    tooltip:
                        'Join the public IPFS DHT for peer-ID lookup over the internet (and AutoNAT probe servers). Uses more connections/bandwidth.',
                  ),
                  ButtonSegment(
                    value: 'private',
                    label: Text('Private'),
                    tooltip:
                        'Reserved for a private DHT swarm. Currently behaves like limited discovery; public IPFS bootstrap is not used.',
                  ),
                ],
                selected: {_dhtMode},
                onSelectionChanged: (selection) => _setDhtMode(selection.first),
              ),
              const SizedBox(height: 8),
              Text(
                _dhtModeSubtitle(),
                style: Theme.of(context).textTheme.bodySmall,
              ),
              if (_dhtMode == 'public') ...[
                const SizedBox(height: 8),
                SwitchListTile(
                  key: const Key('public-dht-any-address-toggle'),
                  title: const Text('Publish any available address'),
                  subtitle: const Text(
                    'Let Rust choose from live listen/external addresses. '
                    'Turn off to publish only the IPs listed below.',
                  ),
                  value: _publicDhtAnyAddress,
                  onChanged: (value) =>
                      _savePublicDhtAddresses(anyAvailable: value),
                ),
                if (!_publicDhtAnyAddress) ..._publicDhtAddressFields(),
              ],
            ],
          ),
        ),
      ),
    ];
  }

  String _dhtModeSubtitle() {
    switch (_dhtMode) {
      case 'off':
        return 'Off: disable DHT, relays and internet bootstrap. mDNS and direct dials still work. Applies immediately when the node is running.';
      case 'private':
        return 'Private: reserved for a private DHT swarm (custom announcements). Public IPFS bootstrap is not used. Applies immediately when the node is running.';
      case 'public':
      default:
        return 'Public: join the public IPFS DHT for peer routing so friends can find this peer by ID. Applies immediately when the node is running.';
    }
  }

  List<Widget> _publicDhtAddressFields() {
    final candidates = _candidatePublicDhtIps();
    return [
      TextField(
        key: const Key('public-dht-addresses-field'),
        controller: _publicDhtAddressController,
        decoration: const InputDecoration(
          labelText: 'Published IP addresses',
          hintText: '203.0.113.7, 2001:db8::1',
          helperText:
              'Comma-separated IP addresses; empty means '
              'any available. Applies on the next node start.',
        ),
      ),
      if (candidates.isNotEmpty) ...[
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          children: [
            for (final ip in candidates)
              ActionChip(
                key: Key('public-dht-address-$ip'),
                label: Text(ip),
                onPressed: () => _addPublicDhtIp(ip),
              ),
          ],
        ),
      ],
      const SizedBox(height: 8),
      Align(
        alignment: Alignment.centerLeft,
        child: FilledButton(
          key: const Key('public-dht-addresses-save'),
          onPressed: () => _savePublicDhtAddresses(anyAvailable: false),
          child: const Text('Save address selection'),
        ),
      ),
    ];
  }

  Widget _networkPeerRow(NetworkPeer peer) {
    return Row(
      key: ValueKey('network-peer-${peer.id}'),
      children: [
        Chip(label: Text(peer.kind)),
        const SizedBox(width: 8),
        Expanded(
          child: Text(
            peer.multiaddr,
            style: Theme.of(context).textTheme.bodySmall,
          ),
        ),
        IconButton(
          key: Key('network-peer-remove-${peer.id}'),
          tooltip: 'Remove',
          onPressed: () => _removeNetworkPeer(peer),
          icon: const Icon(Icons.delete_outline, size: 18),
        ),
      ],
    );
  }

  List<Widget> _appearanceSection(BuildContext context) {
    return [
      const SizedBox(height: 16),
      // Theme: dark/light + accent (US-025/US-026). Palette lives in Rust.
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Theme', style: Theme.of(context).textTheme.titleSmall),
              SwitchListTile(
                key: const Key('theme-dark-toggle'),
                title: const Text('Dark theme'),
                value: _theme.dark,
                onChanged: (v) =>
                    _applyTheme(dark: v, accentName: _theme.accentName),
              ),
              const SizedBox(height: 8),
              Text(
                'Accent color',
                style: Theme.of(context).textTheme.bodySmall,
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                children: [
                  for (final swatch in _theme.accents)
                    _AccentSwatch(
                      swatch: swatch,
                      selected: swatch.name == _theme.accentName,
                      onTap: () => _applyTheme(
                        dark: _theme.dark,
                        accentName: swatch.name,
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
      const SizedBox(height: 16),
      // Notification channels (US-027/US-028). Policy + text are Rust-owned;
      // these switches only persist the two delivery flags.
      Card(
        child: Column(
          children: [
            SwitchListTile(
              key: const Key('notification-sound-toggle'),
              title: const Text('Notification sound'),
              subtitle: const Text('Play a short sound for new messages.'),
              value: _notifications.sound,
              onChanged: (v) =>
                  _setNotifications(sound: v, desktop: _notifications.desktop),
            ),
            SwitchListTile(
              key: const Key('notification-desktop-toggle'),
              title: const Text('System notifications'),
              subtitle: const Text(
                'Show a system notification for messages in other chats. '
                'Needs a one-time permission on web/Android.',
              ),
              value: _notifications.desktop,
              onChanged: (v) =>
                  _setNotifications(sound: _notifications.sound, desktop: v),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
              child: Align(
                alignment: Alignment.centerLeft,
                child: OutlinedButton.icon(
                  key: const Key('notification-test-button'),
                  icon: const Icon(Icons.notifications_active_outlined),
                  label: const Text('Send test notification'),
                  onPressed: () async {
                    final messenger = ScaffoldMessenger.maybeOf(context);
                    if (!_notifications.sound && !_notifications.desktop) {
                      messenger?.showSnackBar(
                        const SnackBar(
                          content: Text(
                            'Enable sound or system notifications first.',
                          ),
                        ),
                      );
                      return;
                    }
                    try {
                      if (_notifications.desktop) {
                        await requestNotificationPermission();
                      }
                      await sendTestNotification(
                        sound: _notifications.sound,
                        desktop: _notifications.desktop,
                      );
                      messenger?.showSnackBar(
                        const SnackBar(
                          content: Text('Test notification sent.'),
                        ),
                      );
                    } catch (e) {
                      messenger?.showSnackBar(
                        SnackBar(content: Text('Test notification failed: $e')),
                      );
                    }
                  },
                ),
              ),
            ),
          ],
        ),
      ),
    ];
  }

  Widget _encryptionModeCard(BuildContext context) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Database encryption (web server)',
              style: Theme.of(context).textTheme.titleSmall,
            ),
            const SizedBox(height: 8),
            DropdownButtonFormField<String>(
              key: const Key('db-encryption-mode'),
              initialValue: _encryptionMode,
              decoration: const InputDecoration(labelText: 'Mode'),
              items: const [
                DropdownMenuItem(
                  value: 'identityDerived',
                  child: Text('Identity-derived (default)'),
                ),
                DropdownMenuItem(
                  value: 'passphrase',
                  child: Text('Passphrase'),
                ),
                DropdownMenuItem(
                  value: 'osKeychain',
                  child: Text('OS keychain'),
                ),
                DropdownMenuItem(
                  value: 'plainText',
                  child: Text('Plain text (debugging)'),
                ),
              ],
              onChanged: _encryptionBusy
                  ? null
                  : (v) {
                      if (v != null) _setEncryptionMode(v);
                    },
            ),
            if (_encryptionBusy)
              const Padding(
                padding: EdgeInsets.only(top: 8),
                child: LinearProgressIndicator(),
              ),
          ],
        ),
      ),
    );
  }

  List<Widget> _networkPeersSection(BuildContext context) {
    return [
      const SizedBox(height: 16),
      // Persisted bootstrap/relay configuration (US-050 follow-up 1)
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Text(
                    'Network peers',
                    style: Theme.of(context).textTheme.titleSmall,
                  ),
                  const Spacer(),
                  IconButton(
                    key: const Key('network-peers-add'),
                    tooltip: 'Add a bootstrap or relay multiaddr',
                    onPressed: _addNetworkPeer,
                    icon: const Icon(Icons.add),
                  ),
                ],
              ),
              const Text(
                'Bootstrap and relay multiaddrs. Changes apply on the next '
                'node start.',
                style: TextStyle(color: Colors.grey),
              ),
              const SizedBox(height: 8),
              ..._networkPeersContent(context),
            ],
          ),
        ),
      ),
    ];
  }

  List<Widget> _networkPeersContent(BuildContext context) {
    final error = _networkPeersError;
    if (error != null) {
      return [
        Text(
          error,
          key: const Key('network-peers-error'),
          style: TextStyle(color: Theme.of(context).colorScheme.error),
        ),
      ];
    }
    final peers = _networkPeers;
    if (peers == null) {
      return const [Text('Loading…', style: TextStyle(color: Colors.grey))];
    }
    if (peers.isEmpty) {
      return const [
        Text(
          'None configured (LAN discovery only)',
          key: Key('network-peers-empty'),
          style: TextStyle(color: Colors.grey),
        ),
      ];
    }
    return [for (final peer in peers) _networkPeerRow(peer)];
  }

  Widget _emptyDash() {
    return const Padding(
      padding: EdgeInsets.only(top: 4),
      child: Text('—', style: TextStyle(color: Colors.grey)),
    );
  }

  List<Widget> _labeledAddresses(String label, List<String> addresses) {
    return [
      Text(label, style: Theme.of(context).textTheme.labelSmall),
      const SizedBox(height: 4),
      ..._addressList(addresses),
    ];
  }

  List<Widget> _addressList(List<String> addresses) {
    if (addresses.isEmpty) return [_emptyDash()];
    return [
      for (final address in addresses)
        Padding(
          padding: const EdgeInsets.only(top: 4),
          child: SelectableText(address),
        ),
    ];
  }
}
