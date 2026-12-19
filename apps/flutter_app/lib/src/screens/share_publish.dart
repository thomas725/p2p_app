import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/api.dart' show MobileShare;
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareEntry, ShareManifest;
import 'package:p2p_app_flutter/src/util/ui_utils.dart';
import 'package:p2p_app_flutter/src/util/share_peers.dart'
    show connectedPeerDropdown, effectiveSharePeer;

/// Publish a revision back to the peer that owns a share.
///
/// The manifest loaded in the detail route is the cached base. Two submissions
/// share one peer picker and one Rust-bound callback:
///
/// - **deletion** — Rust builds the next revision from its canonical snapshot,
///   so Dart only collects paths to remove;
/// - **snapshot** — the cached manifest is sent verbatim with the previous
///   revision as its base, exactly like the TUI's `u` action.
///
/// The selected peer is just the destination: Rust checks its verified user id
/// against the share's ACL and rejects a stale `baseRevision` atomically. Both
/// work in the browser because neither needs a server-local filesystem path;
/// creating a new snapshot stays a native folder operation.
class SharePublishSection extends StatefulWidget {
  const SharePublishSection({
    super.key,
    required this.share,
    required this.manifest,
    required this.peerIds,
    required this.onReviseManifest,
    required this.onPublish,
    this.onCompleted,
    this.publishFailedNotice,
  });

  final MobileShare share;
  final ShareManifest? manifest;
  final List<String> peerIds;

  /// Rust-owned deletion policy: canonicalizes the paths, preserves the rest
  /// of the snapshot and bumps the revision. Errors abort the submission.
  final Future<ShareManifest> Function(
    String shareId,
    List<String> removedPaths,
  )
  onReviseManifest;

  final Future<void> Function(
    String peerId,
    BigInt baseRevision,
    ShareManifest manifest,
  )
  onPublish;

  /// Called after a successful submission so the detail page reloads the
  /// manifest and share row Rust received from the owner.
  final Future<void> Function()? onCompleted;

  /// Formats publish failures. Defaults to the shared Rust notice.
  final Future<String> Function({required String error})? publishFailedNotice;

  @override
  State<SharePublishSection> createState() => _SharePublishSectionState();
}

class _SharePublishSectionState extends State<SharePublishSection> {
  final Set<String> _removed = <String>{};
  String? _preferredPeerId;
  bool _busy = false;
  String? _error;
  String? _status;
  String _initialRevisionNotice =
      'The initial revision has no previous version to publish.';
  String _manifestRefreshRequiredNotice =
      'No manifest received yet. Refresh before publishing.';
  String _publishPeerRequiredNotice =
      'No connected peers. Publishing needs a peer.';
  String _staleManifestNotice = 'Manifest is stale. Refresh before publishing.';
  String _manifestEmptyNotice =
      'The manifest is empty; there is nothing to remove.';
  String _selectFilesHint = "Select files to remove from the owner's manifest:";

  @override
  void initState() {
    super.initState();
    _loadNotices();
  }

  Future<void> _loadNotices() async {
    final shareId = widget.share.shareId;
    final values = await Future.wait<String>([
      resolveNotice(
        nodeApi.shareInitialRevisionNoPreviousNotice,
        fallback: _initialRevisionNotice,
      ),
      resolveNotice(
        nodeApi.shareManifestRefreshRequiredNotice,
        fallback: _manifestRefreshRequiredNotice,
      ),
      resolveNotice(
        nodeApi.sharePublishPeerRequiredNotice,
        fallback: _publishPeerRequiredNotice,
      ),
      resolveNotice(
        () => nodeApi.shareManifestStaleForPublishNotice(shareId: shareId),
        fallback: _staleManifestNotice,
      ),
      resolveNotice(
        nodeApi.shareManifestEmptyNotice,
        fallback: _manifestEmptyNotice,
      ),
      resolveNotice(
        nodeApi.sharePublishSelectFilesHint,
        fallback: _selectFilesHint,
      ),
    ]);
    if (!mounted) return;
    setState(() {
      _initialRevisionNotice = values[0];
      _manifestRefreshRequiredNotice = values[1];
      _publishPeerRequiredNotice = values[2];
      _staleManifestNotice = values[3];
      _manifestEmptyNotice = values[4];
      _selectFilesHint = values[5];
    });
  }

  Future<void> _loadStaleManifestNotice() async {
    final message = await resolveNotice(
      () => nodeApi.shareManifestStaleForPublishNotice(
        shareId: widget.share.shareId,
      ),
      fallback: _staleManifestNotice,
    );
    if (!mounted) return;
    setState(() => _staleManifestNotice = message);
  }

  @override
  void didUpdateWidget(covariant SharePublishSection oldWidget) {
    super.didUpdateWidget(oldWidget);
    // A refreshed manifest is a new snapshot: its paths belong to a different
    // revision, so previous deletions must not leak into the next submission.
    if (oldWidget.manifest != widget.manifest) {
      setState(() {
        _removed.clear();
        _error = null;
      });
    }
    if (oldWidget.share.shareId != widget.share.shareId) {
      _staleManifestNotice =
          'Manifest is stale for ${widget.share.shareId}. Refresh before publishing.';
      _loadStaleManifestNotice();
    }
  }

  /// Editing a manifest whose cached revision is not the share row's revision
  /// would ask the owner to accept a write based on a snapshot we no longer
  /// have. Refreshing first is the only safe path.
  bool _matchesShare(ShareManifest manifest) =>
      manifest.shareId == widget.share.shareId &&
      manifest.revision == BigInt.from(widget.share.revision.toInt());

  void _toggle(String path, bool? selected) {
    setState(() {
      if (selected == true) {
        _removed.add(path);
      } else {
        _removed.remove(path);
      }
      _error = null;
    });
  }

  /// Shared busy/error/completion handling for both publish paths. The action
  /// returns the revision actually submitted so the status line names it.
  Future<void> _submit(
    Future<BigInt> Function() action, {
    required Future<String> Function(BigInt revision) successNotice,
  }) async {
    setState(() {
      _busy = true;
      _error = null;
      _status = null;
    });
    try {
      final revision = await action();
      final status = await resolveNotice(
        () => successNotice(revision),
        fallback:
            'Submitted revision ${revision.toInt()}; '
            'the owner may still reject it.',
      );
      if (!mounted) return;
      setState(() {
        _removed.clear();
        _status = status;
      });
      await widget.onCompleted?.call();
    } catch (e) {
      final formatter = widget.publishFailedNotice;
      final message = await resolveNotice(
        () => formatter != null
            ? formatter(error: e.toString())
            : nodeApi.sharePublishFailedNotice(error: e.toString()),
        fallback: 'Publish failed: $e',
      );
      if (!mounted) return;
      setState(() => _error = message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _publish() async {
    final base = widget.manifest;
    final peerId = await nodeApi.selectConnectedPeer(
      peerIds: widget.peerIds,
      preferred: _preferredPeerId,
    );
    if (base == null || peerId == null || _busy || !_matchesShare(base)) {
      return;
    }
    if (_removed.isEmpty) return;

    final deletionCount = _removed.length;
    await _submit(
      () async {
        final revised = await widget.onReviseManifest(
          base.shareId,
          _removed.toList(),
        );
        await widget.onPublish(peerId, base.revision, revised);
        return revised.revision;
      },
      successNotice: (_) => nodeApi.shareDeletionSubmittedNotice(
        count: deletionCount,
        peerId: peerId,
      ),
    );
  }

  /// Submit the cached snapshot unchanged. The receiving peer accepts only a
  /// write based on the immediately preceding revision, so Dart derives the
  /// base from Rust's stored manifest and never builds one itself.
  Future<void> _publishSnapshot() async {
    final base = widget.manifest;
    final peerId = await nodeApi.selectConnectedPeer(
      peerIds: widget.peerIds,
      preferred: _preferredPeerId,
    );
    if (base == null || peerId == null || _busy || !_matchesShare(base)) {
      return;
    }
    if (!_hasPreviousRevision(base)) return;

    await _submit(
      () async {
        await widget.onPublish(peerId, base.revision - BigInt.one, base);
        return base.revision;
      },
      successNotice: (revision) => nodeApi.shareSnapshotSubmittedNotice(
        revision: revision.toInt(),
        peerId: peerId,
      ),
    );
  }

  /// Revision `0` is the initial share row with no snapshot: there is no
  /// previous version to write against (the TUI rejects it the same way).
  /// Revision `1` publishes against base `0`.
  bool _hasPreviousRevision(ShareManifest manifest) =>
      manifest.revision > BigInt.zero;

  void _selectPeer(String? value) {
    if (value != null) setState(() => _preferredPeerId = value);
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final manifest = widget.manifest;
    final usable = manifest != null && _matchesShare(manifest);
    final peerId = effectiveSharePeer(widget.peerIds, _preferredPeerId);

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Publish revision',
              style: Theme.of(context).textTheme.titleSmall,
            ),
            const SizedBox(height: 12),
            if (manifest == null)
              Text(_manifestRefreshRequiredNotice)
            else if (!usable)
              Text(
                _staleManifestNotice,
                key: const Key('share-publish-stale'),
                style: TextStyle(color: cs.error),
              )
            else
              ..._manifestBody(manifest, peerId),
            if (_status != null)
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Text(
                  _status!,
                  key: const Key('share-publish-status'),
                  style: TextStyle(color: cs.primary),
                ),
              ),
            if (_error != null)
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Text(
                  _error!,
                  key: const Key('share-publish-error'),
                  style: TextStyle(color: cs.error),
                ),
              ),
          ],
        ),
      ),
    );
  }

  List<Widget> _manifestBody(ShareManifest manifest, String? peerId) {
    return [
      if (manifest.entries.isEmpty)
        Text(_manifestEmptyNotice)
      else ...[
        Text(_selectFilesHint),
        for (final entry in manifest.entries) _entryRow(entry),
      ],
      const SizedBox(height: 8),
      if (widget.peerIds.isEmpty)
        Text(_publishPeerRequiredNotice)
      else
        _peerDropdown(peerId),
      const SizedBox(height: 8),
      if (!_hasPreviousRevision(manifest)) Text(_initialRevisionNotice),
      _publishActions(manifest),
    ];
  }

  Widget _peerDropdown(String? peerId) {
    return connectedPeerDropdown(
      fieldKey: const Key('share-publish-peer'),
      value: peerId,
      peerIds: widget.peerIds,
      onChanged: _busy ? null : _selectPeer,
      label: 'Owner peer',
    );
  }

  Widget _publishActions(ShareManifest manifest) {
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      children: [
        FilledButton.tonalIcon(
          key: const Key('share-publish-submit'),
          icon: const Icon(Icons.publish),
          label: const Text('Publish deletion'),
          onPressed: _busy || _removed.isEmpty || widget.peerIds.isEmpty
              ? null
              : _publish,
        ),
        OutlinedButton.icon(
          key: const Key('share-publish-snapshot-submit'),
          icon: const Icon(Icons.cloud_upload_outlined),
          label: const Text('Publish snapshot'),
          onPressed:
              _busy || !_hasPreviousRevision(manifest) || widget.peerIds.isEmpty
              ? null
              : _publishSnapshot,
        ),
      ],
    );
  }

  Widget _entryRow(ShareEntry entry) => CheckboxListTile(
    key: Key('share-publish-delete-${entry.path}'),
    value: _removed.contains(entry.path),
    title: Text(entry.path),
    subtitle: Text(entry.sizeLabel),
    enabled: !_busy,
    onChanged: (selected) => _toggle(entry.path, selected),
  );
}
