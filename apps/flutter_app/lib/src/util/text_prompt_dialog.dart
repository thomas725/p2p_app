import 'package:flutter/material.dart';

/// A text prompt whose controller lives exactly as long as the dialog route.
///
/// Creating a `TextEditingController` in the caller and disposing it as soon as
/// `showDialog` completes is too early: the route is still animating out and
/// its `TextField` keeps rebuilding. Callers receive the trimmed text as the
/// route result, so they never reach into a disposed controller.
class OwnedTextPromptDialog extends StatefulWidget {
  const OwnedTextPromptDialog({
    super.key,
    required this.title,
    required this.hintText,
    required this.actionLabel,
    this.labelText,
    this.initialText = '',
    this.description,
    this.fieldKey,
    this.confirmKey,
    this.maxLines = 1,
    this.minLines,
    this.allowEmptySubmit = false,
    this.errorText,
  });

  final String title;
  final String hintText;
  final String actionLabel;
  final String? labelText;
  final String initialText;
  final String? description;
  final Key? fieldKey;
  final Key? confirmKey;
  final int maxLines;
  final int? minLines;

  /// Let an empty field pop with `''` instead of keeping the dialog open.
  /// Callers that do this own the empty-input feedback (e.g. a SnackBar).
  final bool allowEmptySubmit;

  /// Error to show under the field when the dialog is re-opened after a
  /// rejected submission. Editing the text clears it.
  final String? errorText;

  @override
  State<OwnedTextPromptDialog> createState() => _OwnedTextPromptDialogState();
}

class _OwnedTextPromptDialogState extends State<OwnedTextPromptDialog> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.initialText,
  );
  String? _error;

  @override
  void initState() {
    super.initState();
    _error = widget.errorText;
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _clearError(String _) {
    if (_error == null) return;
    setState(() => _error = null);
  }

  void _submit() {
    final value = _controller.text.trim();
    if (value.isEmpty && !widget.allowEmptySubmit) return;
    Navigator.pop(context, value);
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text(widget.title),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (widget.description != null) ...[
            Text(widget.description!),
            const SizedBox(height: 12),
          ],
          TextField(
            key: widget.fieldKey,
            controller: _controller,
            autofocus: true,
            maxLines: widget.maxLines,
            minLines: widget.minLines,
            onChanged: _clearError,
            onSubmitted: (_) => _submit(),
            decoration: InputDecoration(
              labelText: widget.labelText,
              hintText: widget.hintText,
              errorText: _error,
              border: const OutlineInputBorder(),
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
          key: widget.confirmKey,
          onPressed: _submit,
          child: Text(widget.actionLabel),
        ),
      ],
    );
  }
}
