part of 'home.dart';

/// Swarm event handling extracted from `_HomeScreenState`.
extension _HomeSwarmEvents on _HomeScreenState {
  void _handleSwarmEvent(SwarmEventJson event) {
    if (!mounted) return;
    switch (event.eventType) {
      case 'broadcast':
        if (event.content != null && event.peerId != null) {
          _saveIncomingBroadcast(
            event.content!,
            event.peerId!,
            event.nickname,
            event.latency,
            msgId: event.msgId,
            replyTo: event.replyTo,
            attachment: event.attachment,
            encrypted: event.encrypted,
          );
        } else if (event.nickname != null) {
          // A nickname without a message still updates the display name.
          _refreshRoster();
        }
        break;
      case 'dm':
        // Persist incoming DMs for history. They must never be appended to the
        // broadcast chat; an open DmChatScreen owns the event sink and persists
        // its own messages, so this path only runs while no DM screen is open.
        if (event.content != null && event.peerId != null) {
          _persistIncomingDm(
            event.content!,
            event.peerId!,
            event.nickname,
            event.latency,
            msgId: event.msgId,
            replyTo: event.replyTo,
            attachment: event.attachment,
            encrypted: event.encrypted,
          );
        } else if (event.nickname != null) {
          // A nickname without a message still updates the display name.
          _refreshRoster();
        }
        break;
      case 'group_message':
        // Incoming group messages are persisted by the Rust swarm handler; a
        // new message means the group's member set may have changed, so refresh
        // the list (counts stay in sync even when no group chat is open).
        _refreshGroups();
        break;
      case 'group_invite':
        // Accept incoming group invites (record local membership + subscribe),
        // mirroring the TUI's auto-accept behavior, then surface the group.
        if (event.groupId != null) {
          _acceptInvite(event.groupId!);
        }
        break;
      // Updated/rejected events mutate persisted rows in Rust, so the UI just
      // reloads. An offer is different: nothing is persisted until the user
      // accepts it, so Home keeps it for the discovery route. The notice is
      // rendered in Rust and shown verbatim by an open File shares route.
      case 'share_offered':
        _recordShareNotice(event);
        _recordDiscoveredOffer(event);
        _refreshShares();
        break;
      case 'share_updated':
      case 'share_rejected':
        _recordShareNotice(event);
        _refreshShares();
        break;
      case 'device_binding_intro':
        // A peer advertises its device for binding into our account. Prompt
        // the account holder; only an explicit Allow mints the claim.
        if (event.peerId != null && event.devicePubkey != null) {
          _handleDeviceBindingIntro(event.peerId!, event.devicePubkey!);
        }
        break;
      case 'device_binding_received':
        // Our account gained a device (e.g. we accepted a peer's intro), so
        // the roster's user-grouping may have changed.
        _refreshRoster();
        _refreshIdentity();
        final notice = event.content;
        if (mounted && notice != null && notice.isNotEmpty) {
          ScaffoldMessenger.of(
            context,
          ).showSnackBar(SnackBar(content: Text(notice)));
        }
        break;
      case 'peer_connected':
        _mutate(() {
          if (event.peerId != null &&
              !_connectedPeerIds.contains(event.peerId!)) {
            _connectedPeerIds.add(event.peerId!);
          }
        });
        _refreshRoster();
        break;
      case 'peer_discovered':
        _refreshRoster();
        break;
      case 'peer_lookup_result':
        if (!mounted) break;
        // Rust owns the wording and the canonical dial decision. The query is
        // ephemeral: no roster write happens until an explicit friend request.
        // Rust fills `address` only when it found a dial candidate, so a failed
        // lookup can never leave a stale friend-request target behind.
        if (event.address != null && event.peerId != null) {
          _lastPeerLookup.value = event.peerId;
        } else {
          _lastPeerLookup.value = null;
        }
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(event.content ?? 'Peer lookup finished'),
            duration: const Duration(seconds: 3),
          ),
        );
        break;
      case 'friend_request_incoming':
        // Rust already verified the signature and stored the invite. The dialog
        // is the explicit consent step; no contact is persisted before it.
        if (event.requestId != null &&
            event.peerId != null &&
            !_pendingFriendRequests.containsKey(event.requestId!)) {
          final requestId = event.requestId!;
          final responder = event.peerId!;
          final notice =
              event.notice ?? event.content ?? 'Friend request received';
          _mutate(() {
            _pendingFriendRequests[requestId] = PendingFriendRequestView(
              requestId: requestId,
              responder: responder,
              notice: notice,
            );
          });
          unawaited(
            promptFriendRequest(
                  context,
                  requestId: requestId,
                  responder: responder,
                  notice: notice,
                  respond: _respondFriendRequest,
                  activeDismissers: _friendRequestDismissers,
                )
                .catchError((Object e) {
                  debugPrint('Failed to handle friend request: $e');
                  if (mounted) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      SnackBar(content: Text('Friend request failed: $e')),
                    );
                  }
                })
                .whenComplete(() {
                  _friendRequestDismissers.remove(requestId);
                }),
          );
        }
        break;
      case 'friend_request_resolved':
        final requestId = event.requestId;
        if (requestId != null) {
          _friendRequestDismissers.remove(requestId)?.call();
          _mutate(() => _pendingFriendRequests.remove(requestId));
        }
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(
                event.notice ?? event.content ?? 'Friend request resolved',
              ),
              duration: const Duration(seconds: 3),
            ),
          );
        }
        if (event.content == 'accept') {
          _refreshRoster();
        }
        break;
      case 'receipt':
        // A recipient acknowledged one of our messages: light up its delivery
        // tick in the broadcast chat (DMs are owned by DmChatScreen, which also
        // watches receipts; history reloads read the flag from the DB).
        if (event.msgId != null) {
          _markConfirmed(event.msgId!);
        }
        break;
      case 'reaction':
        // A reaction changed on a message this view may show. Rust owns the
        // aggregated chips; the event carries only the wire id.
        if (event.msgId != null) {
          unawaited(_applyReaction(event.msgId!));
        }
        break;
      case 'peer_disconnected':
        _mutate(() {
          if (event.peerId != null) {
            _connectedPeerIds.remove(event.peerId!);
          }
          // Rust mints the timestamp at close time and resolves the display
          // name from the canonical lookup, so use its DTO verbatim — never
          // assemble a clock or petname here.
          _lastConnection = event.lastConnection;
        });
        _refreshRoster();
        break;
      case 'listen_addr':
        if (event.address != null &&
            !_listenAddresses.contains(event.address)) {
          _mutate(() => _listenAddresses.add(event.address!));
        }
        _refreshNetworkDetails();
        break;
      // AutoNAT / DCUtR / relay reachability changed: the Rust snapshot is
      // authoritative, so just re-poll it for the Settings view.
      case 'external_address':
      case 'nat_status':
      case 'hole_punch':
        _refreshNetworkDetails();
        break;
      case 'call_invite':
        // An incoming call ring: open the call screen (or implicitly decline
        // while another call is already active — one session at a time).
        if (event.peerId != null && event.content != null) {
          _handleCallInvite(event.peerId!, event.content!);
        }
        break;
    }
    _syncLiveStatus();
  }
}
