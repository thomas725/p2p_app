part of 'dm_chat.dart';

/// Location-sharing actions extracted from `_DmChatScreenState`.
extension _DmChatLocation on _DmChatScreenState {
  void _onLocationLinkError(String message) => _showSnack(message);

  void _reportLocationError(String message) {
    if (mounted) _mutate(() => _locationError = message);
    _showSnack(message);
  }

  /// Open the share dialog. Rust supplies defaults and recipients; the dialog
  /// returns only the user's choices, and the controller created here owns the
  /// live session for as long as this DM screen is open.
  Future<void> _openLocationShare() async {
    final adapter = (widget.locationAdapterFactory ?? createLocationAdapter)();
    final active = _locationSession;
    await showDialog<LocationShareConfig>(
      context: context,
      builder: (_) => LocationShareDialog(
        adapter: adapter,
        loadDefaults: nodeApi.getLocationDefaults,
        saveDefaults: (input) => nodeApi.setLocationDefaults(input: input),
        loadRecipients: nodeApi.listLocationRecipients,
        onOnce: (config) => _startLocation(config, adapter, once: true),
        onStart: (config) => _startLocation(config, adapter, once: false),
        onStop: _stopLocation,
        active: active?.active ?? false,
        activeLabel: active == null
            ? null
            : 'Sharing location · sample ${active.sequence}',
      ),
    );
    // A dialog cancelled without adopting the adapter must release it.
    if (!identical(_sessionAdapter, adapter)) unawaited(adapter.close());
  }

  Future<void> _startLocation(
    LocationShareConfig config,
    LocationAdapter adapter, {
    required bool once,
  }) async {
    late final LocationSessionController session;
    session = LocationSessionController(
      api: nodeApi,
      adapter: adapter,
      config: config,
      onError: _reportLocationError,
      onSent: (_) {
        if (!identical(_locationSession, session) || !mounted) return;
        _mutate(() => _locationSequence = session.sequence);
      },
      onFinished: () {
        if (!identical(_locationSession, session) || !mounted) return;
        _mutate(() {
          _locationSession = null;
          _sessionAdapter = null;
        });
      },
    );
    _mutate(() {
      _locationSession?.dispose();
      _locationSession = session;
      _sessionAdapter = adapter;
      _locationSequence = 0;
      _locationError = null;
    });
    if (once) {
      await session.startOnce();
    } else {
      await session.startContinued();
    }
    if (mounted) _mutate(() => _locationSequence = session.sequence);
  }

  Future<void> _stopLocation() async {
    final session = _locationSession;
    if (session == null) return;
    await session.stop();
    if (mounted) _mutate(() {});
  }

  /// Open this sender's device-scoped track. The DM partner is never resolved
  /// through a user/contact: the stable device id is the only key Rust needs.
  void _openLocationTrack() {
    Navigator.push(
      context,
      MaterialPageRoute<void>(
        builder: (_) => LocationTrackScreen(
          peerId: _peerId,
          deviceLabel: _peer.displayName,
        ),
      ),
    );
  }
}
