import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart' show nodeApi;
import 'package:p2p_app_flutter/src/rust/api.dart' show MobileShare;
import 'package:p2p_app_flutter/src/util/ui_utils.dart';
import 'package:p2p_app_flutter/src/util/share_peers.dart'
    show connectedPeerDropdown, effectiveSharePeer, resolveConnectedPeerId;

/// Network actions for one share: ask a connected peer for the latest manifest
/// and re-advertise our copy of the offer to that peer.
///
/// Device IDs, not display names, are the protocol-level identity here; Home
/// supplies the currently connected peers. Both actions go through `NodeApi`,
/// so they behave identically on FRB and over the browser's JSON transport.
class ShareNetworkSection extends StatefulWidget {
  const ShareNetworkSection({
    super.key,
    required this.share,
    required this.peerIds,
    required this.onRequestManifest,
    required this.onReadvertise,
    this.onCompleted,
  });

  final MobileShare share;
  final List<String> peerIds;
  final Future<void> Function(String shareId, String peerId) onRequestManifest;
  final Future<void> Function(String shareId, String peerId) onReadvertise;

  /// Called after a successful action so the detail page can reload the
  /// manifest/grants Rust just persisted from the network.
  final Future<void> Function()? onCompleted;

  @override
  State<ShareNetworkSection> createState() => _ShareNetworkSectionState();
}

class _ShareNetworkSectionState extends State<ShareNetworkSection> {
  String? _preferredPeerId;
  bool _busy = false;
  String? _error;
  late final Future<String> _noPeersFuture = resolveNotice(
    () => nodeApi.shareNetworkNoPeersPlaceholder(),
    fallback: 'No connected peers. Network actions need a peer.',
  );

  Future<void> _perform(
    Future<void> Function(String peerId) action, {
    required Future<String> Function(String peerId) successNotice,
    required Future<String> Function(String error) failureNotice,
    required String fallbackSuccess,
    required String fallbackFailurePrefix,
  }) async {
    final peerId = await resolveConnectedPeerId(
      widget.peerIds,
      _preferredPeerId,
    );
    if (peerId == null || _busy) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await action(peerId);
      if (!mounted) return;
      final notice = await resolveNotice(
        () => successNotice(peerId),
        fallback: fallbackSuccess,
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
      await widget.onCompleted?.call();
    } catch (e) {
      if (!mounted) return;
      final notice = await resolveNotice(
        () => failureNotice(e.toString()),
        fallback: '$fallbackFailurePrefix: $e',
      );
      if (!mounted) return;
      setState(() => _error = notice);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _refreshManifest() => _perform(
    (peerId) => widget.onRequestManifest(widget.share.shareId, peerId),
    successNotice: (peerId) =>
        nodeApi.shareManifestRequestedNotice(peerId: peerId),
    failureNotice: (error) =>
        nodeApi.shareManifestRequestFailedNotice(error: error),
    fallbackSuccess: 'Manifest requested',
    fallbackFailurePrefix: 'Manifest refresh failed',
  );

  Future<void> _readvertise() => _perform(
    (peerId) => widget.onReadvertise(widget.share.shareId, peerId),
    successNotice: (peerId) => nodeApi.shareReadvertisedNotice(peerId: peerId),
    failureNotice: (error) =>
        nodeApi.shareReadvertiseFailedNotice(error: error),
    fallbackSuccess: 'Share re-advertised',
    fallbackFailurePrefix: 'Re-advertise failed',
  );

  void _selectPeer(String? value) {
    if (value != null) setState(() => _preferredPeerId = value);
  }

  Widget _actionRow() {
    return Row(
      children: [
        FilledButton.tonalIcon(
          key: const Key('share-network-refresh'),
          icon: const Icon(Icons.refresh),
          label: const Text('Refresh manifest'),
          onPressed: _busy ? null : _refreshManifest,
        ),
        const SizedBox(width: 8),
        FilledButton.tonalIcon(
          key: const Key('share-network-readvertise'),
          icon: const Icon(Icons.send),
          label: const Text('Re-advertise'),
          onPressed: _busy ? null : _readvertise,
        ),
      ],
    );
  }

  Widget _errorText(ColorScheme cs) {
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Text(
        _error!,
        key: const Key('share-network-error'),
        style: TextStyle(color: cs.error),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final peerId = effectiveSharePeer(widget.peerIds, _preferredPeerId);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Network', style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 12),
            if (widget.peerIds.isEmpty)
              FutureBuilder<String>(
                future: _noPeersFuture,
                builder: (context, snapshot) => Text(
                  snapshot.data ??
                      'No connected peers. Network actions need a peer.',
                ),
              )
            else ...[
              connectedPeerDropdown(
                fieldKey: const Key('share-network-peer'),
                value: peerId,
                peerIds: widget.peerIds,
                onChanged: _busy ? null : _selectPeer,
              ),
              const SizedBox(height: 8),
              _actionRow(),
            ],
            if (_error != null) _errorText(cs),
          ],
        ),
      ),
    );
  }
}
