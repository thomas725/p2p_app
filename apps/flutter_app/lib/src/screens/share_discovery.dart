import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/rust/shares.dart' show ShareOffer;
import 'package:p2p_app_flutter/src/data/node_api.dart' show nodeApi;
import 'package:p2p_app_flutter/src/screens/nav_bar.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart' show resolveNotice;
import 'package:p2p_app_flutter/src/util/share_peers.dart'
    show connectedPeerDropdown, effectiveSharePeer;

/// One advertised share together with the connection peer that sent it. Peer
/// identity matters: the same share id from two peers is two separate offers,
/// and only the connection peer can serve its manifest.
typedef DiscoveredShare = ({String peerId, ShareOffer offer});

/// Ask a connected peer what it shares, then add an advertised share to this
/// install's local list. Adding is explicit: an offer is untrusted metadata,
/// and Rust's `accept_offer` creates a stub without granting access to ours.
class ShareDiscoverySection extends StatefulWidget {
  const ShareDiscoverySection({
    super.key,
    required this.peerIds,
    required this.offers,
    required this.onDiscover,
    required this.onAccept,
  });

  final List<String> peerIds;
  final ValueListenable<List<DiscoveredShare>> offers;
  final Future<void> Function(String peerId) onDiscover;
  final Future<void> Function(DiscoveredShare discovered) onAccept;

  @override
  State<ShareDiscoverySection> createState() => _ShareDiscoverySectionState();
}

class _ShareDiscoverySectionState extends State<ShareDiscoverySection> {
  String? _preferredPeerId;
  bool _busy = false;
  String? _error;
  late final Future<String> _noPeersFuture;
  late final Future<String> _noOffersFuture;

  @override
  void initState() {
    super.initState();
    _noPeersFuture = nodeApi.shareDiscoveryNoPeersPlaceholder();
    _noOffersFuture = nodeApi.shareDiscoveryNoOffersPlaceholder();
  }

  Future<void> _perform(
    Future<void> Function() action, {
    required Future<String> Function() successNotice,
    required Future<String> Function(String error) failureNotice,
    required String fallbackSuccess,
    required String fallbackFailurePrefix,
  }) async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await action();
      if (!mounted) return;
      final notice = await resolveNotice(
        successNotice,
        fallback: fallbackSuccess,
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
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

  Future<void> _discover() async {
    final peerId = await nodeApi.selectConnectedPeer(
      peerIds: widget.peerIds,
      preferred: _preferredPeerId,
    );
    if (peerId == null) return;
    await _perform(
      () => widget.onDiscover(peerId),
      successNotice: () =>
          nodeApi.shareDiscoveryRequestedNotice(peerId: peerId),
      failureNotice: (error) =>
          nodeApi.shareDiscoveryRequestFailedNotice(error: error),
      fallbackSuccess: 'Share discovery requested',
      fallbackFailurePrefix: 'Discovery failed',
    );
  }

  Future<void> _accept(DiscoveredShare discovered) => _perform(
    () => widget.onAccept(discovered),
    successNotice: () => nodeApi.shareDiscoveredAddedNotice(
      name: discovered.offer.name,
      peerId: discovered.peerId,
    ),
    failureNotice: (error) =>
        nodeApi.shareDiscoveredAddFailedNotice(error: error),
    fallbackSuccess: 'Added ${discovered.offer.name}',
    fallbackFailurePrefix: 'Add share failed',
  );

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final peerId = effectiveSharePeer(widget.peerIds, _preferredPeerId);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _peerPickerCard(peerId),
        if (_error != null)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
            child: Text(
              _error!,
              key: const Key('share-discovery-error'),
              style: TextStyle(color: cs.error),
            ),
          ),
        Expanded(child: _offersList()),
      ],
    );
  }

  Widget _peerPickerCard(String? peerId) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Ask a connected peer',
              style: Theme.of(context).textTheme.titleSmall,
            ),
            const SizedBox(height: 12),
            if (widget.peerIds.isEmpty)
              FutureBuilder<String>(
                future: _noPeersFuture,
                builder: (context, snapshot) => Text(
                  snapshot.data ??
                      'No connected peers. Discovery needs a peer.',
                ),
              )
            else ...[
              connectedPeerDropdown(
                fieldKey: const Key('share-discovery-peer'),
                value: peerId,
                peerIds: widget.peerIds,
                onChanged: _busy ? null : _selectPeer,
              ),
              const SizedBox(height: 8),
              FilledButton.tonalIcon(
                key: const Key('share-discovery-search'),
                icon: const Icon(Icons.search),
                label: const Text('Search shares'),
                onPressed: _busy ? null : _discover,
              ),
            ],
          ],
        ),
      ),
    );
  }

  void _selectPeer(String? value) {
    if (value != null) setState(() => _preferredPeerId = value);
  }

  Widget _offersList() {
    return ValueListenableBuilder<List<DiscoveredShare>>(
      valueListenable: widget.offers,
      builder: (context, offers, _) {
        if (offers.isEmpty) {
          return Center(
            child: FutureBuilder<String>(
              future: _noOffersFuture,
              builder: (context, snapshot) => Text(
                snapshot.data ??
                    'No offers received yet. Search a peer to see its shares.',
              ),
            ),
          );
        }
        return ListView.separated(
          itemCount: offers.length,
          separatorBuilder: (_, _) => const Divider(height: 1),
          itemBuilder: (context, i) => _offerTile(offers[i]),
        );
      },
    );
  }

  Widget _offerTile(DiscoveredShare discovered) {
    final offer = discovered.offer;
    final key = '${discovered.peerId}-${offer.shareId}';
    return ListTile(
      key: Key('discovered-share-$key'),
      title: Text(offer.name),
      subtitle: Text(_offerSubtitle(discovered)),
      isThreeLine: true,
      trailing: FilledButton.tonal(
        key: Key('discovered-accept-$key'),
        onPressed: _busy ? null : () => _accept(discovered),
        child: const Text('Add'),
      ),
    );
  }

  static String _offerSubtitle(DiscoveredShare discovered) {
    final offer = discovered.offer;
    final owner = offer.ownerUserId ?? 'unknown';
    return 'id ${offer.shareId} · ${offer.kind} · rev '
        '${offer.revision} · from ${discovered.peerId}\n'
        'owner $owner (unverified)';
  }
}

/// Full-screen discovery route launched from the share list's app bar. The
/// offer list is a notifier owned by Home, so events arriving while the route
/// is open appear without needing to rebuild the route from scratch.
class ShareDiscoveryScreen extends StatelessWidget {
  const ShareDiscoveryScreen({
    super.key,
    required this.peerIds,
    required this.offers,
    required this.onDiscover,
    required this.onAccept,
    this.onNavigate,
    this.currentTab = 4,
  });

  final List<String> peerIds;
  final ValueListenable<List<DiscoveredShare>> offers;
  final Future<void> Function(String peerId) onDiscover;
  final Future<void> Function(DiscoveredShare discovered) onAccept;
  final void Function(int)? onNavigate;
  final int currentTab;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Discover shares')),
      body: Padding(
        padding: const EdgeInsets.all(12),
        child: ShareDiscoverySection(
          peerIds: peerIds,
          offers: offers,
          onDiscover: onDiscover,
          onAccept: onAccept,
        ),
      ),
      bottomNavigationBar: onNavigate == null
          ? null
          : MainTabNavBar(
              currentIndex: currentTab,
              onSelect: (i) {
                Navigator.pop(context);
                onNavigate!(i);
              },
            ),
    );
  }
}
