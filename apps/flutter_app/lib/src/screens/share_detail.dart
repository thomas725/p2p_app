import 'dart:async' show unawaited;

import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/rust/api.dart'
    show MobileShare, MobileShareGrant;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart'
    show MobileAttachment;
import 'package:p2p_app_flutter/src/rust/shares.dart'
    show ShareEntry, ShareManifest;
import 'package:p2p_app_flutter/src/data/node_api.dart' show nodeApi;
import 'package:p2p_app_flutter/src/screens/nav_bar.dart';
import 'package:p2p_app_flutter/src/screens/share_network.dart';
import 'package:p2p_app_flutter/src/screens/share_publish.dart';
import 'package:p2p_app_flutter/src/util/attachments.dart'
    show pickFileOverride;
import 'package:p2p_app_flutter/src/util/share_folders.dart'
    show PickDirectoryOverride, PickFilesOverride;
import 'package:p2p_app_flutter/src/util/ui_utils.dart';
import 'package:p2p_app_flutter/src/util/share_peers.dart'
    show connectedPeerDropdown;

class ShareDetailScreen extends StatefulWidget {
  const ShareDetailScreen({
    super.key,
    required this.share,
    required this.loadManifest,
    required this.loadGrants,
    this.ownUserId,
    this.onSetVisibility,
    this.onSetGrant,
    this.onRemoveGrant,
    this.onDeleteShare,
    this.onBindShare,
    this.onSnapshotShare,
    this.onAddFiles,
    this.onUploadFile,
    this.pickDirectory,
    this.pickFiles,
    this.shareRows,
    this.notice,
    this.peerIds = const [],
    this.onRequestManifest,
    this.onReadvertise,
    this.onReviseManifest,
    this.onRenameManifest,
    this.onPublish,
    this.onNavigate,
    this.currentTab = 4,
  });

  final MobileShare share;
  final Future<ShareManifest?> Function(String shareId) loadManifest;
  final Future<List<MobileShareGrant>> Function(String shareId) loadGrants;

  /// This install's user id, used only to decide whether the local visibility
  /// controls apply. Rust repeats the ownership check before every write.
  final String? ownUserId;

  /// Optional visibility editor seam. Home supplies it so both transports use
  /// the same Rust-owned `private`/`public` + `publicWrite` setter.
  final Future<MobileShare> Function(
    String shareId,
    String kind,
    bool publicWrite,
  )?
  onSetVisibility;

  /// Optional permission editor seams. When omitted the page stays purely
  /// read-only (widget tests and transports that cannot edit a share).
  final Future<void> Function(String shareId, String userId, String mode)?
  onSetGrant;
  final Future<void> Function(String shareId, String userId)? onRemoveGrant;

  /// Optional local-delete seam. Rust removes the share row, entries and grants
  /// in one transaction but leaves the bound folder and blobs untouched, so the
  /// confirmation text says so. Hidden when absent (read-only embeds/tests).
  final Future<void> Function(String shareId)? onDeleteShare;

  /// Native folder seams. Home supplies both only on in-process transports:
  /// Rust canonicalises the chosen root and snapshots its files into the next
  /// manifest revision, while a browser cannot pass a server-local path. Each
  /// callback returns the refreshed share so the detail view shows the new root
  /// or revision immediately.
  final Future<MobileShare> Function(String shareId, String? root)? onBindShare;
  final Future<MobileShare> Function(String shareId, String root)?
  onSnapshotShare;
  final Future<ShareManifest> Function(
    String shareId,
    List<String> paths, {
    bool allowSymlinks,
  })?
  onAddFiles;

  /// Web-only: upload a single file and attach it to the share.
  final Future<ShareManifest> Function(
    String shareId,
    MobileAttachment attachment,
  )?
  onUploadFile;

  /// Directory picker used by [onBindShare]. Kept separate from the bind
  /// callback so widget tests can drive the flow without a platform channel.
  final PickDirectoryOverride? pickDirectory;
  final PickFilesOverride? pickFiles;

  /// Optional live canonical row and Rust-built event notice from Home. A
  /// detail route can stay open while a manifest arrives from a peer; following
  /// the row keeps the revision/grants in step without rebuilding the route.
  final ValueListenable<List<MobileShare>>? shareRows;
  final ValueListenable<String?>? notice;

  /// Optional network seams. Both are needed for [ShareNetworkSection] to
  /// appear; Home supplies the currently connected peer IDs alongside them.
  final List<String> peerIds;
  final Future<void> Function(String shareId, String peerId)? onRequestManifest;
  final Future<void> Function(String shareId, String peerId)? onReadvertise;

  /// Both publish seams are needed before the deletion editor appears. Rust
  /// builds the revised manifest; this transport only submits it to a peer.
  final Future<ShareManifest> Function(
    String shareId,
    List<String> removedPaths,
  )?
  onReviseManifest;

  /// Builds the next revision after renaming one manifest entry. Rust owns the
  /// snapshot, path validation and collision check; this transport only calls
  /// it and submits the result through [onPublish].
  final Future<ShareManifest> Function(
    String shareId,
    String oldPath,
    String newPath,
  )?
  onRenameManifest;
  final Future<void> Function(
    String peerId,
    BigInt baseRevision,
    ShareManifest manifest,
  )?
  onPublish;
  final void Function(int)? onNavigate;
  final int currentTab;

  @override
  State<ShareDetailScreen> createState() => _ShareDetailScreenState();
}

class _ShareDetailScreenState extends State<ShareDetailScreen> {
  late MobileShare _share;
  ShareManifest? _manifest;
  List<MobileShareGrant> _grants = const [];
  bool _loading = true;
  String? _error;
  String? _actionError;
  String? _visibilityError;
  String? _folderError;
  bool _folderBusy = false;
  late final Future<String> _noManifestPlaceholderFuture;
  late final Future<String> _emptyManifestPlaceholderFuture;
  late final Future<String> _noShareGrantsPlaceholderFuture;
  late final Future<String> _localRootNotBoundFuture;
  Future<String>? _lastEventFuture;
  String? _lastEventNotice;

  /// A row notice can start a second load while the first is still in flight.
  /// Only the newest load may write the snapshot; otherwise a slow read of the
  /// old revision could overwrite the manifest/grants the row just announced.
  int _reloadGeneration = 0;

  @override
  void initState() {
    super.initState();
    _share = widget.share;
    _noManifestPlaceholderFuture = nodeApi.noShareManifestPlaceholder();
    _emptyManifestPlaceholderFuture = nodeApi.shareManifestEmptyPlaceholder();
    _noShareGrantsPlaceholderFuture = nodeApi.noShareGrantsPlaceholder();
    _localRootNotBoundFuture = nodeApi.shareLocalRootNotBound();
    widget.shareRows?.addListener(_onShareRowsChanged);
    widget.notice?.addListener(_onNoticeChanged);
    _syncLastEventFuture();
    unawaited(_reload());
  }

  @override
  void didUpdateWidget(covariant ShareDetailScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.shareRows != widget.shareRows) {
      oldWidget.shareRows?.removeListener(_onShareRowsChanged);
      widget.shareRows?.addListener(_onShareRowsChanged);
    }
    if (oldWidget.notice != widget.notice) {
      oldWidget.notice?.removeListener(_onNoticeChanged);
      widget.notice?.addListener(_onNoticeChanged);
      _syncLastEventFuture();
    }
  }

  void _syncLastEventFuture() {
    final notice = widget.notice?.value;
    if (notice == null || notice.isEmpty) {
      _lastEventNotice = null;
      _lastEventFuture = null;
      return;
    }
    if (_lastEventNotice == notice && _lastEventFuture != null) return;
    _lastEventNotice = notice;
    _lastEventFuture = nodeApi.shareLastEventLabel(notice: notice);
  }

  @override
  void dispose() {
    widget.shareRows?.removeListener(_onShareRowsChanged);
    widget.notice?.removeListener(_onNoticeChanged);
    super.dispose();
  }

  /// Follow Home's canonical row while this route is open. A peer can deliver a
  /// new manifest at any time; the revision on the row is the authority for
  /// what the manifest/grants loaders will return, so re-read them on change.
  void _onShareRowsChanged() {
    final next = widget.shareRows?.value
        .where((row) => row.shareId == _share.shareId)
        .firstOrNull;
    if (next == null || next == _share) return;
    setState(() => _share = next);
    unawaited(_reload(showLoading: false));
  }

  void _onNoticeChanged() {
    _syncLastEventFuture();
    if (mounted) setState(() {});
  }

  String? get _notice {
    final notice = widget.notice?.value;
    return notice == null || notice.isEmpty ? null : notice;
  }

  Future<void> _reload({bool showLoading = true}) async {
    final generation = ++_reloadGeneration;
    setState(() {
      if (showLoading) _loading = true;
      _error = null;
      _actionError = null;
    });
    try {
      final manifest = await widget.loadManifest(_share.shareId);
      final grants = await widget.loadGrants(_share.shareId);
      if (!mounted || generation != _reloadGeneration) return;
      setState(() {
        _manifest = manifest;
        _grants = grants;
        _loading = false;
      });
    } catch (e) {
      if (!mounted || generation != _reloadGeneration) return;
      setState(() {
        _error = e.toString();
        _loading = false;
      });
    }
  }

  /// Local deletion is destructive but non-retracting: peers that already have
  /// the share keep their copy. The dialog says that before calling Rust.
  Future<void> _confirmDelete() async {
    final delete = widget.onDeleteShare;
    if (delete == null) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (_) => _DeleteShareDialog(
        shareName: _share.name,
        onSubmit: () => delete(_share.shareId),
      ),
    );
    if (confirmed != true || !mounted) return;
    Navigator.of(context).pop(true);
  }

  /// Apply a native folder action and keep the visible share in step with the
  /// canonical store. Rust owns path validation, blob storage and versioning;
  /// this only reports the returned row or the failure inline.
  Future<void> _runFolderAction(
    Future<void> Function() action, {
    required String Function(String error) fallbackMessage,
    required Future<String> Function(String error) failureNotice,
  }) async {
    try {
      await action();
      if (!mounted) return;
      await _reload();
    } catch (e) {
      final error = e.toString();
      final message = await resolveNotice(
        () => failureNotice(error),
        fallback: fallbackMessage(error),
      );
      if (!mounted) return;
      setState(() => _folderError = message);
    } finally {
      if (mounted) setState(() => _folderBusy = false);
    }
  }

  Future<void> _bindFolder() async {
    final pick = widget.pickDirectory;
    final bind = widget.onBindShare;
    if (_folderBusy || pick == null || bind == null) return;
    setState(() {
      _folderBusy = true;
      _folderError = null;
    });
    String? root;
    try {
      root = await pick();
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.sharePickFolderFailedNotice(error: e.toString()),
        fallback: 'Failed to pick folder: $e',
      );
      if (!mounted) return;
      setState(() {
        _folderBusy = false;
        _folderError = message;
      });
      return;
    }
    if (root == null || !mounted) {
      if (mounted) setState(() => _folderBusy = false);
      return;
    }
    await _runFolderAction(
      () async {
        final updated = await bind(_share.shareId, root);
        if (!mounted) return;
        setState(() => _share = updated);
      },
      fallbackMessage: (error) => 'Could not bind share folder: $error',
      failureNotice: (error) =>
          nodeApi.shareBindFolderFailedNotice(error: error),
    );
  }

  Future<void> _clearBinding() async {
    final bind = widget.onBindShare;
    if (_folderBusy || bind == null) return;
    setState(() {
      _folderBusy = true;
      _folderError = null;
    });
    await _runFolderAction(
      () async {
        final updated = await bind(_share.shareId, null);
        if (!mounted) return;
        setState(() => _share = updated);
      },
      fallbackMessage: (error) => 'Could not clear share folder: $error',
      failureNotice: (error) =>
          nodeApi.shareClearFolderFailedNotice(error: error),
    );
  }

  Future<void> _snapshotFolder() async {
    final snapshot = widget.onSnapshotShare;
    if (_folderBusy || snapshot == null) return;
    final root = _share.localRoot;
    if (root == null) {
      final message = await resolveNotice(
        () => nodeApi.shareBindFolderRequiredNotice(),
        fallback: 'Bind a local folder before taking a snapshot.',
      );
      if (!mounted) return;
      setState(() => _folderError = message);
      return;
    }
    setState(() {
      _folderBusy = true;
      _folderError = null;
    });
    await _runFolderAction(
      () async {
        final updated = await snapshot(_share.shareId, root);
        if (!mounted) return;
        setState(() => _share = updated);
      },
      fallbackMessage: (error) => 'Could not snapshot share folder: $error',
      failureNotice: (error) => nodeApi.shareSnapshotFailedNotice(error: error),
    );
  }

  static bool _looksLikeSymlinkRejection(Object error) {
    final text = error.toString().toLowerCase();
    return text.contains('symlink');
  }

  Future<bool> _confirmSymlinkOverride(List<String> paths) async {
    final count = paths.length;
    final label = count == 1 ? 'this file' : 'these $count files';
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        key: const Key('share-symlink-override-dialog'),
        title: const Text('Allow symlinks?'),
        content: Text(
          'The selected path for $label may read bytes from outside the '
          'apparent folder. Only continue if you trust this path.',
        ),
        actions: [
          TextButton(
            key: const Key('share-symlink-override-cancel'),
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            key: const Key('share-symlink-override-confirm'),
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: const Text('Share anyway'),
          ),
        ],
      ),
    );
    return confirmed == true;
  }

  Future<void> _addFiles() async {
    final pick = widget.pickFiles;
    final add = widget.onAddFiles;
    if (_folderBusy || pick == null || add == null) return;
    setState(() {
      _folderBusy = true;
      _folderError = null;
    });
    List<String>? paths;
    try {
      paths = await pick();
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.sharePickFilesFailedNotice(error: e.toString()),
        fallback: 'Failed to pick files: $e',
      );
      if (!mounted) return;
      setState(() {
        _folderBusy = false;
        _folderError = message;
      });
      return;
    }
    final pickedPaths = paths;
    if (pickedPaths == null || pickedPaths.isEmpty || !mounted) {
      if (mounted) setState(() => _folderBusy = false);
      return;
    }
    try {
      await add(_share.shareId, pickedPaths);
      if (!mounted) return;
      await _reload();
    } catch (e) {
      if (!mounted) return;
      if (_looksLikeSymlinkRejection(e)) {
        final allow = await _confirmSymlinkOverride(pickedPaths);
        if (!mounted) return;
        if (allow) {
          await _runFolderAction(
            () => add(_share.shareId, pickedPaths, allowSymlinks: true),
            fallbackMessage: (error) => 'Could not add share file: $error',
            failureNotice: (error) =>
                nodeApi.shareAddFilesFailedNotice(error: error),
          );
          return;
        }
        setState(() => _folderError = null);
      } else {
        final message = await resolveNotice(
          () => nodeApi.shareAddFilesFailedNotice(error: e.toString()),
          fallback: 'Could not add share file: $e',
        );
        setState(() => _folderError = message);
      }
    } finally {
      if (mounted) setState(() => _folderBusy = false);
    }
  }

  Future<void> _uploadFile() async {
    final upload = widget.onUploadFile;
    if (_folderBusy || upload == null) return;
    setState(() {
      _folderBusy = true;
      _folderError = null;
    });
    try {
      final picked = await pickFileOverride();
      if (!mounted) return;
      if (picked == null) {
        setState(() => _folderBusy = false);
        return;
      }
      final bytes = picked.bytes;
      if (bytes == null) {
        // On native transports the picker yields a path; web uploads bytes.
        final message = await resolveNotice(
          () => nodeApi.shareUploadNoBytesNotice(),
          fallback: 'No bytes to upload.',
        );
        if (!mounted) return;
        setState(() => _folderError = message);
        return;
      }
      final attachment = await nodeApi.uploadBytes(bytes, picked.name);
      final upload = widget.onUploadFile;
      if (upload == null) return;
      await upload(_share.shareId, attachment);
      if (!mounted) return;
      await _reload();
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.shareUploadFileFailedNotice(error: e.toString()),
        fallback: 'Failed to upload file: $e',
      );
      if (!mounted) return;
      setState(() => _folderError = message);
    } finally {
      if (mounted) setState(() => _folderBusy = false);
    }
  }

  /// One-shot feedback for an action whose controls are not tied to the
  /// native local-files section (where `_folderError` renders).
  void _showActionMessage(String message) {
    ScaffoldMessenger.of(context)
      ..clearSnackBars()
      ..showSnackBar(SnackBar(content: Text(message)));
  }

  Future<void> _renameEntry(ShareEntry entry) async {
    final publish = widget.onPublish;
    final revise = widget.onRenameManifest;
    if (publish == null || revise == null || _manifest == null || _folderBusy) {
      return;
    }
    final controller = TextEditingController(text: entry.path);
    String? preferredPeer = widget.peerIds.isNotEmpty
        ? widget.peerIds.first
        : null;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => StatefulBuilder(
        builder: (context, setState) => AlertDialog(
          title: const Text('Rename file'),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                TextField(
                  key: const Key('share-rename-input'),
                  controller: controller,
                  decoration: const InputDecoration(labelText: 'New path'),
                ),
                const SizedBox(height: 12),
                connectedPeerDropdown(
                  fieldKey: const Key('share-rename-peer'),
                  value: preferredPeer,
                  peerIds: widget.peerIds,
                  onChanged: (v) => setState(() => preferredPeer = v),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context, false),
              child: const Text('Cancel'),
            ),
            FilledButton(
              key: const Key('share-rename-confirm'),
              onPressed: () => Navigator.pop(context, true),
              child: const Text('Rename'),
            ),
          ],
        ),
      ),
    );
    final newPath = controller.text.trim();
    if (confirmed != true || newPath.isEmpty || newPath == entry.path) {
      return;
    }
    final peer = await nodeApi.selectConnectedPeer(
      peerIds: widget.peerIds,
      preferred: preferredPeer,
    );
    if (peer == null) {
      final notice = await resolveNotice(
        nodeApi.shareRenamePeerRequiredNotice,
        fallback: 'Select a connected peer before renaming.',
      );
      if (!mounted) return;
      _showActionMessage(notice);
      return;
    }
    setState(() {
      _folderBusy = true;
      _folderError = null;
    });
    try {
      final revised = await revise(_share.shareId, entry.path, newPath);
      await publish(peer, BigInt.from(_share.revision.toInt()), revised);
      if (!mounted) return;
      await _reload();
      final notice = await resolveNotice(
        () => nodeApi.shareRenameSubmittedNotice(
          oldPath: entry.path,
          newPath: newPath,
          peerId: peer,
        ),
        fallback: 'Renamed ${entry.path} to $newPath; submitted to $peer',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } catch (e) {
      if (!mounted) return;
      final notice = await resolveNotice(
        () => nodeApi.sharePublishFailedNotice(error: e.toString()),
        fallback: 'Rename failed: $e',
      );
      if (!mounted) return;
      _showActionMessage(notice);
    } finally {
      if (mounted) setState(() => _folderBusy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text(_share.name),
        actions: [
          IconButton(
            key: const Key('share-detail-refresh'),
            icon: const Icon(Icons.refresh),
            tooltip: 'Refresh',
            onPressed: _reload,
          ),
          if (widget.onDeleteShare != null)
            IconButton(
              key: const Key('share-detail-delete'),
              icon: const Icon(Icons.delete_outline),
              tooltip: 'Delete share',
              color: Theme.of(context).colorScheme.error,
              onPressed: _confirmDelete,
            ),
        ],
      ),
      bottomNavigationBar: widget.onNavigate == null
          ? null
          : MainTabNavBar(
              currentIndex: widget.currentTab,
              onSelect: (i) {
                Navigator.pop(context);
                widget.onNavigate!(i);
              },
            ),
      body: _body(),
    );
  }

  Widget _body() {
    if (_loading) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_error != null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(_error!, textAlign: TextAlign.center),
              const SizedBox(height: 12),
              FilledButton(onPressed: _reload, child: const Text('Retry')),
            ],
          ),
        ),
      );
    }
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        _overviewSection(),
        if (widget.onBindShare != null ||
            widget.onSnapshotShare != null ||
            widget.onAddFiles != null ||
            widget.onUploadFile != null)
          _localFilesSection(),
        if (_canEditVisibility) _visibilitySection(),
        if (_share.kind == 'private') _grantsSection(),
        if (widget.onRequestManifest != null && widget.onReadvertise != null)
          ShareNetworkSection(
            share: _share,
            peerIds: widget.peerIds,
            onRequestManifest: widget.onRequestManifest!,
            onReadvertise: widget.onReadvertise!,
            onCompleted: _reload,
          ),
        if (widget.onReviseManifest != null && widget.onPublish != null)
          SharePublishSection(
            share: _share,
            manifest: _manifest,
            peerIds: widget.peerIds,
            onReviseManifest: widget.onReviseManifest!,
            onPublish: widget.onPublish!,
            onCompleted: _reload,
          ),
        _manifestSection(),
      ],
    );
  }

  Widget _overviewSection() {
    return _section('Overview', [
      _row('Share ID', _share.shareId),
      _row('Kind', _share.kind),
      _row('Owner', _share.ownerUserId),
      _row('Revision', '${_share.revision.toInt()}'),
      _row('Public write', _share.publicWrite ? 'yes' : 'no'),
      FutureBuilder<String>(
        future: _localRootNotBoundFuture,
        builder: (context, snapshot) => _row(
          'Local root',
          _share.localRoot ?? snapshot.data ?? 'Not bound on this device',
        ),
      ),
      if (_notice != null)
        KeyedSubtree(
          key: const Key('share-detail-last-event'),
          child: FutureBuilder<String>(
            future: _lastEventFuture,
            builder: (context, snapshot) => Padding(
              padding: const EdgeInsets.symmetric(vertical: 6),
              child: Text(snapshot.data ?? 'Last event: ${_notice!}'),
            ),
          ),
        ),
    ]);
  }

  Widget _manifestSection() {
    final manifest = _manifest;
    final children = <Widget>[];
    if (manifest == null) {
      children.add(
        FutureBuilder<String>(
          future: _noManifestPlaceholderFuture,
          builder: (context, snapshot) =>
              Text(snapshot.data ?? 'No manifest yet.'),
        ),
      );
    } else if (manifest.entries.isEmpty) {
      children.add(
        FutureBuilder<String>(
          future: _emptyManifestPlaceholderFuture,
          builder: (context, snapshot) =>
              Text(snapshot.data ?? 'The manifest is empty.'),
        ),
      );
    } else {
      for (final entry in manifest.entries) {
        children.add(
          ListTile(
            leading: const Icon(Icons.insert_drive_file),
            title: Text(entry.path),
            subtitle: Text('${entry.sizeLabel} · ${_shortId(entry.fileId)}'),
            trailing:
                widget.onPublish == null || widget.onRenameManifest == null
                ? null
                : IconButton(
                    key: Key('share-rename-${entry.path}'),
                    icon: const Icon(Icons.edit_outlined),
                    tooltip: 'Rename',
                    onPressed: _folderBusy ? null : () => _renameEntry(entry),
                  ),
          ),
        );
      }
    }
    return _section('Manifest files', children);
  }

  /// Native-only file controls. The pickers are injected so the widget never
  /// talks to a platform channel; clearing and snapshotting use the root Rust
  /// already canonicalised, never a Dart-derived path.
  Widget _localFilesSection() {
    return _section('Local files', [
      Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          if (widget.onBindShare != null)
            FilledButton.tonalIcon(
              key: const Key('share-folder-bind'),
              icon: const Icon(Icons.folder_open),
              label: const Text('Bind folder'),
              onPressed: widget.pickDirectory == null || _folderBusy
                  ? null
                  : _bindFolder,
            ),
          if (widget.onBindShare != null && _share.localRoot != null)
            OutlinedButton(
              key: const Key('share-folder-clear'),
              onPressed: _folderBusy ? null : _clearBinding,
              child: const Text('Clear binding'),
            ),
          if (widget.onAddFiles != null)
            FilledButton.tonalIcon(
              key: const Key('share-add-files'),
              icon: const Icon(Icons.note_add_outlined),
              label: const Text('Add files'),
              onPressed: widget.pickFiles == null || _folderBusy
                  ? null
                  : _addFiles,
            ),
          if (widget.onUploadFile != null)
            FilledButton.tonalIcon(
              key: const Key('share-upload-file'),
              icon: const Icon(Icons.upload_file),
              label: const Text('Upload file'),
              onPressed: _folderBusy ? null : _uploadFile,
            ),
          if (widget.onSnapshotShare != null)
            FilledButton.tonalIcon(
              key: const Key('share-folder-snapshot'),
              icon: const Icon(Icons.photo_library_outlined),
              label: const Text('Snapshot folder'),
              onPressed: _folderBusy ? null : _snapshotFolder,
            ),
        ],
      ),
      if (_folderError != null)
        Padding(
          padding: const EdgeInsets.only(top: 8),
          child: Text(
            _folderError!,
            key: const Key('share-folder-error'),
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
        ),
    ]);
  }

  /// Visibility controls are owner-only; Rust repeats the same check so a
  /// stale UI cannot reclassify a peer-owned share.
  bool get _canEditVisibility =>
      widget.onSetVisibility != null &&
      widget.ownUserId != null &&
      widget.ownUserId == _share.ownerUserId;

  Widget _visibilitySection() {
    final isPrivate = _share.kind == 'private';
    final children = <Widget>[
      Wrap(
        spacing: 8,
        children: [
          FilledButton(
            key: const Key('share-visibility-private'),
            onPressed: isPrivate
                ? null
                : () => _setVisibility('private', false),
            child: const Text('Private'),
          ),
          FilledButton.tonal(
            key: const Key('share-visibility-public'),
            onPressed: !isPrivate
                ? null
                : () => _setVisibility('public', false),
            child: const Text('Public'),
          ),
        ],
      ),
      if (!isPrivate)
        SwitchListTile(
          key: const Key('share-public-write'),
          title: const Text('Allow anonymous writes'),
          value: _share.publicWrite,
          onChanged: (value) => _setVisibility('public', value),
        ),
      if (_visibilityError != null)
        Padding(
          padding: const EdgeInsets.only(top: 8),
          child: Text(
            _visibilityError!,
            key: const Key('share-visibility-error'),
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
        ),
    ];
    return _section('Access', children);
  }

  Future<void> _setVisibility(String kind, bool publicWrite) async {
    final setter = widget.onSetVisibility;
    if (setter == null) return;
    setState(() => _visibilityError = null);
    try {
      final updated = await setter(_share.shareId, kind, publicWrite);
      if (!mounted) return;
      setState(() => _share = updated);
      final notice = await resolveNotice(
        () => nodeApi.shareVisibilityNotice(
          kind: updated.kind,
          publicWrite: updated.publicWrite,
        ),
        fallback:
            'Share is ${updated.kind} (public write: ${updated.publicWrite ? 'yes' : 'no'})',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.shareVisibilityChangeFailedNotice(error: e.toString()),
        fallback: 'Could not change share visibility: $e',
      );
      if (!mounted) return;
      setState(() => _visibilityError = message);
    }
  }

  /// Private-share grants, with revoke/add controls only when Home supplied
  /// the corresponding `NodeApi` callbacks. Public shares have no ACL rows.
  Widget _grantsSection() {
    final children = <Widget>[];
    if (_grants.isEmpty) {
      children.add(
        FutureBuilder<String>(
          future: _noShareGrantsPlaceholderFuture,
          builder: (context, snapshot) =>
              Text(snapshot.data ?? 'No explicit grants.'),
        ),
      );
    } else {
      for (final grant in _grants) {
        children.add(
          Row(
            key: Key('share-grant-${grant.userId}'),
            children: [
              Expanded(child: _row(grant.userId, grant.mode)),
              if (widget.onRemoveGrant != null)
                IconButton(
                  key: Key('share-grant-revoke-${grant.userId}'),
                  icon: const Icon(Icons.person_remove_outlined),
                  tooltip: 'Revoke ${grant.userId}',
                  onPressed: () => _removeGrant(grant),
                ),
            ],
          ),
        );
      }
    }
    if (widget.onSetGrant != null) {
      children.add(
        Align(
          alignment: Alignment.centerLeft,
          child: FilledButton.tonalIcon(
            key: const Key('share-grant-add'),
            icon: const Icon(Icons.person_add_outlined),
            label: const Text('Add grant'),
            onPressed: _showAddGrantDialog,
          ),
        ),
      );
    }
    if (_actionError != null) {
      children.add(
        Padding(
          padding: const EdgeInsets.only(top: 8),
          child: Text(
            _actionError!,
            key: const Key('share-grant-error'),
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
        ),
      );
    }
    return _section('Grants', children);
  }

  Future<void> _removeGrant(MobileShareGrant grant) async {
    final remove = widget.onRemoveGrant;
    if (remove == null) return;
    setState(() => _actionError = null);
    try {
      await remove(_share.shareId, grant.userId);
      if (!mounted) return;
      await _reload();
    } catch (e) {
      final message = await resolveNotice(
        () => nodeApi.shareGrantRevokeFailedNotice(
          userId: grant.userId,
          error: e.toString(),
        ),
        fallback: 'Could not revoke ${grant.userId}: $e',
      );
      if (!mounted) return;
      setState(() => _actionError = message);
    }
  }

  Future<void> _showAddGrantDialog() async {
    final setGrant = widget.onSetGrant;
    if (setGrant == null) return;
    final added = await showDialog<bool>(
      context: context,
      builder: (_) => _AddGrantDialog(
        onSubmit: (userId, mode) => setGrant(_share.shareId, userId, mode),
      ),
    );
    if (added == true && mounted) await _reload();
  }

  Widget _section(String title, List<Widget> children) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(title, style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 12),
            ...children,
          ],
        ),
      ),
    );
  }

  Widget _row(String label, String value) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(label, style: Theme.of(context).textTheme.labelSmall),
          const SizedBox(height: 2),
          SelectableText(value),
        ],
      ),
    );
  }

  /// Content addresses are 64 hex characters; keep the subtitle readable.
  String _shortId(String id) => id.length <= 8 ? id : '${shortIdTail(id)}…';
}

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
            items: const [
              DropdownMenuItem(value: 'readonly', child: Text('readonly')),
              DropdownMenuItem(value: 'readwrite', child: Text('readwrite')),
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
