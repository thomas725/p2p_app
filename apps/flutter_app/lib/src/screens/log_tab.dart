import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/screens/messages.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

/// Log tab: polls the Rust log buffer every second with copy-all and clear
/// actions.
class LogTab extends StatefulWidget {
  const LogTab({super.key});

  @override
  State<LogTab> createState() => _LogTabState();
}

class _LogTabState extends State<LogTab> {
  final _scrollController = ScrollController();
  List<String> _logs = [];
  late Timer _pollTimer;
  // Only follow the tail while the user is already at the bottom, so scrolling
  // back through older lines isn't yanked away on the next poll.
  bool _atBottom = true;
  String _emptyNotice = 'No logs yet';

  @override
  void initState() {
    super.initState();
    _scrollController.addListener(_onScroll);
    unawaited(_loadEmptyNotice());
    // Poll for logs every second
    _pollTimer = Timer.periodic(const Duration(seconds: 1), (_) async {
      try {
        final logs = await nodeApi.getLogs();
        if (!mounted) return;
        if (listEquals(_logs, logs)) return;
        setState(() => _logs = logs);
        if (_atBottom) _scrollToBottom();
      } catch (e) {
        debugPrint('Failed to get logs: $e');
      }
    });
  }

  Future<void> _loadEmptyNotice() async {
    final notice = await resolveNotice(
      nodeApi.logsEmptyNotice,
      fallback: 'No logs yet',
    );
    if (!mounted) return;
    setState(() => _emptyNotice = notice);
  }

  @override
  void dispose() {
    _pollTimer.cancel();
    _scrollController.removeListener(_onScroll);
    _scrollController.dispose();
    super.dispose();
  }

  Future<void> _onScroll() async {
    if (!_scrollController.hasClients) return;
    // Reuse the shared at-bottom definition so every scroll view (home, log,
    // all chats) agrees on when the tail is visible.
    final atBottom = await chatScrollAtBottom(_scrollController.position);
    if (!mounted) return;
    _atBottom = atBottom;
  }

  void _scrollToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_scrollController.hasClients) {
        _scrollController.jumpTo(_scrollController.position.maxScrollExtent);
      }
    });
  }

  Future<void> _clear() async {
    if (_logs.isEmpty) return;
    try {
      await nodeApi.clearLogs();
      if (!mounted) return;
      setState(() => _logs = []);
    } catch (e) {
      debugPrint('Failed to clear logs: $e');
      final notice = await resolveNotice(
        nodeApi.logsClearFailedNotice,
        fallback: 'Failed to clear logs',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text('Log (${_logs.length})'),
        actions: [
          if (_logs.isNotEmpty)
            IconButton(
              icon: const Icon(Icons.copy),
              onPressed: _copyAll,
              tooltip: 'Copy All',
            ),
          IconButton(
            icon: const Icon(Icons.clear),
            onPressed: _logs.isEmpty ? null : _clear,
            tooltip: 'Clear',
          ),
        ],
      ),
      body: _logs.isEmpty
          ? Center(child: Text(_emptyNotice))
          : SelectionArea(
              child: SingleChildScrollView(
                controller: _scrollController,
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                child: SelectableText(
                  _logs.join('\n'),
                  style: const TextStyle(
                    fontSize: 11,
                    fontFamily: 'monospace',
                    height: 1.4,
                  ),
                  textAlign: TextAlign.left,
                ),
              ),
            ),
    );
  }

  Future<void> _copyAll() async {
    try {
      final text = await nodeApi.formatLogsForCopy(logs: _logs);
      if (!mounted) return;
      if (text == null) {
        final notice = await resolveNotice(
          nodeApi.logsNothingToCopyNotice,
          fallback: 'No logs to copy',
        );
        if (!mounted) return;
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(notice)));
        return;
      }
      await Clipboard.setData(ClipboardData(text: text));
      final notice = await resolveNotice(
        nodeApi.logsCopiedNotice,
        fallback: 'Logs copied to clipboard',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    } catch (_) {
      final notice = await resolveNotice(
        nodeApi.logsCopyFailedNotice,
        fallback: 'Failed to copy logs',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }
}
