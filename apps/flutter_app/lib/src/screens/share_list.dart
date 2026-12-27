import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/rust/api.dart' show MobileShare;
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart'
    show
        emptySharesHintNeutralFallback,
        noSharesYetFallback,
        nodeApi,
        shareLastEventLabelFallback,
        shareListMetaFallback;
import 'package:p2p_app_flutter/src/screens/nav_bar.dart';

export 'package:p2p_app_flutter/src/screens/share_detail.dart'
    show ShareDetailScreen;

/// List of this install's file shares. An empty private share can be created
/// here; binding a local folder and native folder snapshots stay on native
/// installs (see `docs/backlog.md`). Both transports can inspect shares,
/// discover and accept peer offers, re-advertise manifests and publish deletion
/// revisions.
class ShareList extends StatefulWidget {
  const ShareList({
    super.key,
    required this.shares,
    required this.onOpenShare,
    this.onCreateShare,
    this.notice,
    this.hasDiscoveredOffers = false,
  });

  final List<MobileShare> shares;
  final void Function(MobileShare) onOpenShare;

  /// Optional creation seam. Home supplies it on both transports; hiding the
  /// action when absent keeps read-only embeds honest.
  final Future<void> Function(String name)? onCreateShare;

  /// Rust-built line describing the most recent share event. Displayed
  /// verbatim so both frontends name offers, updates and rejections the same.
  final String? notice;

  /// Whether peers have offered shares. Used to pick the neutral empty-state
  /// hint (matches the TUI's discovered-offer branch).
  final bool hasDiscoveredOffers;

  @override
  State<ShareList> createState() => _ShareListState();
}

class _ShareListState extends State<ShareList> {
  late Future<List<String>> _emptyStateFuture;
  Future<String>? _lastEventFuture;
  String? _lastEventNotice;

  @override
  void initState() {
    super.initState();
    _emptyStateFuture = _loadEmptyState();
    _syncLastEventFuture();
  }

  @override
  void didUpdateWidget(covariant ShareList oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.hasDiscoveredOffers != widget.hasDiscoveredOffers) {
      _emptyStateFuture = _loadEmptyState();
    }
    if (oldWidget.notice != widget.notice) {
      _syncLastEventFuture();
    }
  }

  void _syncLastEventFuture() {
    final notice = widget.notice;
    if (notice == null || notice.isEmpty) {
      _lastEventNotice = null;
      _lastEventFuture = null;
      return;
    }
    if (_lastEventNotice == notice && _lastEventFuture != null) return;
    _lastEventNotice = notice;
    _lastEventFuture = nodeApi.shareLastEventLabel(notice: notice);
  }

  String _shareListMeta(MobileShare share) {
    try {
      return nodeApi.shareListMetaSync(
            kind: share.kind,
            revision: share.revision,
            hasLocalRoot: share.localRoot != null,
          ) ??
          shareListMetaFallback(
            kind: share.kind,
            revision: share.revision.toInt(),
            hasLocalRoot: share.localRoot != null,
          );
    } catch (_) {
      return shareListMetaFallback(
        kind: share.kind,
        revision: share.revision.toInt(),
        hasLocalRoot: share.localRoot != null,
      );
    }
  }

  Future<List<String>> _loadEmptyState() => Future.wait<String>([
    nodeApi.noSharesYetPlaceholder(),
    nodeApi.emptySharesHintNeutral(
      hasDiscoveredOffers: widget.hasDiscoveredOffers,
    ),
  ]);

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final notice = widget.notice;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Container(
          color: cs.primaryContainer,
          child: SafeArea(
            bottom: false,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
              child: Row(
                children: [
                  const Icon(Icons.folder_shared, size: 20),
                  const SizedBox(width: 8),
                  Text(
                    'Shares (${widget.shares.length})',
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      color: cs.onPrimaryContainer,
                    ),
                  ),
                  const Spacer(),
                  if (widget.onCreateShare != null)
                    IconButton(
                      key: const Key('shares-create'),
                      icon: const Icon(Icons.add),
                      tooltip: 'Create private share',
                      color: cs.onPrimaryContainer,
                      onPressed: _showCreateDialog,
                    ),
                ],
              ),
            ),
          ),
        ),
        if (notice != null && notice.isNotEmpty)
          Container(
            key: const Key('shares-last-event'),
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
            color: cs.surfaceContainerHighest,
            child: FutureBuilder<String>(
              future: _lastEventFuture,
              builder: (context, snapshot) => Text(
                snapshot.data ?? shareLastEventLabelFallback(notice),
                style: TextStyle(color: cs.onSurfaceVariant),
              ),
            ),
          ),
        Expanded(
          child: widget.shares.isEmpty
              ? Center(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        Icons.folder_shared_outlined,
                        size: 48,
                        color: Colors.grey[400],
                      ),
                      const SizedBox(height: 8),
                      FutureBuilder<List<String>>(
                        future: _emptyStateFuture,
                        builder: (context, snapshot) {
                          final title =
                              snapshot.data?[0] ?? noSharesYetFallback();
                          final hint =
                              snapshot.data?[1] ??
                              emptySharesHintNeutralFallback(
                                hasDiscoveredOffers: widget.hasDiscoveredOffers,
                              );
                          return Column(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Text(
                                title,
                                style: TextStyle(color: Colors.grey[600]),
                              ),
                              const SizedBox(height: 4),
                              Text(
                                hint,
                                textAlign: TextAlign.center,
                                style: TextStyle(color: Colors.grey[500]),
                              ),
                            ],
                          );
                        },
                      ),
                    ],
                  ),
                )
              : ListView.separated(
                  itemCount: widget.shares.length,
                  separatorBuilder: (_, _) => const Divider(height: 1),
                  itemBuilder: (context, i) {
                    final share = widget.shares[i];
                    return ListTile(
                      key: Key('share-row-${share.shareId}'),
                      leading: const CircleAvatar(
                        child: Icon(Icons.folder_shared),
                      ),
                      title: Text(share.name),
                      subtitle: Text(_shareListMeta(share)),
                      trailing: const Icon(Icons.chevron_right),
                      onTap: () => widget.onOpenShare(share),
                    );
                  },
                ),
        ),
      ],
    );
  }

  Future<void> _showCreateDialog() async {
    final create = widget.onCreateShare;
    if (create == null) return;
    await showDialog<bool>(
      context: context,
      builder: (_) => _CreateShareDialog(onSubmit: create),
    );
  }
}

/// Full-screen route hosting [ShareList], with the same bottom navigation as
/// the other detail routes so the user can jump back to any main tab.
///
/// Home passes [shareRows] so creation/deletion refreshes reach an already-open
/// route; [shares] stays the plain-list source for embeds and widget tests.
class ShareListScreen extends StatelessWidget {
  const ShareListScreen({
    super.key,
    required this.shares,
    required this.onOpenShare,
    this.onCreateShare,
    this.onDiscoverShares,
    this.shareRows,
    this.notice,
    this.discoveredOffersAvailable,
    this.onNavigate,
    this.currentTab = 4,
  });

  final List<MobileShare> shares;
  final void Function(MobileShare) onOpenShare;
  final Future<void> Function(String name)? onCreateShare;
  final void Function()? onDiscoverShares;

  /// Optional live list. Home's canonical `_refreshShares` updates it, so a
  /// share created or deleted from a pushed route is visible on return.
  final ValueListenable<List<MobileShare>>? shareRows;

  /// Rust-built "last event" line. Home updates it from the event envelope so
  /// an already-open route shows the same notice as the TUI Shares tab.
  final ValueListenable<String?>? notice;

  /// Whether at least one discovered offer is available (drives empty-state hint).
  final ValueListenable<bool>? discoveredOffersAvailable;

  final void Function(int)? onNavigate;
  final int currentTab;

  @override
  Widget build(BuildContext context) {
    final listens = <Listenable>[
      ?shareRows,
      ?notice,
      ?discoveredOffersAvailable,
    ];
    if (listens.isEmpty) return _buildScreen(context, shares, null, false);
    return ListenableBuilder(
      listenable: Listenable.merge(listens),
      builder: (context, _) => _buildScreen(
        context,
        shareRows?.value ?? shares,
        notice?.value,
        discoveredOffersAvailable?.value ?? false,
      ),
    );
  }

  Widget _buildScreen(
    BuildContext context,
    List<MobileShare> shares,
    String? notice,
    bool hasDiscoveredOffers,
  ) {
    return Scaffold(
      appBar: AppBar(
        title: Text('File shares (${shares.length})'),
        actions: [
          if (onDiscoverShares != null)
            IconButton(
              key: const Key('shares-discover'),
              icon: const Icon(Icons.search),
              tooltip: 'Discover peer shares',
              onPressed: onDiscoverShares,
            ),
        ],
      ),
      body: ShareList(
        shares: shares,
        onOpenShare: onOpenShare,
        onCreateShare: onCreateShare,
        notice: notice,
        hasDiscoveredOffers: hasDiscoveredOffers,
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

/// Detail route: share metadata, per-user grants and the files in the current
/// manifest. Loaders are injected (like `PeerInfoScreen`) so the page needs no
/// Rust library in widget tests; Home supplies the `NodeApi` calls in the app.
/// The grant editor, network actions and publish editor are optional: with no
/// callbacks the page stays read-only, and with them it uses the same facade
/// over both FRB and web transports. Folder binding/snapshot callbacks are
/// native-only — a browser cannot supply a path on the node's filesystem.
class _CreateShareDialog extends StatefulWidget {
  const _CreateShareDialog({required this.onSubmit});

  final Future<void> Function(String name) onSubmit;

  @override
  State<_CreateShareDialog> createState() => _CreateShareDialogState();
}

class _CreateShareDialogState extends State<_CreateShareDialog> {
  final _controller = TextEditingController();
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
    if (name.isEmpty || _submitting) return;
    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      await widget.onSubmit(name);
      if (mounted) Navigator.of(context).pop(true);
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.shareCreateFailedNotice(error: e.toString()),
        fallback: 'Could not create share: $e',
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
      title: const Text('Create private share'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          TextField(
            key: const Key('share-create-name'),
            controller: _controller,
            autofocus: true,
            onChanged: _clearError,
            decoration: const InputDecoration(
              labelText: 'Share name',
              hintText: 'Holiday photos',
            ),
            enabled: !_submitting,
            onSubmitted: (_) => _submit(),
          ),
          if (_error != null)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: Text(
                _error!,
                key: const Key('share-create-dialog-error'),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ),
        ],
      ),
      actions: [
        TextButton(
          key: const Key('share-create-cancel'),
          onPressed: _submitting ? null : () => Navigator.of(context).pop(),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('share-create-submit'),
          onPressed: _submitting ? null : _submit,
          child: _submitting
              ? const SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : const Text('Create'),
        ),
      ],
    );
  }
}

/// Confirms local share deletion. Rust deletes the share row, entries and
/// grants in one transaction; the bound folder and stored blobs are kept, and
/// peers that already accepted the share keep their own copy.
