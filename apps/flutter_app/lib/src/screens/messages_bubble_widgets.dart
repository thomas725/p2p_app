part of 'messages.dart';

/// Optional map link for a canonical location DM. Detection goes through Rust
/// so Dart never parses the body (and a fake without the override simply shows
/// no chip). The chip is inert while the bubble is in selection mode.
class _LocationLink extends StatefulWidget {
  const _LocationLink({
    required this.content,
    required this.color,
    required this.enabled,
    this.onError,
  });

  final String content;
  final Color color;
  final bool enabled;
  final void Function(String)? onError;

  @override
  State<_LocationLink> createState() => _LocationLinkState();
}

class _LocationLinkState extends State<_LocationLink> {
  String? _url;

  @override
  void initState() {
    super.initState();
    _detect();
  }

  @override
  void didUpdateWidget(covariant _LocationLink oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.content != widget.content) {
      _url = null;
      _detect();
    }
  }

  Future<void> _detect() async {
    try {
      final url = await nodeApi.locationMessageUrl(content: widget.content);
      if (!mounted) return;
      if (url != null) setState(() => _url = url);
    } catch (_) {
      // Ordinary chat text (and test doubles with no override) has no map link.
    }
  }

  Future<void> _open() async {
    final url = _url;
    if (url == null || !widget.enabled) return;
    final error = await openRemoteUrlOverride(url);
    if (error != null) widget.onError?.call(error);
  }

  @override
  Widget build(BuildContext context) {
    final url = _url;
    if (url == null) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: InkWell(
        key: const Key('location-map-link'),
        onTap: widget.enabled ? () => unawaited(_open()) : null,
        borderRadius: BorderRadius.circular(6),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.map_outlined, size: 14, color: widget.color),
            const SizedBox(width: 6),
            Text(
              'Open map',
              style: TextStyle(fontSize: 12, color: widget.color),
            ),
          ],
        ),
      ),
    );
  }
}

/// The file-attachment chip (files lane §12) shown inside a bubble: a
/// tappable `[file] name (size)` summary that opens the stored blob. The size
/// text is Rust's [MobileAttachment.sizeLabel], so both frontends format bytes
/// identically.
class _AttachmentChip extends StatelessWidget {
  const _AttachmentChip({
    required this.attachment,
    required this.color,
    this.onOpen,
  });

  final MobileAttachment attachment;
  final Color color;
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) {
    final chip = GestureDetector(
      onTap: onOpen,
      child: Container(
        margin: const EdgeInsets.only(top: 4),
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
        decoration: BoxDecoration(
          color: color.withAlpha(25),
          borderRadius: BorderRadius.circular(6),
          border: Border.all(color: color.withAlpha(90)),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              Icons.insert_drive_file,
              size: 14,
              color: onOpen != null
                  ? Theme.of(context).colorScheme.primary
                  : color,
            ),
            const SizedBox(width: 6),
            Flexible(
              child: Text(
                attachment.chip,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 12,
                  color: onOpen != null
                      ? Theme.of(context).colorScheme.primary
                      : color,
                ),
              ),
            ),
          ],
        ),
      ),
    );
    // Image attachments get a decoded thumbnail above the chip (Rust owns
    // the is-image decision); any resolution/decode failure degrades to the
    // plain chip.
    bool isImage = false;
    try {
      isImage = nodeApi.attachmentIsImageSync(
        mime: attachment.mime,
        name: attachment.name,
      );
    } catch (_) {
      isImage = attachmentIsImageFallback(
        mime: attachment.mime,
        name: attachment.name,
      );
    }
    if (!isImage) return chip;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        _AttachmentThumb(
          fileId: attachment.fileId,
          remote: nodeApi.isRemoteTransport,
        ),
        chip,
      ],
    );
  }
}

/// Decoded thumbnail for one image attachment. Resolves the blob location
/// once; failures render nothing (the caller keeps the plain chip).
class _AttachmentThumb extends StatefulWidget {
  const _AttachmentThumb({required this.fileId, required this.remote});

  final String fileId;
  final bool remote;

  @override
  State<_AttachmentThumb> createState() => _AttachmentThumbState();
}

class _AttachmentThumbState extends State<_AttachmentThumb> {
  String? _location;

  @override
  void initState() {
    super.initState();
    _resolve();
  }

  Future<void> _resolve() async {
    try {
      final location = await nodeApi.resolveAttachmentLocation(widget.fileId);
      if (mounted) setState(() => _location = location);
    } catch (_) {
      // No blob (yet): the chip alone is the honest affordance.
    }
  }

  @override
  Widget build(BuildContext context) {
    final location = _location;
    if (location == null) return const SizedBox.shrink();
    return ClipRRect(
      borderRadius: BorderRadius.circular(6),
      child: thumbnailImage(location, remote: widget.remote),
    );
  }
}

/// One aggregated reaction chip (US-008). The emoji/count/`mine` fields come
/// straight from Rust's [ReactionSummary]; the chip is tappable to toggle this
/// install's reaction and is visually marked when we are among the reactors.
class _ReactionChip extends StatelessWidget {
  const _ReactionChip({
    required this.reaction,
    required this.foreground,
    this.onTap,
  });

  final ReactionSummary reaction;
  final Color foreground;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final active = reaction.mine;
    final color = active ? cs.primary : foreground.withAlpha(150);
    return Semantics(
      label: '${reaction.emoji} ${reaction.count}',
      button: onTap != null,
      child: InkWell(
        key: Key('reaction-${reaction.emoji}'),
        onTap: onTap,
        borderRadius: BorderRadius.circular(10),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
          decoration: BoxDecoration(
            color: active ? cs.primary.withAlpha(30) : foreground.withAlpha(18),
            borderRadius: BorderRadius.circular(10),
            border: Border.all(
              color: active ? cs.primary : foreground.withAlpha(70),
            ),
          ),
          child: Text(
            '${reaction.emoji} ${reaction.count}',
            style: TextStyle(
              fontSize: 12,
              fontWeight: active ? FontWeight.bold : FontWeight.normal,
              color: color,
            ),
          ),
        ),
      ),
    );
  }
}

/// Bubble timestamp: `sentAt` when the message carries one, else Rust's
/// canonical `format_time_hhmm`. The in-process transport resolves
/// synchronously; the remote (web) transport memoizes Rust's answers, so only
/// a cold miss shows the raw timestamp for a frame before the formatted one.
class _MessageTime extends StatefulWidget {
  const _MessageTime({
    required this.sentAt,
    required this.createdAt,
    required this.color,
  });

  final String? sentAt;
  final String createdAt;
  final Color color;

  @override
  State<_MessageTime> createState() => _MessageTimeState();
}

class _MessageTimeState extends State<_MessageTime> {
  Future<String>? _future;
  String? _resolved;

  @override
  void initState() {
    super.initState();
    _resolve();
  }

  @override
  void didUpdateWidget(covariant _MessageTime oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.createdAt != widget.createdAt ||
        oldWidget.sentAt != widget.sentAt) {
      _future = null;
      _resolved = null;
      _resolve();
    }
  }

  void _resolve() {
    final sentAt = widget.sentAt;
    if (sentAt != null) {
      _resolved = sentAt;
      return;
    }
    final sync = nodeApi.formatTimeHhmmSync(dt: widget.createdAt);
    if (sync != null) {
      _resolved = sync;
      return;
    }
    _future ??= nodeApi.formatTimeHhmm(dt: widget.createdAt);
  }

  @override
  Widget build(BuildContext context) {
    final resolved = _resolved;
    final style = TextStyle(fontSize: 10, color: widget.color);
    if (resolved != null) return Text(resolved, style: style);
    return FutureBuilder<String>(
      future: _future,
      builder: (context, snapshot) => Text(
        // Rust's raw timestamp until its formatted answer lands.
        snapshot.data ?? widget.createdAt,
        style: style,
      ),
    );
  }
}
