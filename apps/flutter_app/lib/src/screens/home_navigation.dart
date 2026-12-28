part of 'home.dart';

/// Navigation openers extracted from `_HomeScreenState` (extension methods
/// in the same library keep the private-name call sites unchanged).
extension _HomeNavigation on _HomeScreenState {
  /// Contact rows pass their best device ([MobileContactRow.deviceRows] is
  /// sorted by the canonical model, so the first device is the newest); device
  /// sub-rows pass the exact device the row represents.
  void _openPeerInfo(MobileContactRow contact, MobileContactDevice device) {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => PeerInfoScreen(
          peer: _deviceToPeer(device),
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 1,
          onCall: (p) => _startCallTo(p.peerId, p.displayName),
          onEditLocalNickname: _setPeerNickname,
          contact: contact,
          loadQuality: nodeApi.getPeerQuality,
          loadBlocked: peerIsBlocked,
          toggleBlock: _togglePeerBlock,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          onLinkDevice: (p) => _sendIntroToPeer(p.peerId, p.displayName),
          peerRows: _peerRows,
          contactRows: _contactRows,
          nameOriginResolver: _resolveNameOrigin,
        ),
      ),
    );
  }

  /// Place an outgoing call to a contact device: mint a fresh session id via
  /// the Rust `start_call` binding and open the call screen in its `calling`
  /// phase. A no-op while a call is already active (one session at a time).
  Future<void> _startCall(MobileContactDevice device) async {
    await _startCallTo(device.peerId, device.displayName);
  }

  Future<void> _startCallTo(String peerId, String displayName) async {
    if (_activeCallId != null) return;
    try {
      final callId = await nodeApi.startCall(peerId: peerId);
      if (!mounted) return;
      _activeCallId = callId;
      await Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (_) => CallScreen(
            peerId: peerId,
            displayName: displayName,
            callId: callId,
            initialPhase: CallScreenPhase.calling,
            onNavigate: _navigateToTab,
            currentTab: 1,
          ),
        ),
      );
      if (mounted) _clearActiveCall();
    } catch (e) {
      final notice = await resolveNotice(
        () => nodeApi.callStartFailedNotice(error: e.toString()),
        fallback: 'Failed to start call: $e',
      );
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(notice)));
      }
    }
  }

  Future<void> _openDmChat(
    MobileContactRow contact,
    MobileContactDevice device,
  ) async {
    await Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => DmChatScreen(
          peer: _deviceToPeer(device),
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 1,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          peerRows: _peerRows,
          contactRows: _contactRows,
        ),
      ),
    );
    // The DM chat screen takes over the event sink while open; hand it back so
    // home keeps receiving broadcast/DM events after we return.
    if (mounted) setEventSink(_handleSwarmEvent);
  }

  /// Send our device-binding intro to a device so its account holder can bind
  /// us into their account (the primary "add my second device" direction: run
  /// this on the new device, targeting the account holder already in our
  /// roster). Confirms via a snackbar; errors surface inline.
  Future<void> _sendIntro(MobileContactDevice device) =>
      _sendIntroToPeer(device.peerId, device.displayName);

  /// Shared by the Contacts per-device button and the Peer Info action (both
  /// frontends expose the same "send my identity" affordance on either surface).
  Future<void> _sendIntroToPeer(String peerId, String displayName) async {
    final messenger = ScaffoldMessenger.maybeOf(context);
    try {
      await nodeApi.sendDeviceBindingIntro(peerId: peerId);
      final notice = await resolveNotice(
        () => nodeApi.deviceIntroSentNotice(label: displayName),
        fallback: 'Device intro sent to $displayName',
      );
      messenger?.showSnackBar(SnackBar(content: Text(notice)));
    } catch (e) {
      final notice = await resolveNotice(
        () => nodeApi.deviceIntroSendFailedNotice(error: e.toString()),
        fallback: 'Failed to send device intro: $e',
      );
      messenger?.showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  void _openGroupChat(MobileGroup group) {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => GroupChatScreen(
          group: group,
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 2,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          groupRows: _groupRows,
        ),
      ),
    ).then((_) {
      // The group chat screen hands the event sink back on pop; also refresh
      // the group list so member counts reflect what was seen while open.
      if (mounted) {
        setEventSink(_handleSwarmEvent);
        _refreshGroups();
      }
    });
  }

  /// Open the share list from Settings. Discovery, detail loaders, grant
  /// editor and network actions all come from the active `NodeApi`, so this
  /// works unchanged over FRB and over the browser's JSON transport.
  void _openShares() {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ShareListScreen(
          shares: _shares,
          shareRows: _shareRows,
          notice: _shareNotice,
          discoveredOffersAvailable: _hasDiscoveredOffers,
          onOpenShare: _openShareDetail,
          onCreateShare: _createShare,
          onDiscoverShares: _openShareDiscovery,
          onNavigate: _navigateToTab,
          currentTab: 4,
        ),
      ),
    ).then((_) {
      if (mounted) _refreshShares();
    });
  }

  /// Create an empty private share, mirroring the TUI's `c` action: no local
  /// root and no anonymous writes. Rust validates the name and resolves the
  /// owner, so both transports produce the same share; the caller's dialog
  /// surfaces any error for correction. The refreshed list shows the new row.
  Future<void> _createShare(String name) async {
    await nodeApi.createShare(
      params: CreateShareParams(
        name: name,
        kind: 'private',
        publicWrite: false,
        localRoot: null,
      ),
    );
    await _refreshShares();
  }

  /// Delete a share locally. Rust removes only the share metadata and grants;
  /// the bound folder and content-addressed blobs stay on disk. The detail
  /// route pops after this succeeds and its completion refreshes both Home and
  /// the list route's notifier.
  Future<void> _deleteShare(String shareId) => nodeApi.deleteShare(shareId);

  /// Bind or clear a share's local folder. Rust canonicalises the path; Home
  /// only refreshes the canonical list so both the list and detail routes show
  /// the row returned by the store.
  Future<MobileShare> _bindShare(String shareId, String? root) async {
    await nodeApi.bindShare(
      params: BindShareParams(shareId: shareId, localRoot: root),
    );
    return _reloadedShare(shareId);
  }

  /// Walk the already-bound folder in Rust, storing blobs and bumping the
  /// manifest revision. Snapshotting never happens in Dart.
  Future<MobileShare> _snapshotShare(String shareId, String root) async {
    await nodeApi.snapshotShare(shareId: shareId, root: root);
    return _reloadedShare(shareId);
  }

  /// Add explicit local files through Rust's canonical share path validator and
  /// manifest store. The picker is native-only; web rejects server-local paths.
  Future<ShareManifest> _addFilesToShare(
    String shareId,
    List<String> paths, {
    bool allowSymlinks = false,
  }) async {
    final manifest = await nodeApi.addFilesToShare(
      shareId: shareId,
      paths: paths,
      allowSymlinks: allowSymlinks,
    );
    await _refreshShares();
    return manifest;
  }

  Future<MobileShare> _reloadedShare(String shareId) async {
    await _refreshShares();
    final share = await nodeApi.getShare(shareId);
    if (share == null) throw StateError('share $shareId disappeared');
    return share;
  }

  /// Open peer-share discovery. Clearing here (rather than after the request)
  /// avoids wiping offers that arrive while the queue call is still in flight.
  void _openShareDiscovery() {
    _discoveredShares.value = const [];
    _hasDiscoveredOffers.value = false;
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ValueListenableBuilder<List<String>>(
          valueListenable: _sharePeerIds,
          builder: (context, peerIds, _) => ShareDiscoveryScreen(
            peerIds: peerIds,
            offers: _discoveredShares,
            onDiscover: _discoverPeerShares,
            onAccept: _acceptDiscoveredShare,
            onNavigate: _navigateToTab,
            currentTab: 4,
          ),
        ),
      ),
    );
  }

  Future<void> _discoverPeerShares(String peerId) =>
      nodeApi.requestPeerShares(peerId);

  /// Accepting an offer only materialises a local stub; Rust still enforces
  /// ACLs when the manifest is fetched. Drop the accepted row and reload the
  /// list so the user lands back on the local share list with the new entry.
  Future<void> _acceptDiscoveredShare(DiscoveredShare discovered) async {
    await nodeApi.acceptShareOffer(offer: discovered.offer);
    _discoveredShares.value = _discoveredShares.value
        .where(
          (entry) =>
              entry.peerId != discovered.peerId ||
              entry.offer.shareId != discovered.offer.shareId,
        )
        .toList();
    _hasDiscoveredOffers.value = _discoveredShares.value.isNotEmpty;
    await _refreshShares();
  }

  void _openShareDetail(MobileShare share) {
    final nativeFolders = !nodeApi.isRemoteTransport;
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ValueListenableBuilder<List<String>>(
          valueListenable: _sharePeerIds,
          builder: (context, peerIds, _) => ShareDetailScreen(
            share: share,
            shareRows: _shareRows,
            notice: _shareNotice,
            loadManifest: nodeApi.loadShareManifest,
            loadGrants: nodeApi.listShareGrants,
            ownUserId: _ownUserId,
            onSetVisibility: (shareId, kind, publicWrite) =>
                nodeApi.setShareVisibility(
                  shareId: shareId,
                  kind: kind,
                  publicWrite: publicWrite,
                ),
            onSetGrant: (shareId, userId, mode) => nodeApi.setShareGrant(
              shareId: shareId,
              userId: userId,
              mode: mode,
            ),
            onRemoveGrant: (shareId, userId) =>
                nodeApi.removeShareGrant(shareId: shareId, userId: userId),
            onDeleteShare: _deleteShare,
            onBindShare: nativeFolders ? _bindShare : null,
            onSnapshotShare: nativeFolders ? _snapshotShare : null,
            onAddFiles: nativeFolders ? _addFilesToShare : null,
            onUploadFile: !nativeFolders
                ? (shareId, attachment) => nodeApi.addUploadedFileToShare(
                    shareId: shareId,
                    fileId: attachment.fileId,
                    path: attachment.name,
                    mime: attachment.mime,
                  )
                : null,
            pickDirectory: nativeFolders ? pickDirectoryOverride : null,
            pickFiles: nativeFolders ? pickFilesOverride : null,
            peerIds: peerIds,
            onRequestManifest: (shareId, peerId) =>
                nodeApi.requestShareManifest(peerId: peerId, shareId: shareId),
            onReadvertise: (shareId, peerId) =>
                nodeApi.readvertiseShare(shareId: shareId, peerId: peerId),
            onReviseManifest: (shareId, removedPaths) =>
                nodeApi.reviseShareManifestForDeletion(
                  params: ReviseShareManifestForDeletionParams(
                    shareId: shareId,
                    removedPaths: removedPaths,
                  ),
                ),
            onRenameManifest: (shareId, oldPath, newPath) =>
                nodeApi.reviseShareManifestForRename(
                  params: RenameShareManifestEntryParams(
                    shareId: shareId,
                    oldPath: oldPath,
                    newPath: newPath,
                  ),
                ),
            onPublish: (peerId, baseRevision, manifest) =>
                nodeApi.publishShareSnapshot(
                  peerId: peerId,
                  baseRevision: shareRevisionToPlatformInt64(baseRevision),
                  manifest: manifest,
                ),
            onNavigate: _navigateToTab,
            currentTab: 4,
          ),
        ),
      ),
    ).then((_) {
      // A confirmed delete pops itself; refresh before the list route is
      // revealed so its notifier shows the canonical store without a stale row.
      if (mounted) _refreshShares();
    });
  }

  // A broadcast bubble's body opens the signed sender, never the relay. Own
  // rows carry no device id and have no peer-info target.
  void _openBroadcastMessagePeerInfo(ChatMessage message) {
    final peerId = message.peerId;
    if (peerId != null) _openPeerInfoForPeerId(peerId);
  }

  // Open the info page for the sender of a broadcast message. If the peer
  // isn't in the discovered list yet, synthesize a record from what we know.
  void _openPeerInfoForPeerId(String peerId) {
    final known = _peers.where((p) => p.peerId == peerId).firstOrNull;
    final record =
        known ??
        MobilePeerRecord(
          peerId: peerId,
          firstSeen: '',
          lastSeen: '',
          nickname: null,
          localNickname: null,
          displayName: peerId,
        );
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => PeerInfoScreen(
          peer: record,
          serviceRunning: _serviceRunning,
          onNavigate: _navigateToTab,
          currentTab: 0,
          onCall: (p) => _startCallTo(p.peerId, p.displayName),
          onEditLocalNickname: _setPeerNickname,
          contact: _contactForPeer(peerId),
          loadQuality: nodeApi.getPeerQuality,
          loadBlocked: peerIsBlocked,
          toggleBlock: _togglePeerBlock,
          onOpenPeerInfo: _openPeerInfoForPeerId,
          onLinkDevice: (p) => _sendIntroToPeer(p.peerId, p.displayName),
          nameOriginResolver: _resolveNameOrigin,
          peerRows: _peerRows,
          contactRows: _contactRows,
        ),
      ),
    );
  }
}
