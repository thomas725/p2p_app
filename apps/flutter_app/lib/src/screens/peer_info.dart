import 'dart:async';

import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag.dart';
import 'package:p2p_app_flutter/src/screens/dm_chat.dart';
import 'package:p2p_app_flutter/src/screens/nav_bar.dart';
import 'package:p2p_app_flutter/src/util/notifications.dart'
    show ConversationFocusGuard, pushFocusedConversation;

/// Full-screen peer detail page (name origin, activity, message stats), with a
/// shortcut to open the DM chat for the peer and — when [onEditLocalNickname]
/// is supplied — an action to set the local nickname this install shows.
class PeerInfoScreen extends StatefulWidget {
  const PeerInfoScreen({
    super.key,
    required this.peer,
    required this.serviceRunning,
    this.onNavigate,
    this.currentTab = 1,
    this.onCall,
    this.onEditLocalNickname,
    this.contact,
    this.loadQuality,
    this.isBlocked = false,
    this.loadBlocked,
    this.toggleBlock,
    this.onOpenPeerInfo,
    this.onLinkDevice,
    this.peerRows,
    this.contactRows,
  });
  final MobilePeerRecord peer;
  final bool serviceRunning;
  final void Function(int)? onNavigate;
  final int currentTab;

  /// The contact row this peer's device belongs to. Its aggregate DM/broadcast
  /// counts back the Activity stats rows — the same numbers the Contacts table
  /// shows for that row, so the two views agree. Optional: when null, no stats
  /// rows are rendered.
  final MobileContactRow? contact;

  /// Places an outgoing call to this peer. Optional: when null, no call action
  /// is rendered.
  final void Function(MobilePeerRecord peer)? onCall;

  /// Persists a per-peer local nickname and returns the refreshed record (or
  /// null when the peer is no longer in the roster). Optional: when null, no
  /// nickname-edit action is rendered.
  final Future<MobilePeerRecord?> Function(
    MobilePeerRecord peer,
    String nickname,
  )?
  onEditLocalNickname;

  /// Loads the live ping-based connection quality (round-trip time + loss) for
  /// a peer. Optional: when null, no "Connection quality" card is rendered, so
  /// the screen stays free of node dependencies for widget tests.
  final Future<PeerQuality> Function(String peerId)? loadQuality;

  /// Initial blocklist state; [loadBlocked] refreshes it when the page opens.
  final bool isBlocked;

  /// Reads this install's blocklist entry for a peer. Optional: when null, the
  /// "Blocked" row is only rendered if [toggleBlock] is supplied.
  final Future<bool> Function(String peerId)? loadBlocked;

  /// Toggles the persisted blocklist entry and returns the new state. Optional:
  /// when null, no block/unblock action is rendered.
  final Future<bool> Function(String peerId)? toggleBlock;

  /// Opens a sender's Peer Info from a message tap in the DM chat this page
  /// pushes. Optional so standalone widget tests need no host callback.
  final void Function(String)? onOpenPeerInfo;

  /// Sends our device-binding intro to this device so its account holder can
  /// bind us into their account. Mirrors the TUI Peer Info `d` action and the
  /// Contacts per-device link button. Optional: when null, no action renders.
  final void Function(MobilePeerRecord peer)? onLinkDevice;

  /// Optional live Home roster. When supplied, the page resolves this peer and
  /// its owning contact row on every rebuild so a refresh while the route is
  /// open is visible without reopening it. The constructor snapshots remain the
  /// fallback for standalone embeds and synthesized message senders.
  final ValueListenable<List<MobilePeerRecord>>? peerRows;
  final ValueListenable<List<MobileContactRow>>? contactRows;

  @override
  State<PeerInfoScreen> createState() => _PeerInfoScreenState();
}

class _PeerInfoScreenState extends State<PeerInfoScreen> {
  /// Rust clears live ping samples on disconnect, so a snapshot taken when the
  /// page opens goes stale while it stays visible. Poll at the same cadence as
  /// the Settings network card without adding a new node call.
  static const Duration _qualityRefreshInterval = Duration(seconds: 5);

  /// Nickname set during this visit, and the refreshed record if the roster
  /// answered — so the page reflects the edit without being reopened.
  String? _localNickname;
  MobilePeerRecord? _refreshed;

  /// Live ping sample, refreshed while the page is open (null until it arrives,
  /// or when [PeerInfoScreen.loadQuality] is not supplied).
  PeerQuality? _quality;

  /// Quality is live-only in Rust: the TUI reads it every frame, so this page
  /// polls the same injected seam while mounted. A slow load is skipped by the
  /// next tick, and a result from a cancelled load is never applied.
  Timer? _qualityTimer;
  bool _qualityLoadInFlight = false;
  int _qualityLoadGeneration = 0;

  /// Blocklist state fetched when the page opens (null until it arrives).
  bool? _blocked;

  /// True while a block/unblock call is in flight (disables the action).
  bool _blocking = false;

  /// Peer Info is not a chat: it pushes an explicit null focus so messages in
  /// the chat underneath still notify (matching the TUI's focus key).
  late final ConversationFocusGuard _focusGuard;

  bool get _isBlocked => _blocked ?? widget.isBlocked;

  @override
  void initState() {
    super.initState();
    _focusGuard = pushFocusedConversation(null);
    unawaited(_loadQuality());
    if (widget.loadQuality != null) {
      _qualityTimer = Timer.periodic(_qualityRefreshInterval, (_) {
        unawaited(_loadQuality());
      });
    }
    unawaited(_loadBlocked());
  }

  @override
  void dispose() {
    _qualityLoadGeneration += 1;
    _qualityTimer?.cancel();
    _focusGuard.release();
    super.dispose();
  }

  Future<void> _loadBlocked() async {
    final load = widget.loadBlocked;
    if (load == null) return;
    try {
      final blocked = await load(widget.peer.peerId);
      if (!mounted) return;
      setState(() => _blocked = blocked);
    } catch (e) {
      // Blocklist state is an extra, never a reason to fail the page.
      debugPrint(
        'Failed to load blocklist state for ${widget.peer.peerId}: $e',
      );
    }
  }

  Future<void> _toggleBlock() async {
    final toggle = widget.toggleBlock;
    if (toggle == null) return;
    setState(() => _blocking = true);
    try {
      final blocked = await toggle(widget.peer.peerId);
      if (!mounted) return;
      setState(() {
        _blocked = blocked;
        _blocking = false;
      });
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            blocked
                ? 'Peer blocked: its traffic is now dropped.'
                : 'Peer unblocked.',
          ),
        ),
      );
    } catch (e) {
      if (!mounted) return;
      setState(() => _blocking = false);
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('Blocklist error: $e')));
    }
  }

  Future<void> _loadQuality() async {
    final load = widget.loadQuality;
    if (load == null || _qualityLoadInFlight) return;
    _qualityLoadInFlight = true;
    final generation = _qualityLoadGeneration;
    try {
      final quality = await load(widget.peer.peerId);
      if (!mounted || generation != _qualityLoadGeneration) return;
      setState(() => _quality = quality);
    } catch (e) {
      if (!mounted || generation != _qualityLoadGeneration) return;
      // Quality is a live extra, never a reason to fail the page.
      debugPrint('Failed to load peer quality for ${widget.peer.peerId}: $e');
    } finally {
      _qualityLoadInFlight = false;
    }
  }

  /// Resolve the peer by its stable id from Home's live roster. A nickname set
  /// during this visit stays visible when a refresh failed to return the row.
  MobilePeerRecord _resolvePeer(List<MobilePeerRecord>? rows) {
    MobilePeerRecord? live;
    if (rows != null) {
      for (final row in rows) {
        if (row.peerId == widget.peer.peerId) {
          live = row;
          break;
        }
      }
    }
    final base = live ?? _refreshed ?? widget.peer;
    final nickname = base.localNickname ?? _localNickname;
    if (nickname == null || nickname == base.localNickname) return base;
    return MobilePeerRecord(
      peerId: base.peerId,
      firstSeen: base.firstSeen,
      lastSeen: base.lastSeen,
      nickname: base.nickname,
      localNickname: nickname,
      displayName: nickname,
    );
  }

  MobileContactRow? _resolveContact(List<MobileContactRow>? rows) {
    if (rows == null) return widget.contact;
    for (final contact in rows) {
      if (contact.deviceRows.any((d) => d.peerId == widget.peer.peerId)) {
        return contact;
      }
    }
    return widget.contact;
  }

  // Where the displayed name came from: local nickname > received > generated.
  static (String, String) _origin(MobilePeerRecord peer) {
    if (peer.localNickname != null) {
      return ('Local nickname', 'You set this nickname for the peer.');
    }
    if (peer.nickname != null) {
      return (
        'Received nickname',
        'Announced by the peer. (Receipt time is not tracked.)',
      );
    }
    return (
      'Generated petname',
      'No nickname was known, so a petname was assigned locally.',
    );
  }

  Future<void> _editNickname(MobilePeerRecord peer) async {
    final save = widget.onEditLocalNickname;
    if (save == null) return;
    // The dialog performs the save (so a rejected nickname keeps it open) and
    // pops with `(nickname, refreshed record)` on success.
    final result = await showDialog<(String, MobilePeerRecord?)>(
      context: context,
      builder: (_) => _NicknameDialog(
        initial: peer.localNickname ?? _localNickname ?? '',
        onSave: (name) => save(peer, name),
      ),
    );
    if (result == null || !mounted) return;
    setState(() {
      _localNickname = result.$1;
      if (result.$2 != null) _refreshed = result.$2;
    });
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text('Local nickname set to "${result.$1}".')),
    );
  }

  @override
  Widget build(BuildContext context) {
    final listens = <Listenable>[?widget.peerRows, ?widget.contactRows];
    if (listens.isEmpty) {
      return _buildScreen(context, _resolvePeer(null), widget.contact);
    }
    return ListenableBuilder(
      listenable: Listenable.merge(listens),
      builder: (context, _) => _buildScreen(
        context,
        _resolvePeer(widget.peerRows?.value),
        _resolveContact(widget.contactRows?.value),
      ),
    );
  }

  Widget _buildScreen(
    BuildContext context,
    MobilePeerRecord peer,
    MobileContactRow? contact,
  ) {
    final localNickname = peer.localNickname;
    final quality = _quality;
    final (origin, originDetail) = _origin(
      MobilePeerRecord(
        peerId: peer.peerId,
        firstSeen: peer.firstSeen,
        lastSeen: peer.lastSeen,
        nickname: peer.nickname,
        localNickname: localNickname,
        displayName: peer.displayName,
      ),
    );
    return Scaffold(
      appBar: AppBar(
        title: Text(peer.displayName),
        actions: [
          if (widget.onEditLocalNickname != null)
            IconButton(
              key: const Key('edit-nickname-peer-info'),
              icon: const Icon(Icons.edit),
              tooltip: 'Set local nickname',
              onPressed: () => _editNickname(peer),
            ),
          if (widget.toggleBlock != null)
            IconButton(
              key: const Key('block-peer-info'),
              icon: Icon(_isBlocked ? Icons.undo : Icons.block),
              tooltip: _isBlocked ? 'Unblock peer' : 'Block peer',
              onPressed: _blocking ? null : _toggleBlock,
            ),
          if (widget.onCall != null)
            IconButton(
              key: const Key('call-peer-info'),
              icon: const Icon(Icons.phone),
              tooltip: 'Call',
              onPressed: () => widget.onCall!(peer),
            ),
          if (widget.onLinkDevice != null)
            IconButton(
              key: const Key('link-device-peer-info'),
              icon: const Icon(Icons.link),
              tooltip: 'Link device',
              onPressed: () => widget.onLinkDevice!(peer),
            ),
        ],
      ),
      bottomNavigationBar: MainTabNavBar(
        currentIndex: widget.currentTab,
        onSelect: (i) {
          Navigator.pop(context);
          widget.onNavigate?.call(i);
        },
      ),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    'Display name',
                    style: Theme.of(context).textTheme.labelSmall,
                  ),
                  const SizedBox(height: 4),
                  Text(
                    peer.displayName,
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                  const SizedBox(height: 12),
                  Text(
                    'Peer ID',
                    style: Theme.of(context).textTheme.labelSmall,
                  ),
                  const SizedBox(height: 4),
                  SelectableText(
                    peer.peerId,
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 12,
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text('Origin', style: Theme.of(context).textTheme.labelSmall),
                  const SizedBox(height: 4),
                  Text(origin, style: Theme.of(context).textTheme.titleMedium),
                  const SizedBox(height: 4),
                  Text(
                    originDetail,
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  const SizedBox(height: 12),
                  if (localNickname != null) ...[
                    _infoRow('Local nickname', localNickname),
                    const SizedBox(height: 8),
                  ],
                  if (peer.nickname != null) ...[
                    _infoRow('Received nickname', peer.nickname!),
                    const SizedBox(height: 8),
                  ],
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    'Activity',
                    style: Theme.of(context).textTheme.labelSmall,
                  ),
                  const SizedBox(height: 4),
                  _infoRow('First seen', peer.firstSeen),
                  const SizedBox(height: 8),
                  _infoRow('Last seen', peer.lastSeen),
                  if (widget.loadBlocked != null ||
                      widget.toggleBlock != null) ...[
                    const SizedBox(height: 8),
                    _infoRow(
                      'Blocked',
                      _blocked == null ? '…' : (_isBlocked ? 'yes' : 'no'),
                    ),
                  ],
                  if (contact != null) ...[
                    const SizedBox(height: 8),
                    _infoRow('Direct messages', '${contact.dmCount.toInt()}'),
                    const SizedBox(height: 8),
                    _infoRow(
                      'Broadcasts sent',
                      '${contact.broadcastSentToPeer.toInt()}',
                    ),
                  ],
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          if (quality != null)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Connection quality',
                      style: Theme.of(context).textTheme.labelSmall,
                    ),
                    const SizedBox(height: 4),
                    _infoRow('Round-trip time', quality.rttLabel),
                    const SizedBox(height: 8),
                    _infoRow('Ping loss', quality.lossLabel),
                  ],
                ),
              ),
            ),
          const SizedBox(height: 16),
          FilledButton.icon(
            icon: const Icon(Icons.chat),
            label: const Text('Open direct message'),
            onPressed: () => Navigator.push(
              context,
              MaterialPageRoute(
                builder: (_) => DmChatScreen(
                  peer: peer,
                  serviceRunning: widget.serviceRunning,
                  onNavigate: widget.onNavigate,
                  currentTab: widget.currentTab,
                  onOpenPeerInfo: widget.onOpenPeerInfo,
                  peerRows: widget.peerRows,
                  contactRows: widget.contactRows,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  static Widget _infoRow(String label, String value) {
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SizedBox(
          width: 110,
          child: Text(
            label,
            style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600),
          ),
        ),
        Expanded(
          child: SelectableText(value, style: const TextStyle(fontSize: 13)),
        ),
      ],
    );
  }
}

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
