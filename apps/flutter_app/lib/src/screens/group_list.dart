import 'package:flutter/material.dart';

import 'package:p2p_app_flutter/src/data/node_api.dart';
import 'package:p2p_app_flutter/src/rust/mobile_node.dart';
import 'package:p2p_app_flutter/src/util/ui_utils.dart';

/// Groups tab: the list of joined group chats plus a create/join button.
/// Tapping a group opens its full-screen chat via [onOpenGroup]; creating a
/// group goes through the Rust `createGroup` call bound in [onCreateGroup];
/// the per-row menu leaves a group via [onDeleteGroup] (hidden when omitted).
class GroupList extends StatefulWidget {
  const GroupList({
    super.key,
    required this.groups,
    required this.onOpenGroup,
    required this.onCreateGroup,
    required this.nodeApi,
    this.onDeleteGroup,
  });
  final List<MobileGroup> groups;
  final void Function(MobileGroup) onOpenGroup;
  final Future<void> Function(String) onCreateGroup;
  final NodeApi nodeApi;

  /// Leave a group (delete it locally + unsubscribe). Shows the per-row menu
  /// only when provided.
  final Future<void> Function(MobileGroup)? onDeleteGroup;

  @override
  State<GroupList> createState() => _GroupListState();
}

class _GroupListState extends State<GroupList> {
  String _leaveMenuLabel = 'Leave group…';

  @override
  void initState() {
    super.initState();
    _loadLabels();
  }

  Future<void> _loadLabels() async {
    try {
      final label = await widget.nodeApi.groupLeaveMenuLabel();
      if (!mounted) return;
      setState(() => _leaveMenuLabel = label);
    } catch (_) {}
  }

  Future<void> _openCreateDialog() async {
    final created = await showDialog<String>(
      context: context,
      builder: (_) => _CreateGroupDialog(
        onCreateGroup: widget.onCreateGroup,
        nodeApi: widget.nodeApi,
      ),
    );
    if (created != null && mounted) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('Group "$created" ready.')));
    }
  }

  /// Confirm, then leave [group]. Leaving is local-only (the history on other
  /// members' installs is untouched), so the dialog says so explicitly.
  Future<void> _confirmLeave(MobileGroup group) async {
    final leave = widget.onDeleteGroup;
    if (leave == null) return;
    final title = await resolveNotice(
      () =>
          widget.nodeApi.groupLeaveConfirmTitle(displayName: group.displayName),
      fallback: 'Leave group "${group.displayName}"?',
    );
    final body = await resolveNotice(
      widget.nodeApi.groupLeaveConfirmBody,
      fallback:
          'This deletes the group and its history from this device. Other members keep their copy.',
    );
    final cancelLabel = await resolveNotice(
      widget.nodeApi.deleteMessageCancelButton,
      fallback: 'Cancel',
    );
    final confirmLabel = await resolveNotice(
      widget.nodeApi.groupLeaveConfirmButton,
      fallback: 'Leave',
    );
    if (!mounted) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(title),
        content: Text(body),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: Text(cancelLabel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(confirmLabel),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await leave(group);
      final notice = await resolveNotice(
        () => widget.nodeApi.groupLeftNotice(displayName: group.displayName),
        fallback: 'Left group "${group.displayName}".',
      );
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(notice)));
      }
    } catch (e) {
      final notice = await resolveNotice(
        () => widget.nodeApi.groupLeaveFailedNotice(error: e.toString()),
        fallback: 'Failed to leave group: $e',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _header(context),
        Expanded(
          child: widget.groups.isEmpty
              ? _emptyState()
              : ListView.separated(
                  itemCount: widget.groups.length,
                  separatorBuilder: (_, _) => const Divider(height: 1),
                  itemBuilder: (context, i) => _groupRow(widget.groups[i]),
                ),
        ),
      ],
    );
  }

  Widget _header(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Container(
      color: cs.primaryContainer,
      child: SafeArea(
        bottom: false,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
          child: Row(
            children: [
              const Icon(Icons.groups, size: 20),
              const SizedBox(width: 8),
              Text(
                'Groups (${widget.groups.length})',
                style: Theme.of(
                  context,
                ).textTheme.titleMedium?.copyWith(color: cs.onPrimaryContainer),
              ),
              const Spacer(),
              IconButton(
                icon: const Icon(Icons.add),
                tooltip: 'Create or join a group',
                onPressed: _openCreateDialog,
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _emptyState() {
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.groups_outlined, size: 48, color: Colors.grey[400]),
          const SizedBox(height: 8),
          FutureBuilder<String>(
            future: widget.nodeApi.emptyGroupListPlaceholder(),
            builder: (context, snapshot) => Text(
              snapshot.data ?? 'No groups yet. Create or join one!',
              style: TextStyle(color: Colors.grey[500]),
            ),
          ),
        ],
      ),
    );
  }

  Widget _groupRow(MobileGroup group) {
    final members = group.memberCount.toInt();
    return ListTile(
      leading: const CircleAvatar(child: Icon(Icons.groups)),
      title: Text(group.displayName),
      subtitle: Text(members == 1 ? '1 member' : '$members members'),
      trailing: widget.onDeleteGroup == null
          ? const Icon(Icons.chevron_right)
          : _groupMenu(group),
      onTap: () => widget.onOpenGroup(group),
    );
  }

  Widget _groupMenu(MobileGroup group) {
    return PopupMenuButton<String>(
      tooltip: 'Group actions',
      onSelected: (value) {
        if (value == 'leave') _confirmLeave(group);
      },
      itemBuilder: (_) => [
        PopupMenuItem(value: 'leave', child: Text(_leaveMenuLabel)),
      ],
    );
  }
}

/// Modal dialog for creating (or joining) a public group by name. Submitting
/// calls [onCreateGroup] and pops with the group name on success, or shows an
/// error snackbar (and stays open) on failure.
class _CreateGroupDialog extends StatefulWidget {
  const _CreateGroupDialog({
    required this.onCreateGroup,
    required this.nodeApi,
  });
  final Future<void> Function(String) onCreateGroup;
  final NodeApi nodeApi;

  @override
  State<_CreateGroupDialog> createState() => _CreateGroupDialogState();
}

class _CreateGroupDialogState extends State<_CreateGroupDialog> {
  final _controller = TextEditingController();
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
    if (name.isEmpty) return;
    setState(() => _submitting = true);
    try {
      await widget.onCreateGroup(name);
      if (mounted) Navigator.of(context).pop(name);
    } catch (e) {
      final message = await resolveNotice(
        () => widget.nodeApi.groupCreateFailedNotice(error: e.toString()),
        fallback: 'Could not create/join group: $e',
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
      title: const Text('Create or join a group'),
      content: TextField(
        controller: _controller,
        autofocus: true,
        onChanged: _clearError,
        decoration: InputDecoration(
          labelText: 'Group name',
          hintText: 'e.g. rust-lang',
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
              : const Text('Create'),
        ),
      ],
    );
  }
}
