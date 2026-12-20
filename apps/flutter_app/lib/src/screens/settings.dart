import 'dart:async' show unawaited;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/material.dart';
import 'package:flutter/services.dart' show Clipboard, ClipboardData;

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/connected.dart' show LastConnection;
import 'package:p2p_app_flutter/src/rust/mobile_api.dart' hide shortIdTail;
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/rust/net_diag.dart';
import 'package:p2p_app_flutter/src/rust/network_config.dart';
import 'package:p2p_app_flutter/src/rust/notifications.dart';
import 'package:p2p_app_flutter/src/rust/theme.dart';
import 'package:p2p_app_flutter/src/util/notifications.dart'
    show requestNotificationPermission, sendTestNotification;
import 'package:p2p_app_flutter/src/util/invite_qr_scanner.dart';
import 'package:p2p_app_flutter/src/util/text_prompt_dialog.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart'
    show resolveNotice, shortIdTail;
import 'package:p2p_app_flutter/src/util/theme.dart';
import 'package:qr_flutter/qr_flutter.dart';

/// Immutable snapshot of the live connection state shown on the Settings page.
///
/// Held in a [ValueNotifier] so the Settings page can repaint on connect/
/// disconnect events even while it is offscreen (it then reads the latest value
/// once it becomes visible again).
class LiveStatus {
  const LiveStatus({
    required this.connectedCount,
    required this.connectedPeerIds,
    required this.listenAddresses,
    this.lastConnection,
  });

  final int connectedCount;
  final List<String> connectedPeerIds;
  final List<String> listenAddresses;

  /// Single Rust-owned snapshot for the "Last connection lost" row. A live
  /// disconnect supplies the DTO minted at close time; after a restart Rust's
  /// DB-backed fallback supplies the same shape. Dart never formats a clock
  /// or resolves a petname itself.
  final LastConnection? lastConnection;
}

/// Rust-owned device ordering (peer ID, then bound-at), with the original
/// Dart mirror as a fallback when the in-process bridge is unavailable
/// (e.g. web/widget tests).
List<MobileDeviceInfo> _rustSortDevices(Iterable<MobileDeviceInfo> devices) {
  final list = devices.toList();
  try {
    return sortDevices(devices: list);
  } catch (_) {
    list.sort((a, b) {
      final byPeer = a.peerId.compareTo(b.peerId);
      return byPeer != 0 ? byPeer : a.boundAt.compareTo(b.boundAt);
    });
    return list;
  }
}

/// Rust-owned peer-ID ordering, with the original Dart mirror as a fallback.
List<String> _rustSortPeerIds(Iterable<String> peerIds) {
  final list = peerIds.toList();
  try {
    return sortPeerIds(peerIds: list);
  } catch (_) {
    list.sort();
    return list;
  }
}

/// Honest controls reference for the touch-first Flutter/Web UI.
///
/// This app installs no custom keyboard handlers, so the dialog describes the
/// on-screen actions that exist and the standard text-field Enter behavior.
/// The desktop TUI's real key bindings live in `KEYBOARD_SHORTCUTS.md`.
const Map<String, List<String>> _helpSections = {
  'Navigate': [
    'Tap a destination in the bottom navigation bar to switch tabs.',
    'Full-screen pages keep that bar; use the AppBar back arrow or system back to return.',
  ],
  'Chat': [
    'Type and press Enter to send. The paperclip attaches a file.',
    'Double-tap a message to select it, then Copy, Delete, Reply or Edit from the toolbar. Delete and Edit affect only your own sent messages on this device.',
    'Tap the add-reaction chip on a message to react, or an existing chip to toggle yours.',
    'Tap a sender name for Peer Info, an attachment chip to open the file, or the unread banner to jump to latest.',
    'In a DM, Share location sends a fix to your other bound devices; Track opens that sender’s map/GPX.',
  ],
  'Contacts': [
    'Use the chevron to expand a contact’s devices.',
    'Per-device buttons open Info, a direct message, device linking, or a call.',
    'Tap a column header to sort; type in Search to filter and use Clear to reset.',
  ],
  'Groups & calls': [
    'Tap a group to open its chat; use the overflow menu to leave.',
    'Accept, Decline, Cancel and Hang up are on-screen buttons.',
    'Device-binding requests show an explicit Allow / Decline dialog.',
  ],
  'Shares': [
    'Settings → File shares lists local shares; tap one for its grants and manifest files.',
    'Create an empty private share here, or discover peer offers and accept one.',
    'Refresh or re-advertise a manifest, and publish deletions here.',
    'On native installs, a share detail page can bind or clear its local '
        'folder and snapshot it into a new revision.',
  ],
  'Keyboard': [
    'No custom letter or Ctrl shortcuts are installed here.',
    'Standard text editing and clipboard keys work in text fields.',
    'The desktop TUI has its own bindings; press ? there for a compact table.',
  ],
};

/// Settings tab: node/service control, nickname editing, peer/network status,
/// and (Android) APK sharing.
class Settings extends StatefulWidget {
  const Settings({
    super.key,
    required this.liveStatus,
    required this.status,
    required this.serviceRunning,
    required this.onToggleService,
    required this.onShareApk,
    required this.isAndroid,
    required this.peers,
    required this.networkName,
    required this.onOpenPeerInfo,
    required this.userId,
    required this.devices,
    this.networkDetails,
    this.onOpenShares,
    this.shareCount = 0,
    this.lastPeerLookup,
  });

  final ValueNotifier<LiveStatus> liveStatus;
  final ValueNotifier<MobilePeerStatus?> status;
  final bool serviceRunning;
  final VoidCallback onToggleService;
  final VoidCallback onShareApk;
  final bool isAndroid;
  final List<MobilePeerRecord> peers;
  final String networkName;
  final void Function(String) onOpenPeerInfo;
  final String? userId;
  final List<MobileDeviceInfo> devices;

  /// Live network diagnostics pushed by [HomeScreen] (interfaces, AutoNAT/
  /// DCUtR reachability, relay reservations, DHT state). Optional so widget
  /// tests without a node keep compiling; when null the card is hidden.
  final ValueNotifier<NetworkDetails?>? networkDetails;

  /// Opens the read-only share list. Optional so Settings widget tests without
  /// a host node keep compiling; when null the entry is hidden.
  final VoidCallback? onOpenShares;

  /// Count shown on the share entry, refreshed by Home on share events.
  final int shareCount;

  /// Last peer whose lookup produced a dial candidate. When present, Settings
  /// offers an explicit signed friend request instead of silently adding it.
  final ValueNotifier<String?>? lastPeerLookup;

  @override
  State<Settings> createState() => _SettingsState();
}

class _SettingsState extends State<Settings> {
  String? _nickname;
  late LiveStatus _live;
  MobilePeerStatus? _statusData;
  String _networkSize = '';
  NetworkDetails? _network;
  List<NetworkPeer>? _networkPeers;
  String? _networkPeersError;
  String _dhtMode = 'public';
  bool _publicDhtAnyAddress = true;
  List<String> _publicDhtAddresses = const [];
  String _encryptionMode = 'identityDerived';
  bool _encryptionBusy = false;
  late final TextEditingController _publicDhtAddressController;
  late final TextEditingController _peerLookupController;
  AppTheme _theme = themeNotifier.value;
  NotificationSettings _notifications = const NotificationSettings(
    sound: true,
    desktop: false,
  );

  @override
  void initState() {
    super.initState();
    _publicDhtAddressController = TextEditingController();
    _peerLookupController = TextEditingController();
    _live = widget.liveStatus.value;
    _statusData = widget.status.value;
    _nickname = _statusData?.selfNickname;
    _network = widget.networkDetails?.value;
    widget.liveStatus.addListener(_onLive);
    widget.status.addListener(_onStatus);
    widget.networkDetails?.addListener(_onNetwork);
    themeNotifier.addListener(_onTheme);
    _refreshNetworkSize();
    _refreshNetworkPeers();
    _refreshLanOnly();
    _refreshPublicDht();
    _refreshEncryptionMode();
    _refreshNotifications();
  }

  /// Load the persisted notification channels. Best-effort: a transport error
  /// keeps the Rust defaults (sound on, desktop off).
  Future<void> _refreshNotifications() async {
    try {
      final settings = await nodeApi.getNotificationSettings();
      if (mounted) setState(() => _notifications = settings);
    } catch (e) {
      debugPrint('Failed to load notification settings: $e');
    }
  }

  /// Persist both notification channels in one round trip, reverting on error.
  Future<void> _setNotifications({
    required bool sound,
    required bool desktop,
  }) async {
    final previous = _notifications;
    setState(() {
      _notifications = NotificationSettings(sound: sound, desktop: desktop);
    });
    try {
      await nodeApi.setNotificationSettings(sound: sound, desktop: desktop);
      if (desktop && kIsWeb) {
        unawaited(requestNotificationPermission());
      }
    } catch (e) {
      if (!mounted) return;
      setState(() => _notifications = previous);
      final notice = await resolveNotice(
        () => nodeApi.settingsNotificationNotSavedNotice(error: e.toString()),
        fallback: 'Notification setting not saved: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  /// Load the persisted DHT/discovery mode. Best-effort.
  Future<void> _refreshLanOnly() async {
    try {
      final mode = await nodeApi.getDhtMode();
      if (mounted) setState(() => _dhtMode = mode);
    } catch (e) {
      debugPrint('Failed to load DHT mode: $e');
    }
  }

  /// Persist the DHT/discovery mode and apply it live when the node is running.
  Future<void> _setDhtMode(String mode) async {
    final previous = _dhtMode;
    setState(() => _dhtMode = mode);
    try {
      await nodeApi.setDhtMode(mode: mode);
    } catch (e) {
      if (!mounted) return;
      setState(() => _dhtMode = previous);
      final notice = await resolveNotice(
        () => nodeApi.settingsDhtModeNotSavedNotice(error: e.toString()),
        fallback: 'DHT mode not saved: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  /// Load the persisted public-DHT choice and address allow-list. Best-effort:
  /// a transport error keeps the safe "unset"/"any available" defaults.
  Future<void> _refreshEncryptionMode() async {
    if (!nodeApi.isRemoteTransport) return;
    try {
      final mode = await nodeApi.getDbEncryptionMode();
      if (mounted) setState(() => _encryptionMode = mode);
    } catch (_) {
      // best-effort; keep default
    }
  }

  Future<void> _setEncryptionMode(String mode) async {
    if (!nodeApi.isRemoteTransport) return;
    setState(() => _encryptionBusy = true);
    try {
      await nodeApi.setDbEncryptionMode(mode: mode, passphrase: null);
      if (mounted) {
        setState(() => _encryptionMode = mode);
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text(
              'Encryption mode saved. Restart the server to apply.',
            ),
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Failed to set encryption mode: $e')),
        );
      }
    } finally {
      if (mounted) setState(() => _encryptionBusy = false);
    }
  }

  Future<void> _refreshPublicDht() async {
    try {
      final mode = await nodeApi.getDhtMode();
      final addresses = await nodeApi.getPublicDhtAddresses();
      if (!mounted) {
        return;
      }
      setState(() {
        _dhtMode = mode;
        _publicDhtAddresses = List<String>.unmodifiable(addresses);
        _publicDhtAnyAddress = addresses.isEmpty;
        _publicDhtAddressController.text = addresses.join(', ');
      });
    } catch (e) {
      debugPrint('Failed to load public-DHT settings: $e');
    }
  }

  /// Non-loopback IPs from the live interface diagnostics, for the picker.
  List<String> _candidatePublicDhtIps() {
    final ips = <String>[];
    for (final interface in _network?.interfaces ?? const []) {
      for (final ip in [...interface.ipv4, ...interface.ipv6]) {
        if (!ip.startsWith('127.') && ip != '::1' && !ips.contains(ip)) {
          ips.add(ip);
        }
      }
    }
    return ips;
  }

  void _addPublicDhtIp(String ip) {
    final values = _publicDhtAddressController.text
        .split(RegExp(r'[,\s]+'))
        .where((value) => value.isNotEmpty)
        .toList();
    if (!values.contains(ip)) {
      values.add(ip);
    }
    _publicDhtAddressController.text = values.join(', ');
  }

  /// Persist either "any available" or the explicit IP list. Rust validates and
  /// canonicalises the list before writing it; Dart only splits the text.
  Future<void> _savePublicDhtAddresses({required bool anyAvailable}) async {
    final previousAddresses = _publicDhtAddresses;
    final previousAny = _publicDhtAnyAddress;
    final previousText = _publicDhtAddressController.text;
    final addresses = anyAvailable
        ? <String>[]
        : _publicDhtAddressController.text
              .split(RegExp(r'[,\s]+'))
              .where((value) => value.isNotEmpty)
              .toList();
    setState(() {
      _publicDhtAnyAddress = anyAvailable;
      _publicDhtAddresses = List<String>.unmodifiable(addresses);
      if (anyAvailable) {
        _publicDhtAddressController.clear();
      }
    });
    try {
      await nodeApi.setPublicDhtAddresses(addresses: addresses);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _publicDhtAnyAddress = previousAny;
        _publicDhtAddresses = previousAddresses;
        _publicDhtAddressController.text = previousText;
      });
      final notice = await resolveNotice(
        () => nodeApi.settingsDhtAddressesNotSavedNotice(error: e.toString()),
        fallback: 'DHT addresses not saved: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  @override
  void dispose() {
    _publicDhtAddressController.dispose();
    _peerLookupController.dispose();
    widget.liveStatus.removeListener(_onLive);
    widget.status.removeListener(_onStatus);
    widget.networkDetails?.removeListener(_onNetwork);
    themeNotifier.removeListener(_onTheme);
    super.dispose();
  }

  void _onNetwork() => setState(() => _network = widget.networkDetails?.value);

  void _onTheme() => setState(() => _theme = themeNotifier.value);

  /// Persist a theme choice through the shared notifier helper. Rust owns the
  /// palette; this only forwards the validated choice and shows errors.
  Future<void> _applyTheme({
    required bool dark,
    required String accentName,
  }) async {
    final error = await setTheme(dark: dark, accentName: accentName);
    if (error == null || !mounted) return;
    final notice = await resolveNotice(
      () => nodeApi.settingsThemeNotSavedNotice(error: error),
      fallback: 'Theme not saved: $error',
    );
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(notice)));
  }

  void _onLive() {
    setState(() => _live = widget.liveStatus.value);
    _refreshNetworkSize();
  }

  void _onStatus() => setState(() {
    _statusData = widget.status.value;
    _nickname = _statusData?.selfNickname;
  });

  /// Resolve the network-size label through the Rust binding so the Dart UI
  /// never re-derives the thresholds.
  Future<void> _refreshNetworkSize() async {
    try {
      final label = await nodeApi.networkSizeLabel(
        peerCount: _live.connectedPeerIds.length,
      );
      if (mounted && label != _networkSize) {
        setState(() => _networkSize = label);
      }
    } catch (e) {
      debugPrint('Failed to resolve network size: $e');
    }
  }

  /// Load the persisted bootstrap/relay list. Best-effort: a transport or DB
  /// error is rendered in the card instead of failing the page.
  Future<void> _refreshNetworkPeers() async {
    try {
      final peers = await nodeApi.listNetworkPeers();
      if (mounted) {
        setState(() {
          _networkPeers = peers;
          _networkPeersError = null;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _networkPeersError = '$e';
        });
      }
    }
  }

  Future<void> _addNetworkPeer() async {
    // Rust validates the multiaddr; a rejected row has no side effect. Reopen
    // the same editor with the text and error instead of dropping an invalid
    // paste, matching the TUI's keep-open rule.
    var kind = 'bootstrap';
    var prefill = '';
    String? error;
    while (true) {
      if (!mounted) return;
      final result = await showDialog<_NewNetworkPeer>(
        context: context,
        builder: (_) => _NetworkPeerDialog(
          initialKind: kind,
          initialAddress: prefill,
          errorText: error,
        ),
      );
      if (!mounted || result == null) {
        return;
      }
      try {
        await nodeApi.addNetworkPeer(
          kind: result.kind,
          multiaddr: result.multiaddr,
        );
        await _refreshNetworkPeers();
        if (!mounted) return;
        final savedNotice = await resolveNotice(
          nodeApi.networkPeerSavedNotice,
          fallback: 'Network peer saved — applies on the next node start',
        );
        if (!mounted) return;
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(savedNotice)));
        return;
      } catch (e) {
        kind = result.kind;
        prefill = result.multiaddr;
        final rawError = _errorText(e);
        error = await resolveNotice(
          () => nodeApi.networkPeerNotSavedNotice(error: rawError),
          fallback: rawError,
        );
      }
    }
  }

  Future<void> _removeNetworkPeer(NetworkPeer peer) async {
    final messenger = ScaffoldMessenger.of(context);
    try {
      await nodeApi.removeNetworkPeer(id: peer.id);
      await _refreshNetworkPeers();
    } catch (e) {
      final rawError = _errorText(e);
      final notice = await resolveNotice(
        () => nodeApi.networkPeerNotRemovedNotice(error: rawError),
        fallback: rawError,
      );
      messenger.showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  /// Show the in-app controls reference. Scrollable because the dialog is used
  /// on small phone screens as well as desktop/web.
  void _showHelp() {
    showDialog<void>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: const Text('Help / controls'),
        content: SizedBox(
          width: double.maxFinite,
          child: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                const Text(
                  'This app is touch-first. The terminal TUI has keyboard shortcuts.',
                ),
                for (final section in _helpSections.entries) ...[
                  const SizedBox(height: 12),
                  Text(
                    section.key,
                    style: Theme.of(dialogContext).textTheme.titleSmall,
                  ),
                  for (final line in section.value)
                    Padding(
                      padding: const EdgeInsets.only(top: 4),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Text('• '),
                          Expanded(child: Text(line)),
                        ],
                      ),
                    ),
                ],
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(),
            child: const Text('Close'),
          ),
        ],
      ),
    );
  }

  /// Rust returns plain Strings as errors; strip Dart's `Exception:` wrapper.
  static String _errorText(Object error) =>
      error is String ? error : '$error'.replaceFirst('Exception: ', '');

  @override
  Widget build(BuildContext context) {
    return SelectionArea(
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Text('Settings', style: Theme.of(context).textTheme.headlineMedium),
          const SizedBox(height: 16),
          ..._identitySection(context),
          ..._connectionSection(context),
          ..._discoverySection(context),
          ..._appearanceSection(context),
          ..._networkPeersSection(context),
          if (nodeApi.isRemoteTransport) ...[
            const SizedBox(height: 8),
            _encryptionModeCard(context),
          ],
          ..._serviceSection(context),
          ..._statusSection(context),
          ..._footerSection(context),
        ],
      ),
    );
  }

  List<Widget> _identitySection(BuildContext context) {
    final status = _statusData;
    final devices = _rustSortDevices(widget.devices);
    return [
      _nicknameCard(context),
      const SizedBox(height: 8),
      ..._deviceInfoSection(status),
      ..._accountSection(context, devices),
    ];
  }

  Widget _nicknameCard(BuildContext context) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Nickname', style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 8),
            Row(
              children: [
                Expanded(
                  child: Text(
                    _nickname ?? 'Not set',
                    style: const TextStyle(fontSize: 16),
                  ),
                ),
                IconButton(
                  onPressed: _editNickname,
                  icon: const Icon(Icons.edit),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  List<Widget> _deviceInfoSection(MobilePeerStatus? status) {
    final platformLabel = widget.isAndroid ? 'Android' : 'Desktop';
    return [
      // Peer ID
      Card(
        child: ListTile(
          title: const Text('Peer ID'),
          subtitle: SelectableText(status?.localPeerId ?? ''),
        ),
      ),
      // Database
      Card(
        child: ListTile(
          title: const Text('Database'),
          subtitle: SelectableText(status?.databaseUrl ?? ''),
        ),
      ),
      // Platform
      Card(
        child: ListTile(
          leading: Icon(
            widget.isAndroid ? Icons.phone_android : Icons.computer,
          ),
          title: const Text('Platform'),
          subtitle: Text(platformLabel),
        ),
      ),
    ];
  }

  List<Widget> _accountSection(
    BuildContext context,
    List<MobileDeviceInfo> devices,
  ) {
    return [
      // User ID (this install's account user, resolved via Rust bindings)
      Card(
        child: ListTile(
          leading: const Icon(Icons.badge),
          title: const Text('User ID'),
          subtitle: SelectableText(widget.userId ?? 'Not provisioned'),
        ),
      ),
      if (widget.userId != null && devices.isNotEmpty) ...[
        const SizedBox(height: 8),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'Bound devices (${devices.length})',
                  style: Theme.of(context).textTheme.titleSmall,
                ),
                const SizedBox(height: 8),
                for (final device in devices) _boundDeviceRow(context, device),
              ],
            ),
          ),
        ),
      ],
    ];
  }

  Widget _boundDeviceRow(BuildContext context, MobileDeviceInfo device) {
    return InkWell(
      onTap: () => widget.onOpenPeerInfo(device.peerId),
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 4),
        child: Row(
          children: [
            const Icon(Icons.devices, size: 16),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                '${device.displayName} · bound ${device.boundAt}',
                style: Theme.of(context).textTheme.bodyMedium,
              ),
            ),
            const Icon(Icons.chevron_right, size: 16, color: Colors.grey),
          ],
        ),
      ),
    );
  }

  List<Widget> _connectionSection(BuildContext context) {
    return [
      const SizedBox(height: 8),
      // Manual peer address entry (US-053)
      Card(
        child: ListTile(
          leading: const Icon(Icons.add_link),
          title: const Text('Connect to address'),
          subtitle: const Text('Dial a peer by multiaddr'),
          onTap: _dialPeer,
        ),
      ),
      const SizedBox(height: 8),
      _directInviteSection(context),
      const SizedBox(height: 8),
      _peerLookupSection(context),
    ];
  }

  Widget _directInviteSection(BuildContext context) {
    return Card(
      child: Column(
        children: [
          ListTile(
            key: const Key('direct-invite-generate'),
            leading: const Icon(Icons.qr_code_2),
            title: const Text('Generate direct invite'),
            subtitle: const Text(
              'Signed, time-limited dial bootstrap. No contact or friend request is created.',
            ),
            onTap: _generateDirectInvite,
          ),
          const Divider(height: 1),
          ListTile(
            key: const Key('direct-invite-accept'),
            leading: const Icon(Icons.input),
            title: const Text('Accept direct invite'),
            subtitle: const Text(
              'Verify and dial a pasted invite. Send a friend request after connecting.',
            ),
            onTap: _acceptDirectInvite,
          ),
          const Divider(height: 1),
          ListTile(
            key: const Key('direct-invite-scan'),
            leading: const Icon(Icons.camera_alt),
            title: const Text('Scan direct invite QR'),
            subtitle: const Text(
              'Scan a QR invite with the camera, then verify and dial it.',
            ),
            onTap: _scanDirectInvite,
          ),
        ],
      ),
    );
  }

  Widget _peerLookupSection(BuildContext context) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Find a peer by ID',
              style: Theme.of(context).textTheme.titleSmall,
            ),
            const SizedBox(height: 8),
            TextField(
              key: const Key('peer-lookup-field'),
              controller: _peerLookupController,
              decoration: const InputDecoration(
                labelText: 'Peer ID',
                hintText: '12D3Koo…',
                helperText: 'Queries the public DHT when discovery is enabled.',
              ),
            ),
            const SizedBox(height: 8),
            Align(
              alignment: Alignment.centerLeft,
              child: FilledButton(
                key: const Key('peer-lookup-button'),
                onPressed: _lookupPeer,
                child: const Text('Look up peer'),
              ),
            ),
            if (widget.lastPeerLookup != null)
              ValueListenableBuilder<String?>(
                valueListenable: widget.lastPeerLookup!,
                builder: (context, peerId, _) => Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: _friendRequestButton(peerId),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }

  Widget _friendRequestButton(String? peerId) {
    final target = peerId;
    return Tooltip(
      message: target == null
          ? 'Look up a peer ID first'
          : 'Send a signed friend request to $target',
      child: OutlinedButton.icon(
        key: const Key('friend-request-button'),
        icon: const Icon(Icons.person_add_alt_1),
        label: const Text('Send friend request'),
        onPressed: target == null ? null : () => _sendFriendRequest(target),
      ),
    );
  }

  List<Widget> _discoverySection(BuildContext context) {
    return [
      const SizedBox(height: 8),
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'DHT / discovery mode',
                style: Theme.of(context).textTheme.titleSmall,
              ),
              const SizedBox(height: 8),
              SegmentedButton<String>(
                key: const Key('dht-mode-selector'),
                segments: const [
                  ButtonSegment(
                    value: 'off',
                    label: Text('Off'),
                    tooltip:
                        'LAN/manual only. No public DHT/bootstrap traffic. Use when you only connect on local networks or by direct address.',
                  ),
                  ButtonSegment(
                    value: 'public',
                    label: Text('Public'),
                    tooltip:
                        'Join the public IPFS DHT for peer-ID lookup over the internet (and AutoNAT probe servers). Uses more connections/bandwidth.',
                  ),
                  ButtonSegment(
                    value: 'private',
                    label: Text('Private'),
                    tooltip:
                        'Reserved for a private DHT swarm. Currently behaves like limited discovery; public IPFS bootstrap is not used.',
                  ),
                ],
                selected: {_dhtMode},
                onSelectionChanged: (selection) => _setDhtMode(selection.first),
              ),
              const SizedBox(height: 8),
              Text(
                _dhtModeSubtitle(),
                style: Theme.of(context).textTheme.bodySmall,
              ),
              if (_dhtMode == 'public') ...[
                const SizedBox(height: 8),
                SwitchListTile(
                  key: const Key('public-dht-any-address-toggle'),
                  title: const Text('Publish any available address'),
                  subtitle: const Text(
                    'Let Rust choose from live listen/external addresses. '
                    'Turn off to publish only the IPs listed below.',
                  ),
                  value: _publicDhtAnyAddress,
                  onChanged: (value) =>
                      _savePublicDhtAddresses(anyAvailable: value),
                ),
                if (!_publicDhtAnyAddress) ..._publicDhtAddressFields(),
              ],
            ],
          ),
        ),
      ),
    ];
  }

  String _dhtModeSubtitle() {
    switch (_dhtMode) {
      case 'off':
        return 'Off: disable DHT, relays and internet bootstrap. mDNS and direct dials still work. Applies immediately when the node is running.';
      case 'private':
        return 'Private: reserved for a private DHT swarm (custom announcements). Public IPFS bootstrap is not used. Applies immediately when the node is running.';
      case 'public':
      default:
        return 'Public: join the public IPFS DHT for peer routing so friends can find this peer by ID. Applies immediately when the node is running.';
    }
  }

  List<Widget> _publicDhtAddressFields() {
    final candidates = _candidatePublicDhtIps();
    return [
      TextField(
        key: const Key('public-dht-addresses-field'),
        controller: _publicDhtAddressController,
        decoration: const InputDecoration(
          labelText: 'Published IP addresses',
          hintText: '203.0.113.7, 2001:db8::1',
          helperText:
              'Comma-separated IP addresses; empty means '
              'any available. Applies on the next node start.',
        ),
      ),
      if (candidates.isNotEmpty) ...[
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          children: [
            for (final ip in candidates)
              ActionChip(
                key: Key('public-dht-address-$ip'),
                label: Text(ip),
                onPressed: () => _addPublicDhtIp(ip),
              ),
          ],
        ),
      ],
      const SizedBox(height: 8),
      Align(
        alignment: Alignment.centerLeft,
        child: FilledButton(
          key: const Key('public-dht-addresses-save'),
          onPressed: () => _savePublicDhtAddresses(anyAvailable: false),
          child: const Text('Save address selection'),
        ),
      ),
    ];
  }

  Widget _networkPeerRow(NetworkPeer peer) {
    return Row(
      key: ValueKey('network-peer-${peer.id}'),
      children: [
        Chip(label: Text(peer.kind)),
        const SizedBox(width: 8),
        Expanded(
          child: Text(
            peer.multiaddr,
            style: Theme.of(context).textTheme.bodySmall,
          ),
        ),
        IconButton(
          key: Key('network-peer-remove-${peer.id}'),
          tooltip: 'Remove',
          onPressed: () => _removeNetworkPeer(peer),
          icon: const Icon(Icons.delete_outline, size: 18),
        ),
      ],
    );
  }

  List<Widget> _appearanceSection(BuildContext context) {
    return [
      const SizedBox(height: 16),
      // Theme: dark/light + accent (US-025/US-026). Palette lives in Rust.
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Theme', style: Theme.of(context).textTheme.titleSmall),
              SwitchListTile(
                key: const Key('theme-dark-toggle'),
                title: const Text('Dark theme'),
                value: _theme.dark,
                onChanged: (v) =>
                    _applyTheme(dark: v, accentName: _theme.accentName),
              ),
              const SizedBox(height: 8),
              Text(
                'Accent color',
                style: Theme.of(context).textTheme.bodySmall,
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                children: [
                  for (final swatch in _theme.accents)
                    _AccentSwatch(
                      swatch: swatch,
                      selected: swatch.name == _theme.accentName,
                      onTap: () => _applyTheme(
                        dark: _theme.dark,
                        accentName: swatch.name,
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
      const SizedBox(height: 16),
      // Notification channels (US-027/US-028). Policy + text are Rust-owned;
      // these switches only persist the two delivery flags.
      Card(
        child: Column(
          children: [
            SwitchListTile(
              key: const Key('notification-sound-toggle'),
              title: const Text('Notification sound'),
              subtitle: const Text('Play a short sound for new messages.'),
              value: _notifications.sound,
              onChanged: (v) =>
                  _setNotifications(sound: v, desktop: _notifications.desktop),
            ),
            SwitchListTile(
              key: const Key('notification-desktop-toggle'),
              title: const Text('System notifications'),
              subtitle: const Text(
                'Show a system notification for messages in other chats. '
                'Needs a one-time permission on web/Android.',
              ),
              value: _notifications.desktop,
              onChanged: (v) =>
                  _setNotifications(sound: _notifications.sound, desktop: v),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
              child: Align(
                alignment: Alignment.centerLeft,
                child: OutlinedButton.icon(
                  key: const Key('notification-test-button'),
                  icon: const Icon(Icons.notifications_active_outlined),
                  label: const Text('Send test notification'),
                  onPressed: () async {
                    final messenger = ScaffoldMessenger.maybeOf(context);
                    if (!_notifications.sound && !_notifications.desktop) {
                      messenger?.showSnackBar(
                        const SnackBar(
                          content: Text(
                            'Enable sound or system notifications first.',
                          ),
                        ),
                      );
                      return;
                    }
                    try {
                      if (_notifications.desktop) {
                        await requestNotificationPermission();
                      }
                      await sendTestNotification(
                        sound: _notifications.sound,
                        desktop: _notifications.desktop,
                      );
                      messenger?.showSnackBar(
                        const SnackBar(
                          content: Text('Test notification sent.'),
                        ),
                      );
                    } catch (e) {
                      messenger?.showSnackBar(
                        SnackBar(content: Text('Test notification failed: $e')),
                      );
                    }
                  },
                ),
              ),
            ),
          ],
        ),
      ),
    ];
  }

  Widget _encryptionModeCard(BuildContext context) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Database encryption (web server)',
              style: Theme.of(context).textTheme.titleSmall,
            ),
            const SizedBox(height: 8),
            DropdownButtonFormField<String>(
              key: const Key('db-encryption-mode'),
              initialValue: _encryptionMode,
              decoration: const InputDecoration(labelText: 'Mode'),
              items: const [
                DropdownMenuItem(
                  value: 'identityDerived',
                  child: Text('Identity-derived (default)'),
                ),
                DropdownMenuItem(
                  value: 'passphrase',
                  child: Text('Passphrase'),
                ),
                DropdownMenuItem(
                  value: 'osKeychain',
                  child: Text('OS keychain'),
                ),
                DropdownMenuItem(
                  value: 'plainText',
                  child: Text('Plain text (debugging)'),
                ),
              ],
              onChanged: _encryptionBusy
                  ? null
                  : (v) {
                      if (v != null) _setEncryptionMode(v);
                    },
            ),
            if (_encryptionBusy)
              const Padding(
                padding: EdgeInsets.only(top: 8),
                child: LinearProgressIndicator(),
              ),
          ],
        ),
      ),
    );
  }

  List<Widget> _networkPeersSection(BuildContext context) {
    return [
      const SizedBox(height: 16),
      // Persisted bootstrap/relay configuration (US-050 follow-up 1)
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Text(
                    'Network peers',
                    style: Theme.of(context).textTheme.titleSmall,
                  ),
                  const Spacer(),
                  IconButton(
                    key: const Key('network-peers-add'),
                    tooltip: 'Add a bootstrap or relay multiaddr',
                    onPressed: _addNetworkPeer,
                    icon: const Icon(Icons.add),
                  ),
                ],
              ),
              const Text(
                'Bootstrap and relay multiaddrs. Changes apply on the next '
                'node start.',
                style: TextStyle(color: Colors.grey),
              ),
              const SizedBox(height: 8),
              ..._networkPeersContent(context),
            ],
          ),
        ),
      ),
    ];
  }

  List<Widget> _networkPeersContent(BuildContext context) {
    final error = _networkPeersError;
    if (error != null) {
      return [
        Text(
          error,
          key: const Key('network-peers-error'),
          style: TextStyle(color: Theme.of(context).colorScheme.error),
        ),
      ];
    }
    final peers = _networkPeers;
    if (peers == null) {
      return const [Text('Loading…', style: TextStyle(color: Colors.grey))];
    }
    if (peers.isEmpty) {
      return const [
        Text(
          'None configured (LAN discovery only)',
          key: Key('network-peers-empty'),
          style: TextStyle(color: Colors.grey),
        ),
      ];
    }
    return [for (final peer in peers) _networkPeerRow(peer)];
  }

  Widget _emptyDash() {
    return const Padding(
      padding: EdgeInsets.only(top: 4),
      child: Text('—', style: TextStyle(color: Colors.grey)),
    );
  }

  List<Widget> _labeledAddresses(String label, List<String> addresses) {
    return [
      Text(label, style: Theme.of(context).textTheme.labelSmall),
      const SizedBox(height: 4),
      ..._addressList(addresses),
    ];
  }

  List<Widget> _addressList(List<String> addresses) {
    if (addresses.isEmpty) return [_emptyDash()];
    return [
      for (final address in addresses)
        Padding(
          padding: const EdgeInsets.only(top: 4),
          child: SelectableText(address),
        ),
    ];
  }

  List<Widget> _serviceSection(BuildContext context) {
    return [
      const SizedBox(height: 16),
      // Service control
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              _serviceStatusRow(context),
              const SizedBox(height: 12),
              _serviceControls(),
            ],
          ),
        ),
      ),
    ];
  }

  Widget _serviceStatusRow(BuildContext context) {
    final running = widget.serviceRunning;
    return Row(
      children: [
        Icon(
          running ? Icons.wifi : Icons.wifi_off,
          color: running ? Colors.green : Colors.grey,
        ),
        const SizedBox(width: 8),
        Text(
          running ? 'Node Running' : 'Node Stopped',
          style: Theme.of(context).textTheme.titleSmall,
        ),
      ],
    );
  }

  Widget _serviceControls() {
    final running = widget.serviceRunning;
    return Row(
      children: [
        FilledButton(
          onPressed: running ? null : widget.onToggleService,
          child: const Text('Start'),
        ),
        const SizedBox(width: 8),
        OutlinedButton(
          onPressed: running ? widget.onToggleService : null,
          child: const Text('Stop'),
        ),
      ],
    );
  }

  List<Widget> _statusSection(BuildContext context) {
    return [
      const SizedBox(height: 16),
      // Node & network status
      Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Node & Network',
                style: Theme.of(context).textTheme.titleSmall,
              ),
              const SizedBox(height: 12),
              ..._connectedPeersBlock(),
              _statusRow(
                Icons.network_cell,
                'Network name',
                widget.networkName,
              ),
              _statusRow(Icons.hub, 'Network size', _networkSize),
              const SizedBox(height: 8),
              ..._labeledAddresses('Listen addresses', _live.listenAddresses),
            ],
          ),
        ),
      ),
      if (_network != null) ...[
        const SizedBox(height: 8),
        _networkDetailsCard(_network!),
      ],
    ];
  }

  List<Widget> _footerSection(BuildContext context) {
    return [
      if (widget.onOpenShares != null) ...[
        const SizedBox(height: 8),
        Card(
          child: ListTile(
            key: const Key('settings-shares'),
            leading: const Icon(Icons.folder_shared),
            title: const Text('File shares'),
            subtitle: Text(
              widget.shareCount == 1
                  ? '1 share'
                  : '${widget.shareCount} shares',
            ),
            onTap: widget.onOpenShares,
          ),
        ),
      ],
      const SizedBox(height: 8),
      Card(
        child: ListTile(
          key: const Key('settings-help'),
          leading: const Icon(Icons.help_outline),
          title: const Text('Help / controls'),
          subtitle: const Text('Gestures, buttons, and keyboard notes'),
          onTap: _showHelp,
        ),
      ),
      if (widget.isAndroid) ...[
        const SizedBox(height: 8),
        Card(
          child: ListTile(
            leading: const Icon(Icons.share),
            title: const Text('Share App'),
            subtitle: const Text('Send this APK to another device'),
            onTap: widget.onShareApk,
          ),
        ),
      ],
    ];
  }

  Widget _networkDetailsCard(NetworkDetails net) {
    return Card(
      key: const Key('network-details-card'),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Network details',
              style: Theme.of(context).textTheme.titleSmall,
            ),
            const SizedBox(height: 12),
            _statusRow(
              Icons.public,
              'Reachability',
              net.reachability,
              key: const Key('network-reachability'),
            ),
            _statusRow(
              Icons.router,
              'AutoNAT',
              net.autonatStatus,
              key: const Key('network-autonat'),
            ),
            _statusRow(
              Icons.swap_horiz,
              'Hole punching',
              net.holePunchStatus,
              key: const Key('network-hole-punching'),
            ),
            _statusRow(
              Icons.alt_route,
              'Relay',
              net.relaySummary,
              key: const Key('network-relay'),
            ),
            ...() {
              final circuit = net.listenAddrs
                  .where((a) => a.contains('/p2p-circuit'))
                  .toList();
              if (circuit.isEmpty) return const <Widget>[];
              return <Widget>[
                ..._labeledAddresses('Relay circuit listen addresses', circuit),
                const SizedBox(height: 8),
              ];
            }(),
            _statusRow(
              Icons.settings_ethernet,
              'UPnP port mapping',
              net.upnpSummary,
              key: const Key('network-upnp'),
            ),
            _statusRow(
              Icons.hub,
              'DHT',
              net.dhtStatus,
              key: const Key('network-dht'),
            ),
            if (_dhtMode == 'private')
              _statusRow(
                Icons.campaign,
                'DHT announcement',
                net.dhtAnnouncementSummary,
                key: const Key('network-dht-announcement'),
              ),
            if (net.externalAddrs.isNotEmpty) ...[
              ..._labeledAddresses('External addresses', net.externalAddrs),
              const SizedBox(height: 8),
            ],
            ..._labeledAddresses('Listen addresses', net.listenAddrs),
            const SizedBox(height: 8),
            Text('Interfaces', style: Theme.of(context).textTheme.labelSmall),
            ..._interfaceRows(net),
          ],
        ),
      ),
    );
  }

  List<Widget> _interfaceRows(NetworkDetails net) {
    if (net.interfaces.isEmpty) return [_emptyDash()];
    return [
      for (final iface in net.interfaces)
        Padding(
          key: Key('network-interface-${iface.name}'),
          padding: const EdgeInsets.only(top: 6),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                '${iface.name} — ${iface.mac ?? 'no MAC'}'
                '${iface.internal ? ' (loopback)' : ''}',
                style: Theme.of(
                  context,
                ).textTheme.bodyMedium?.copyWith(fontWeight: FontWeight.bold),
              ),
              if (iface.ipv4.isNotEmpty) Text('IPv4: ${iface.ipv4.join(', ')}'),
              if (iface.ipv6.isNotEmpty) Text('IPv6: ${iface.ipv6.join(', ')}'),
            ],
          ),
        ),
    ];
  }

  Widget _statusRow(IconData icon, String label, String value, {Key? key}) {
    return Padding(
      key: key,
      padding: const EdgeInsets.only(bottom: 8),
      child: Row(
        children: [
          Icon(icon, size: 18),
          const SizedBox(width: 8),
          Expanded(
            child: Text(label, style: Theme.of(context).textTheme.bodyMedium),
          ),
          const SizedBox(width: 8),
          Flexible(
            child: Text(
              value,
              textAlign: TextAlign.right,
              style: Theme.of(
                context,
              ).textTheme.bodyMedium?.copyWith(fontWeight: FontWeight.bold),
            ),
          ),
        ],
      ),
    );
  }

  /// Resolve a peer id to its roster display name, falling back to the
  /// Rust-owned display-name rule for peers that have left the roster.
  String _peerDisplay(String peerId) {
    for (final p in widget.peers) {
      if (p.peerId == peerId) return p.displayName;
    }
    final cached = _resolvedPeerDisplays[peerId];
    if (cached != null) return cached;
    final fallback = shortIdTail(peerId);
    _resolvedPeerDisplays[peerId] = fallback;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      unawaited(_resolvePeerDisplay(peerId));
    });
    return fallback;
  }

  final Map<String, String> _resolvedPeerDisplays = {};

  Future<void> _resolvePeerDisplay(String peerId) async {
    try {
      final name = await nodeApi.peerDisplayNameOrShort(peerId);
      if (!mounted) return;
      if (_resolvedPeerDisplays[peerId] == name) return;
      setState(() => _resolvedPeerDisplays[peerId] = name);
    } catch (_) {
      // Keep short-id fallback.
    }
  }

  List<Widget> _connectedPeersBlock() {
    final lastConnection = _live.lastConnection;
    final disconnected = _live.connectedPeerIds.isEmpty;
    final connectedCount = _live.connectedPeerIds.length;
    return [
      _statusRow(Icons.link, 'Connected peers', connectedCount.toString()),
      if (disconnected)
        _statusRow(
          Icons.history,
          'Last connection lost',
          lastConnection == null ? 'Never' : lastConnection.display,
        )
      else
        ..._connectedPeerRows(),
    ];
  }

  List<Widget> _connectedPeerRows() {
    final ids = _rustSortPeerIds(_live.connectedPeerIds);
    final seen = <String>{};
    final uniqueIds = [
      for (final id in ids)
        if (seen.add(id)) id,
    ];
    _resolvedPeerDisplays.removeWhere(
      (id, _) => !_live.connectedPeerIds.contains(id),
    );
    return [
      for (final id in uniqueIds)
        InkWell(
          onTap: () => widget.onOpenPeerInfo(id),
          child: Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Row(
              children: [
                const Icon(Icons.person, size: 16),
                const SizedBox(width: 8),
                Expanded(child: Text(_peerDisplay(id))),
                const Icon(Icons.chevron_right, size: 16, color: Colors.grey),
              ],
            ),
          ),
        ),
    ];
  }

  String? _nicknameError;

  Future<void> _dialPeer() async {
    final address = await showDialog<String>(
      context: context,
      builder: (_) => const OwnedTextPromptDialog(
        title: 'Connect to peer',
        hintText: '/ip4/1.2.3.4/tcp/4001',
        actionLabel: 'Dial',
        fieldKey: Key('dial-peer-address'),
        confirmKey: Key('dial-peer-confirm'),
      ),
    );
    if (address == null || address.isEmpty) return;
    try {
      await nodeApi.dialPeer(address: address);
      if (!mounted) return;
      final notice = await resolveNotice(
        () => nodeApi.dialingPeerNotice(address: address),
        fallback: 'Dialing $address…',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } catch (e) {
      if (!mounted) return;
      final notice = await resolveNotice(
        () =>
            nodeApi.dialPeerFailedNotice(address: address, error: e.toString()),
        fallback: 'Could not dial $address: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  Future<void> _lookupPeer() async {
    final peerId = _peerLookupController.text.trim();
    if (peerId.isEmpty) {
      final notice = await resolveNotice(
        nodeApi.enterPeerIdToLookupNotice,
        fallback: 'Enter a peer ID to look up',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
      return;
    }
    try {
      await nodeApi.lookupPeer(peerId: peerId);
      _peerLookupController.clear();
      if (!mounted) return;
      final notice = await resolveNotice(
        () => nodeApi.peerLookupStartedNotice(peerId: peerId),
        fallback: 'Looking up $peerId…',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } catch (e) {
      if (!mounted) return;
      final notice = await resolveNotice(
        () => nodeApi.peerLookupFailedNotice(error: e.toString()),
        fallback: 'Peer lookup failed: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  /// Scannable QR for [invite], or a text fallback when the payload exceeds
  /// QR capacity. Painted directly (no LayoutBuilder) so it lays out inside
  /// the AlertDialog's intrinsic-width measurement.
  Widget _directInviteQr(String invite) {
    try {
      final qr = QrCode.fromData(
        data: invite,
        errorCorrectLevel: QrErrorCorrectLevel.M,
      );
      return SizedBox(
        key: const Key('direct-invite-qr'),
        width: 220,
        height: 220,
        child: CustomPaint(painter: QrPainter.withQr(qr: qr)),
      );
    } catch (_) {
      return const Text(
        'Invite is too long for a QR code; copy the text below.',
        key: Key('direct-invite-qr-error'),
      );
    }
  }

  Future<void> _generateDirectInvite() async {
    try {
      final candidates = await nodeApi.directInviteCandidates();
      if (!mounted) return;
      final selected = await _pickDirectInviteCandidates(candidates);
      if (selected == null || selected.isEmpty) return;
      final summary = await nodeApi.generateDirectInvite(
        addresses: selected,
        validitySecs: 24 * 60 * 60,
      );
      if (!mounted) return;
      await Clipboard.setData(ClipboardData(text: summary.invite));
      if (!mounted) return;
      await showDialog<void>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('Direct invite'),
          // Invite is already copied above; the QR lets a second device scan
          // it directly, with the selectable text as the paste fallback.
          // Oversized payloads fall back to text via errorStateBuilder.
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              _directInviteQr(summary.invite),
              const SizedBox(height: 12),
              SelectableText(
                summary.invite,
                key: const Key('direct-invite-text'),
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: const Text('Close'),
            ),
          ],
        ),
      );
      if (!mounted) return;
      final copiedNotice = await resolveNotice(
        () => nodeApi.directInviteCopiedNotice(),
        fallback: 'Direct invite copied to clipboard',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(copiedNotice)));
    } catch (e) {
      if (!mounted) return;
      final notice = await resolveNotice(
        () => nodeApi.directInviteGenerateFailedNotice(error: e.toString()),
        fallback: 'Could not generate invite: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  Future<List<String>?> _pickDirectInviteCandidates(List<String> candidates) =>
      showDialog<List<String>>(
        context: context,
        builder: (_) => _DirectInviteCandidatesDialog(candidates: candidates),
      );

  /// Submit one invite (pasted or scanned) to Rust. Returns null on success
  /// (success notice already shown), or the Rust-owned rejection notice.
  Future<String?> _tryAcceptInvite(String invite) async {
    try {
      final result = await nodeApi.acceptDirectInvite(invite: invite);
      if (!mounted) return null;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(result.notice)));
      return null;
    } catch (e) {
      return resolveNotice(
        () => nodeApi.directInviteNotAcceptedNotice(error: e.toString()),
        fallback: 'Invite not accepted: $e',
      );
    }
  }

  Future<void> _scanDirectInvite() async {
    final scanned = await scanInviteQr(context);
    if (!mounted || scanned == null || scanned.isEmpty) return;
    final error = await _tryAcceptInvite(scanned);
    if (!mounted || error == null) return;
    // Rejected scan: reopen the paste editor prefilled for correction,
    // mirroring the paste-retry flow.
    await _acceptDirectInvite(initialText: scanned, initialError: error);
  }

  Future<void> _acceptDirectInvite({
    String initialText = '',
    String? initialError,
  }) async {
    // Rust verifies before dialing, so a rejected invite has no side effects.
    // Keep the text on screen and retry from the same editor (the TUI prompt
    // does the same), instead of closing the dialog and dropping the paste.
    var prefill = initialText;
    var error = initialError;
    while (true) {
      final invite = await showDialog<String>(
        context: context,
        builder: (_) => OwnedTextPromptDialog(
          title: 'Accept direct invite',
          hintText: 'Paste the signed invite JSON',
          actionLabel: 'Accept',
          fieldKey: Key('direct-invite-input'),
          confirmKey: Key('direct-invite-accept-confirm'),
          maxLines: 6,
          initialText: prefill,
          errorText: error,
        ),
      );
      if (!mounted || invite == null || invite.isEmpty) return;
      final rejection = await _tryAcceptInvite(invite);
      if (!mounted || rejection == null) return;
      prefill = invite;
      error = rejection;
    }
  }

  /// Send an explicit signed friend request to the last peer that yielded a
  /// dial candidate. Rust owns signing and tracking; this only submits and
  /// clears the target so an accidental double-tap cannot mint two invites.
  Future<void> _sendFriendRequest(String peerId) async {
    try {
      await nodeApi.sendFriendRequest(peerId: peerId);
      widget.lastPeerLookup?.value = null;
      if (!mounted) return;
      final notice = await resolveNotice(
        () => nodeApi.friendRequestSentNotice(peerId: peerId),
        fallback: 'Friend request sent to $peerId',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } catch (e) {
      if (!mounted) return;
      final notice = await resolveNotice(
        () => nodeApi.friendRequestSendFailedNotice(error: e.toString()),
        fallback: 'Friend request failed: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  void _editNickname() {
    _nicknameError = null;
    showDialog<void>(
      context: context,
      builder: (_) => _NicknameDialog(
        initialNickname: _nickname ?? '',
        getError: () => _nicknameError,
        save: (ctx, ctrl, setDialogState, isSubmitting, setSubmitting) =>
            _saveNickname(
              ctx,
              ctrl,
              setDialogState,
              isSubmitting: isSubmitting,
              setSubmitting: setSubmitting,
            ),
      ),
    );
  }

  Future<void> _saveNickname(
    BuildContext ctx,
    TextEditingController ctrl,
    StateSetter setDialogState, {
    required bool Function() isSubmitting,
    required void Function(bool) setSubmitting,
  }) async {
    final nick = ctrl.text.trim();
    if (nick.isEmpty || isSubmitting()) return;
    // Ignore further Save taps (and Enter submissions) while the save is in
    // flight; the dialog stays open until the write finishes.
    setSubmitting(true);
    try {
      // Reject via the Rust single source of truth: alphanumeric + dash, max 20.
      final valid = await nodeApi.validateNickname(nickname: nick);
      if (!ctx.mounted) return;
      if (!valid) {
        setDialogState(() {
          _nicknameError = 'Use letters, numbers or dashes (max 20 characters)';
        });
        setSubmitting(false);
        return;
      }
      await nodeApi.setSelfNickname(nickname: nick);
      if (!ctx.mounted) return;
      if (mounted) setState(() => _nickname = nick);
      Navigator.pop(ctx);
    } catch (e) {
      debugPrint('Failed to set nickname: $e');
      if (ctx.mounted) setSubmitting(false);
    }
  }
}

/// Owns the nickname dialog's controller and in-flight flag.
///
/// The controller must live until the dialog route is gone: disposing it as
/// soon as the `showDialog` future completes is too early, because the text
/// field is still rebuilding during the route's exit transition.
class _NicknameDialog extends StatefulWidget {
  const _NicknameDialog({
    required this.initialNickname,
    required this.getError,
    required this.save,
  });

  final String initialNickname;
  final String? Function() getError;
  final Future<void> Function(
    BuildContext ctx,
    TextEditingController ctrl,
    StateSetter setDialogState,
    bool Function() isSubmitting,
    void Function(bool) setSubmitting,
  )
  save;

  @override
  State<_NicknameDialog> createState() => _NicknameDialogState();
}

class _NicknameDialogState extends State<_NicknameDialog> {
  late final TextEditingController _ctrl = TextEditingController(
    text: widget.initialNickname,
  );
  bool _submitting = false;

  @override
  void dispose() {
    _ctrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return StatefulBuilder(
      builder: (ctx, setDialogState) {
        Future<void> save() =>
            widget.save(ctx, _ctrl, setDialogState, () => _submitting, (value) {
              if (ctx.mounted) setDialogState(() => _submitting = value);
            });
        return AlertDialog(
          title: const Text('Edit Nickname'),
          content: TextField(
            controller: _ctrl,
            autofocus: true,
            onSubmitted: (_) => save(),
            decoration: InputDecoration(
              hintText: 'Enter nickname',
              border: const OutlineInputBorder(),
              errorText: widget.getError(),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: _submitting ? null : () => save(),
              child: const Text('Save'),
            ),
          ],
        );
      },
    );
  }
}

/// Direct-invite address picker: one checkbox per Rust-proposed candidate plus
/// a free-text field for an address the user knows about.
///
/// It owns the manual-address controller and the selected set for the route's
/// lifetime. Rust still validates every address; this dialog only collects
/// the raw strings the user picked or typed.
class _DirectInviteCandidatesDialog extends StatefulWidget {
  const _DirectInviteCandidatesDialog({required this.candidates});

  final List<String> candidates;

  @override
  State<_DirectInviteCandidatesDialog> createState() =>
      _DirectInviteCandidatesDialogState();
}

class _DirectInviteCandidatesDialogState
    extends State<_DirectInviteCandidatesDialog> {
  late final Set<String> _selected = {...widget.candidates};
  final TextEditingController _manual = TextEditingController();

  @override
  void dispose() {
    _manual.dispose();
    super.dispose();
  }

  void _addManual() {
    final value = _manual.text.trim();
    if (value.isEmpty) return;
    setState(() {
      _selected.add(value);
      _manual.clear();
    });
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Generate direct invite'),
      content: SizedBox(
        width: 480,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text(
                'Select reachable addresses. The invite is signed, '
                'time-limited, and dials only; it does not add a contact or '
                'send a friend request.',
              ),
              const SizedBox(height: 12),
              if (widget.candidates.isEmpty)
                const Text(
                  'No reachable candidates detected. Add a public IP:port or '
                  'multiaddr.',
                ),
              for (final candidate in widget.candidates)
                CheckboxListTile(
                  dense: true,
                  contentPadding: EdgeInsets.zero,
                  value: _selected.contains(candidate),
                  title: Text(candidate, style: const TextStyle(fontSize: 12)),
                  onChanged: (checked) => setState(() {
                    if (checked ?? false) {
                      _selected.add(candidate);
                    } else {
                      _selected.remove(candidate);
                    }
                  }),
                ),
              const SizedBox(height: 8),
              TextField(
                key: const Key('direct-invite-manual-address'),
                controller: _manual,
                onSubmitted: (_) => _addManual(),
                decoration: const InputDecoration(
                  labelText: 'Add public IP:port or multiaddr',
                  hintText: '203.0.113.9:4001',
                  border: OutlineInputBorder(),
                ),
              ),
              const SizedBox(height: 8),
              Align(
                alignment: Alignment.centerLeft,
                child: OutlinedButton(
                  key: const Key('direct-invite-add-manual'),
                  onPressed: _addManual,
                  child: const Text('Add address'),
                ),
              ),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('direct-invite-generate-confirm'),
          onPressed: () => Navigator.pop(context, _selected.toList()),
          child: const Text('Generate'),
        ),
      ],
    );
  }
}

/// Result of [_NetworkPeerDialog]: the chosen kind + raw multiaddr text.
class _NewNetworkPeer {
  const _NewNetworkPeer(this.kind, this.multiaddr);

  final String kind;
  final String multiaddr;
}

/// Add-a-network-peer dialog: kind selector (bootstrap/relay) + multiaddr.
///
/// Validation happens in Rust ([NodeApi.addNetworkPeer]) exactly like the TUI
/// path, so the dialog only checks that the field is non-empty; a validation
/// error comes back to the Settings page as a SnackBar.
class _NetworkPeerDialog extends StatefulWidget {
  const _NetworkPeerDialog({
    this.initialKind = 'bootstrap',
    this.initialAddress = '',
    this.errorText,
  });

  final String initialKind;
  final String initialAddress;
  final String? errorText;

  @override
  State<_NetworkPeerDialog> createState() => _NetworkPeerDialogState();
}

class _NetworkPeerDialogState extends State<_NetworkPeerDialog> {
  late String _kind = widget.initialKind;
  late final TextEditingController _addr = TextEditingController(
    text: widget.initialAddress,
  );
  String? _error;

  @override
  void initState() {
    super.initState();
    _error = widget.errorText;
  }

  @override
  void dispose() {
    _addr.dispose();
    super.dispose();
  }

  void _clearError(String _) {
    if (_error == null) return;
    setState(() => _error = null);
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Add network peer'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          DropdownButtonFormField<String>(
            key: const Key('network-peer-kind'),
            initialValue: _kind,
            decoration: const InputDecoration(labelText: 'Kind'),
            items: const [
              DropdownMenuItem(value: 'bootstrap', child: Text('Bootstrap')),
              DropdownMenuItem(value: 'relay', child: Text('Relay')),
            ],
            onChanged: (value) {
              if (value != null) setState(() => _kind = value);
            },
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('network-peer-multiaddr'),
            controller: _addr,
            autofocus: true,
            onChanged: _clearError,
            decoration: InputDecoration(
              labelText: 'Multiaddr',
              errorText: _error,
              hintText: _kind == 'relay'
                  ? '/ip4/…/tcp/4001/p2p/<peer-id>'
                  : '/ip4/…/tcp/4001',
            ),
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('network-peer-save'),
          onPressed: () {
            final addr = _addr.text.trim();
            if (addr.isEmpty) return;
            Navigator.pop(context, _NewNetworkPeer(_kind, addr));
          },
          child: const Text('Add'),
        ),
      ],
    );
  }
}

/// A single accent swatch in the Settings palette picker. The colour comes
/// from Rust's canonical ARGB value; Dart only renders it.
class _AccentSwatch extends StatelessWidget {
  const _AccentSwatch({
    required this.swatch,
    required this.selected,
    required this.onTap,
  });

  final AccentOption swatch;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      selected: selected,
      label: 'Accent ${swatch.name}',
      child: GestureDetector(
        key: Key('accent-${swatch.name}'),
        onTap: onTap,
        child: Container(
          width: 36,
          height: 36,
          decoration: BoxDecoration(
            color: Color(swatch.argb),
            shape: BoxShape.circle,
            border: selected
                ? Border.all(
                    color: Theme.of(context).colorScheme.onSurface,
                    width: 3,
                  )
                : null,
          ),
        ),
      ),
    );
  }
}
