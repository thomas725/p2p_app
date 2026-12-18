import 'dart:async';

import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_api.dart';
import 'package:p2p_app_flutter/src/util/contact_filter.dart';

/// Sorts contact rows for display. Defaults to the Rust-backed
/// `nodeApi.sortContacts`; injectable for tests and alternate frontends.
typedef SortContactsFn =
    List<ContactSortInput> Function(
      List<ContactSortInput> rows,
      int column,
      bool ascending,
    );

/// A pending incoming friend request shown in the contacts list.
class PendingFriendRequestView {
  const PendingFriendRequestView({
    required this.requestId,
    required this.responder,
    required this.notice,
  });

  final String requestId;
  final String responder;
  final String notice;
}

const _kNoFriendsLabel = 'No friends yet.';
const _kNoPendingFriendRequestsLabel = 'No pending friend requests.';
const _kNoDiscoveredPeersLabel = 'No discovered peers.';
const _kNoContactsYetLabel = 'No contacts yet.';
const _kNoContactsMatchLabel = 'No contacts match.';

/// Contacts tab: a sortable table (Rust `sortContacts`-backed) of roster
/// contacts. One row per contact — a single discovered device or the aggregated
/// best-device row of a multi-device user. Multi-device contacts expand into
/// their device sub-rows (one per bound device), mirroring the TUI's expandable
/// plan; Peer-info and Direct-message actions operate on the row's exact device.
class ContactList extends StatefulWidget {
  const ContactList({
    super.key,
    required this.rows,
    required this.onOpenInfo,
    required this.onOpenDm,
    this.onLinkDevice,
    this.onCallDevice,
    this.onEditContactNickname,
    this.ownUserId,
    this.blockedPeerIds = const <String>{},
    this.pendingFriendRequests = const <PendingFriendRequestView>[],
    this.onRespondFriendRequest,
    this.sortOverride,
  });
  final List<MobileContactRow> rows;
  final void Function(MobileContactRow contact, MobileContactDevice device)
  onOpenInfo;
  final void Function(MobileContactRow contact, MobileContactDevice device)
  onOpenDm;

  /// Device-scoped action that sends our device-binding intro to the device's
  /// peer (so its account holder can bind us into their account). Optional:
  /// when null, no link button is rendered.
  final void Function(MobileContactDevice device)? onLinkDevice;

  /// Device-scoped action that places an outgoing call to the device. Optional:
  /// when null, no call button is rendered.
  final void Function(MobileContactDevice device)? onCallDevice;

  /// Owner-side nickname editor for a bound user contact. Optional: when null,
  /// no nickname button is rendered. Unbound device rows never get one — the
  /// override belongs to the contact (user), not to a device.
  final Future<void> Function(MobileContactRow contact, String? nickname)?
  onEditContactNickname;

  /// This install's user id. A sibling device is a user contact row, but the
  /// Rust writer refuses self nicknames, so no editor is offered for it.
  final String? ownUserId;

  /// Peer ids that are muted (on the blocklist). A contact row is marked when
  /// **every** one of its devices is muted; otherwise only the blocked device
  /// sub-rows carry the marker — the same rule as the TUI's `⊘` marker.
  /// Muted contacts stay listed; existing history is kept.
  final Set<String> blockedPeerIds;

  /// Pending incoming friend requests to show between friends and discovered peers.
  final List<PendingFriendRequestView> pendingFriendRequests;

  /// Accept/decline callback for a pending friend request.
  final Future<void> Function(
    String requestId,
    String responder,
    bool accepted,
  )?
  onRespondFriendRequest;

  /// Optional sort implementation; defaults to Rust-backed `nodeApi.sortContacts`.
  final SortContactsFn? sortOverride;

  @override
  State<ContactList> createState() => ContactListState();
}

class ContactListState extends State<ContactList> {
  static const int _kLastSeen = 3;

  /// Counter cell for a device sub-row: per-device DM/broadcast stats aren't
  /// aggregated, so device rows show a dash (mirrors the TUI's rendered "–").
  static const String _kDeviceStatPlaceholder = '\u2013';

  final TextEditingController _searchController = TextEditingController();
  String _query = '';

  int _sortColumn = _kLastSeen;
  bool _ascending = false;

  /// Last resolved sort order with the input key it was computed for. Rust
  /// still owns the ordering (`nodeApi.sortContacts`); this only caches the
  /// resolved rows so builds stay synchronous, re-sorting when the inputs or
  /// sort params change.
  List<MobileContactRow>? _sortedCache;
  String? _sortedCacheKey;

  /// Contact ids whose device sub-rows are currently expanded (kept across
  /// re-sorts; sorted input only reorders, never drops, contacts).
  final Set<String> _expanded = {};

  String _emptyLabel = _kNoContactsYetLabel;
  String _noMatchLabel = _kNoContactsMatchLabel;
  String _noFriendsLabel = _kNoFriendsLabel;
  String _noPendingRequestsLabel = _kNoPendingFriendRequestsLabel;
  String _noDiscoveredLabel = _kNoDiscoveredPeersLabel;

  Future<String>? _friendsLabelFuture;
  int? _friendsLabelCount;
  Future<String>? _requestsLabelFuture;
  int? _requestsLabelCount;
  Future<String>? _discoveredLabelFuture;
  int? _discoveredLabelCount;

  int _dmCount(MobileContactRow c) => c.dmCount.toInt();
  int _broadcastCount(MobileContactRow c) => c.broadcastSentToPeer.toInt();

  /// Local mirror of Rust's contact-match rule, used only as a synchronous
  /// fallback before the async Rust-backed filter resolves.
  List<MobileContactRow> _visibleRowsLocal() {
    if (_query.isEmpty) return widget.rows;
    return widget.rows
        .where(
          (c) => contactFilterMatches(
            query: _query,
            contactId: c.contactId,
            contactDisplayName: c.displayName,
            devicePeerIds: c.deviceRows.map((d) => d.peerId),
            deviceDisplayNames: c.deviceRows.map((d) => d.displayName),
          ),
        )
        .toList();
  }

  /// Contacts matching the active query (empty = no filter).
  ///
  /// Rust owns the matching rule via `nodeApi.filterContacts` (FRB/web). The
  /// local mirror is used only when the Rust call is unavailable. Filtering
  /// happens before the Rust sort, which stays the single ordering authority.
  Future<List<MobileContactRow>> _visibleRows() async {
    if (_query.isEmpty) return widget.rows;
    final inputs = [
      for (final c in widget.rows)
        ContactFilterInput(
          contactId: c.contactId,
          contactDisplayName: c.displayName,
          devicePeerIds: [for (final d in c.deviceRows) d.peerId],
          deviceDisplayNames: [for (final d in c.deviceRows) d.displayName],
        ),
    ];
    try {
      final filtered = await nodeApi.filterContacts(
        contacts: inputs,
        query: _query,
      );
      final keep = {for (final f in filtered) f.contactId};
      return widget.rows.where((c) => keep.contains(c.contactId)).toList();
    } catch (_) {
      return _visibleRowsLocal();
    }
  }

  /// Display name, with a ` ×N` device-count suffix when the contact spans
  /// multiple bound devices (mirrors the TUI render-only suffix).
  String _label(MobileContactRow c) => c.deviceCount.toInt() > 1
      ? '${c.displayName} \u00d7${c.deviceCount}'
      : c.displayName;

  bool _isMuted(String peerId) => widget.blockedPeerIds.contains(peerId);

  /// A contact row is muted only when **every** bound device is muted; a
  /// partially muted contact marks its device sub-rows instead (TUI parity).
  bool _contactIsMuted(MobileContactRow c) =>
      c.deviceRows.isNotEmpty && c.deviceRows.every((d) => _isMuted(d.peerId));

  /// The muted marker for a row (nothing when the row isn't muted).
  Widget _mutedMarker(String keySuffix, bool muted) {
    if (!muted) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(right: 4),
      child: Tooltip(
        message: 'Muted',
        child: Icon(Icons.block, key: Key('muted-$keySuffix'), size: 16),
      ),
    );
  }

  @override
  void initState() {
    super.initState();
    unawaited(_resort());
    unawaited(_loadEmptyLabels());
  }

  Future<void> _loadEmptyLabels() async {
    try {
      final empty = await nodeApi.contactsEmptyPlaceholder(searchActive: false);
      final noMatch = await nodeApi.contactsEmptyPlaceholder(
        searchActive: true,
      );
      final noFriends = await nodeApi.noFriendsYetPlaceholder();
      final noPending = await nodeApi.noPendingFriendRequestsPlaceholder();
      final noDiscovered = await nodeApi.noDiscoveredPeersPlaceholder();
      if (!mounted) return;
      setState(() {
        _emptyLabel = empty;
        _noMatchLabel = noMatch;
        _noFriendsLabel = noFriends;
        _noPendingRequestsLabel = noPending;
        _noDiscoveredLabel = noDiscovered;
      });
    } catch (_) {
      // Keep fallback labels.
    }
  }

  Future<String> _friendsLabel(int count) {
    if (_friendsLabelCount == count && _friendsLabelFuture != null) {
      return _friendsLabelFuture!;
    }
    _friendsLabelCount = count;
    return _friendsLabelFuture = nodeApi.friendsSectionLabel(count: count);
  }

  Future<String> _requestsLabel(int count) {
    if (_requestsLabelCount == count && _requestsLabelFuture != null) {
      return _requestsLabelFuture!;
    }
    _requestsLabelCount = count;
    return _requestsLabelFuture = nodeApi.friendRequestsSectionLabel(
      count: count,
    );
  }

  Future<String> _discoveredLabel(int count) {
    if (_discoveredLabelCount == count && _discoveredLabelFuture != null) {
      return _discoveredLabelFuture!;
    }
    _discoveredLabelCount = count;
    return _discoveredLabelFuture = nodeApi.discoveredPeersSectionLabel(
      count: count,
    );
  }

  @override
  void didUpdateWidget(covariant ContactList oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.rows, widget.rows)) {
      unawaited(_resort());
    }
  }

  void _toggleExpand(String contactId) {
    setState(() {
      if (!_expanded.remove(contactId)) {
        _expanded.add(contactId);
      }
    });
  }

  Widget _expandButton(MobileContactRow c) {
    final expanded = _expanded.contains(c.contactId);
    final chevron = Icon(
      expanded ? Icons.keyboard_arrow_down : Icons.keyboard_arrow_right,
      size: 20,
    );
    return Padding(
      padding: const EdgeInsets.only(right: 4),
      child: InkWell(
        key: Key('expand-${c.contactId}'),
        onTap: () => _toggleExpand(c.contactId),
        child: Tooltip(
          message: expanded ? 'Collapse' : 'Expand',
          child: chevron,
        ),
      ),
    );
  }

  /// Open the owner-side nickname dialog and refresh through [onSave] on a
  /// successful write. Rust owns validation and display-name resolution; this
  /// widget only collects the text and reports failures.
  Future<void> _editContactNickname(
    MobileContactRow contact,
    Future<void> Function(String? nickname) onSave,
  ) async {
    final saved = await showDialog<bool>(
      context: context,
      builder: (_) => _ContactNicknameDialog(onSave: onSave),
    );
    if (saved == true && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Contact nickname updated.')),
      );
    }
  }

  Widget _actionButtons(
    String keyPrefix,
    MobileContactRow c,
    MobileContactDevice device, {
    Future<void> Function(String? nickname)? onEditNickname,
  }) {
    Widget compactButton({
      required Key key,
      required IconData icon,
      required String tooltip,
      required VoidCallback onPressed,
    }) {
      return IconButton(
        key: key,
        icon: Icon(icon, size: 20),
        tooltip: tooltip,
        onPressed: onPressed,
        visualDensity: VisualDensity.compact,
        padding: EdgeInsets.zero,
        constraints: const BoxConstraints(minWidth: 32, minHeight: 32),
      );
    }

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        compactButton(
          key: Key('info-$keyPrefix'),
          icon: Icons.info_outline,
          tooltip: 'Peer info',
          onPressed: () => widget.onOpenInfo(c, device),
        ),
        compactButton(
          key: Key('dm-$keyPrefix'),
          icon: Icons.chat,
          tooltip: 'Direct message',
          onPressed: () => widget.onOpenDm(c, device),
        ),
        if (onEditNickname != null)
          compactButton(
            key: Key('edit-contact-nickname-${c.contactId}'),
            icon: Icons.edit,
            tooltip: 'Set contact nickname',
            onPressed: () => _editContactNickname(c, onEditNickname),
          ),
        if (widget.onLinkDevice != null)
          compactButton(
            key: Key('link-$keyPrefix'),
            icon: Icons.person_add_alt_1,
            tooltip: 'Send device intro',
            onPressed: () => widget.onLinkDevice!(device),
          ),
        if (widget.onCallDevice != null)
          compactButton(
            key: Key('call-$keyPrefix'),
            icon: Icons.phone,
            tooltip: 'Call',
            onPressed: () => widget.onCallDevice!(device),
          ),
      ],
    );
  }

  List<int> _visibleColumns(double width) {
    if (width >= 800) return const [0, 1, 2, 3, 4];
    if (width >= 560) return const [0, 1, 2, 3];
    return const [0, 1, 3];
  }

  DataRow _contactRow(MobileContactRow c, List<int> visibleColumns) {
    final cells = <DataCell>[];
    for (final col in visibleColumns) {
      switch (col) {
        case 0:
          cells.add(
            DataCell(
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  _mutedMarker('contact-${c.contactId}', _contactIsMuted(c)),
                  if (c.deviceCount.toInt() > 1) _expandButton(c),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 220),
                    child: Text(_label(c), overflow: TextOverflow.ellipsis),
                  ),
                ],
              ),
            ),
          );
        case 1:
          cells.add(DataCell(Text('${_dmCount(c)}')));
        case 2:
          cells.add(DataCell(Text('${_broadcastCount(c)}')));
        case 3:
          cells.add(DataCell(Text(c.lastSeen)));
        case 4:
          cells.add(DataCell(Text(c.firstSeen)));
      }
    }
    cells.add(
      DataCell(
        _actionButtons(
          '${c.contactId}.best',
          c,
          c.deviceRows.first,
          // Only another bound user has an owner-side override; device rows
          // and this install's own user never receive the action (the Rust
          // writer rejects both).
          onEditNickname:
              c.isUser &&
                  c.contactId != widget.ownUserId &&
                  widget.onEditContactNickname != null
              ? (nickname) => widget.onEditContactNickname!(c, nickname)
              : null,
        ),
      ),
    );
    return DataRow(key: ValueKey('contact-row-${c.contactId}'), cells: cells);
  }

  DataRow _deviceRow(
    MobileContactRow c,
    MobileContactDevice d,
    List<int> visibleColumns,
  ) {
    final cells = <DataCell>[];
    for (final col in visibleColumns) {
      switch (col) {
        case 0:
          cells.add(
            DataCell(
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const SizedBox(width: 24),
                  _mutedMarker(d.peerId, _isMuted(d.peerId)),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 196),
                    child: Text(d.displayName, overflow: TextOverflow.ellipsis),
                  ),
                ],
              ),
            ),
          );
        case 1:
          cells.add(const DataCell(Text(_kDeviceStatPlaceholder)));
        case 2:
          cells.add(const DataCell(Text(_kDeviceStatPlaceholder)));
        case 3:
          cells.add(DataCell(Text(d.lastSeen)));
        case 4:
          cells.add(DataCell(Text(d.firstSeen)));
      }
    }
    cells.add(DataCell(_actionButtons(d.peerId, c, d)));
    return DataRow(key: ValueKey('device-row-${d.peerId}'), cells: cells);
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  /// Identity of the current sort inputs: the rows list identity + shape +
  /// the sort params. Cache hits render synchronously; misses re-sort
  /// off-band and swap in via setState.
  String get _sortKey =>
      '${identityHashCode(widget.rows)}:${widget.rows.length}:'
      '$_query:$_sortColumn:$_ascending';

  Future<List<MobileContactRow>> _computeSorted() async {
    final visible = await _visibleRows();
    final rows = visible
        .map(
          (c) => ContactSortInput(
            contactId: c.contactId,
            displayName: c.displayName,
            lastSeen: c.lastSeen,
            firstSeen: c.firstSeen,
            // Pass the Rust-side i64 values straight through (an int round
            // trip would not survive the web build's BigInt mapping).
            dmCount: c.dmCount,
            broadcastSentToPeer: c.broadcastSentToPeer,
          ),
        )
        .toList();
    final sorted = await _runSort(rows);
    final byId = {for (final r in visible) r.contactId: r};
    return [for (final row in sorted) byId[row.contactId]!];
  }

  Future<List<ContactSortInput>> _runSort(List<ContactSortInput> rows) {
    final override = widget.sortOverride;
    if (override != null) {
      return Future<List<ContactSortInput>>.value(
        override(rows, _sortColumn, _ascending),
      );
    }
    return nodeApi.sortContacts(
      contacts: rows,
      sortColumn: _sortColumn,
      ascending: _ascending,
    );
  }

  Future<void> _resort() async {
    final key = _sortKey;
    if (key == _sortedCacheKey && _sortedCache != null) return;
    final sorted = await _computeSorted();
    // Drop superseded results (a newer sort started while this one was in
    // flight); the newer call lands the then-current ordering.
    if (!mounted || key != _sortKey) return;
    setState(() {
      _sortedCache = sorted;
      _sortedCacheKey = key;
    });
  }

  void _sort(int column, bool ascending) {
    setState(() {
      _sortColumn = column;
      _ascending = ascending;
    });
    unawaited(_resort());
  }

  void _onQueryChanged(String value) {
    setState(() => _query = value);
    unawaited(_resort());
  }

  @override
  Widget build(BuildContext context) {
    final sorted = _sortedCache ?? _visibleRowsLocal();
    final friends = sorted.where((c) => c.isUser).toList();
    final discovered = sorted.where((c) => !c.isUser).toList();
    final hasRequests = widget.pendingFriendRequests.isNotEmpty;
    final hasAny = friends.isNotEmpty || discovered.isNotEmpty || hasRequests;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _header(context, sorted.length),
        Expanded(
          child: !hasAny
              ? _emptyState()
              : ListView(
                  children: [
                    _sectionHeader(
                      context,
                      _friendsLabel(friends.length),
                      'Friends (${friends.length})',
                    ),
                    if (friends.isEmpty)
                      _sectionEmpty(_noFriendsLabel)
                    else
                      _contactsTable(friends),
                    _sectionHeader(
                      context,
                      _requestsLabel(widget.pendingFriendRequests.length),
                      'Friend requests (${widget.pendingFriendRequests.length})',
                    ),
                    if (!hasRequests)
                      _sectionEmpty(_noPendingRequestsLabel)
                    else
                      ...widget.pendingFriendRequests.map(_friendRequestRow),
                    _sectionHeader(
                      context,
                      _discoveredLabel(discovered.length),
                      'Discovered peers (${discovered.length})',
                    ),
                    if (discovered.isEmpty)
                      _sectionEmpty(_noDiscoveredLabel)
                    else
                      _contactsTable(discovered),
                  ],
                ),
        ),
      ],
    );
  }

  Widget _sectionHeader(
    BuildContext context,
    Future<String> future,
    String fallback,
  ) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 6),
      child: FutureBuilder<String>(
        future: future,
        builder: (context, snapshot) => Text(
          snapshot.data ?? fallback,
          style: Theme.of(
            context,
          ).textTheme.titleSmall?.copyWith(fontWeight: FontWeight.w600),
        ),
      ),
    );
  }

  Widget _sectionEmpty(String text) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      child: Text(text, style: TextStyle(color: Colors.grey[500])),
    );
  }

  Widget _friendRequestRow(PendingFriendRequestView req) {
    final respond = widget.onRespondFriendRequest;
    return Card(
      key: Key('friend-request-${req.requestId}'),
      margin: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(req.notice),
            const SizedBox(height: 4),
            Text(
              req.responder,
              style: TextStyle(fontSize: 12, color: Colors.grey[600]),
            ),
            const SizedBox(height: 8),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                TextButton(
                  key: Key('friend-request-decline-${req.requestId}'),
                  onPressed: respond == null
                      ? null
                      : () => respond(req.requestId, req.responder, false),
                  child: const Text('Decline'),
                ),
                const SizedBox(width: 8),
                FilledButton(
                  key: Key('friend-request-accept-${req.requestId}'),
                  onPressed: respond == null
                      ? null
                      : () => respond(req.requestId, req.responder, true),
                  child: const Text('Accept'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _header(BuildContext context, int visibleCount) {
    final cs = Theme.of(context).colorScheme;
    return Container(
      color: cs.primaryContainer,
      child: SafeArea(
        bottom: false,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
          child: LayoutBuilder(
            builder: (context, constraints) {
              final narrow = constraints.maxWidth < 520;
              final title = Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const Icon(Icons.people, size: 20),
                  const SizedBox(width: 8),
                  Flexible(
                    child: Text(
                      _query.isEmpty
                          ? 'Contacts (${widget.rows.length})'
                          : 'Contacts ($visibleCount/${widget.rows.length})',
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        color: cs.onPrimaryContainer,
                      ),
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ],
              );
              final search = SizedBox(
                width: narrow ? constraints.maxWidth : 220,
                child: _searchField(cs),
              );
              if (narrow) {
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [title, const SizedBox(height: 8), search],
                );
              }
              return Row(children: [title, const Spacer(), search]);
            },
          ),
        ),
      ),
    );
  }

  Widget _searchField(ColorScheme cs) {
    return TextField(
      key: const Key('contacts-search'),
      controller: _searchController,
      onChanged: _onQueryChanged,
      decoration: InputDecoration(
        isDense: true,
        hintText: 'Search contacts',
        prefixIcon: const Icon(Icons.search, size: 18),
        suffixIcon: _query.isEmpty ? null : _clearSearchButton(),
        filled: true,
        fillColor: cs.surface,
        border: const OutlineInputBorder(),
      ),
    );
  }

  Widget _clearSearchButton() {
    return IconButton(
      key: const Key('contacts-search-clear'),
      icon: const Icon(Icons.close, size: 18),
      tooltip: 'Clear search',
      onPressed: () {
        _searchController.clear();
        _onQueryChanged('');
      },
    );
  }

  Widget _emptyState() {
    return Center(
      child: Text(
        _query.isEmpty ? _emptyLabel : _noMatchLabel,
        style: TextStyle(color: Colors.grey[500]),
      ),
    );
  }

  DataColumn _column(int col, String label) =>
      DataColumn(label: Text(label), onSort: _sort);

  Widget _contactsTable(List<MobileContactRow> sorted) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final visibleColumns = _visibleColumns(constraints.maxWidth);
        final sortIndex = visibleColumns.indexOf(_sortColumn);
        final columnLabels = <int, String>{
          0: 'Name',
          1: 'DMs',
          2: 'Broadcasts',
          3: 'Last seen',
          4: 'First seen',
        };
        return SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: ConstrainedBox(
            constraints: BoxConstraints(minWidth: constraints.maxWidth),
            child: DataTable(
              sortColumnIndex: sortIndex == -1 ? null : sortIndex,
              sortAscending: _ascending,
              columnSpacing: constraints.maxWidth < 560 ? 20 : null,
              horizontalMargin: constraints.maxWidth < 560 ? 12 : null,
              columns: [
                for (final col in visibleColumns)
                  _column(col, columnLabels[col]!),
                const DataColumn(label: Text('')),
              ],
              rows: [
                for (final c in sorted) ...[
                  _contactRow(c, visibleColumns),
                  if (_expanded.contains(c.contactId))
                    for (final d in c.deviceRows)
                      _deviceRow(c, d, visibleColumns),
                ],
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Modal editor for the owner-side nickname override of a user contact.
///
/// Validation and display-name resolution stay in Rust: this dialog only
/// collects trimmed text (empty means clear), calls [onSave], and surfaces a
/// rejection inline without closing the dialog so the text can be corrected.
class _ContactNicknameDialog extends StatefulWidget {
  const _ContactNicknameDialog({required this.onSave});

  /// Called with the trimmed nickname, or `null` for a clear request (either
  /// the Clear action or an empty Save). Throws when Rust rejects the write.
  final Future<void> Function(String? nickname) onSave;

  @override
  State<_ContactNicknameDialog> createState() => _ContactNicknameDialogState();
}

class _ContactNicknameDialogState extends State<_ContactNicknameDialog> {
  final TextEditingController _controller = TextEditingController();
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

  Future<void> _submit(String? nickname) async {
    if (_submitting) return;
    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      await widget.onSave(nickname);
      if (mounted) Navigator.of(context).pop(true);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _submitting = false;
        _error = 'Invalid nickname: $e';
      });
    }
  }

  void _submitFromField() {
    final text = _controller.text.trim();
    unawaited(_submit(text.isEmpty ? null : text));
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Set contact nickname'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(
            'Name shown for this contact on your device. Leave the field empty '
            'to use the default name.',
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('contact-nickname-field'),
            controller: _controller,
            autofocus: true,
            enabled: !_submitting,
            onChanged: _clearError,
            decoration: InputDecoration(
              labelText: 'Nickname',
              hintText: 'letters, digits and dashes',
              errorText: _error,
            ),
            onSubmitted: (_) {
              if (!_submitting) _submitFromField();
            },
          ),
        ],
      ),
      actions: [
        TextButton(
          key: const Key('contact-nickname-cancel'),
          onPressed: _submitting
              ? null
              : () => Navigator.of(context).pop(false),
          child: const Text('Cancel'),
        ),
        TextButton(
          key: const Key('contact-nickname-clear'),
          onPressed: _submitting ? null : () => _submit(null),
          child: const Text('Clear'),
        ),
        FilledButton(
          key: const Key('contact-nickname-save'),
          onPressed: _submitting ? null : _submitFromField,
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
