// Notification delivery adapter (US-027 sounds, US-028 system notifications).
//
// Rust owns the policy and the display text: incoming message events carry a
// ready-to-show [MessageNotification]. This file is the *only* place Dart
// decides whether to deliver it (focus suppression) and how (sound / system
// notification per platform). Screens just publish which conversation is on
// screen; they never touch a platform channel themselves.
//
// Desktop sound/system delivery sit behind injectable seams so widget tests
// exercise the real focus/suppression logic without a MethodChannel or a
// browser. The browser-only JS primitives live in
// `notifications_platform_web.dart`, selected by a conditional import so this
// file compiles on the native VM too.
library;

import 'package:flutter/foundation.dart' show debugPrint, kIsWeb;
import 'package:flutter/services.dart';

import 'package:p2p_app_flutter/src/rust/notifications.dart' as api;
import 'ui_utils.dart' show isAndroid, isLinux;
import 'notifications_platform.dart'
    if (dart.library.js_interop) 'notifications_platform_web.dart';

/// Alias so callers read naturally while avoiding the browser `Notification`
/// name that the generated Rust type would otherwise shadow.
typedef MessageNotification = api.Notification;

const MethodChannel _channel = MethodChannel(
  'com.example.p2p_app_flutter/notifications',
);

const MethodChannel _trayChannel = MethodChannel('p2p_app_flutter/tray');

/// Best-effort tray attention indicator (Linux desktop). No-op on other
/// platforms.
Future<void> setTrayAttention(bool attention) async {
  if (kIsWeb || !isLinux) return;
  try {
    await _trayChannel.invokeMethod<void>('setAttention', attention);
  } catch (_) {
    // Tray not available (non-desktop build or no tray).
  }
}

/// Injectable sound delivery. Replaced in tests.
typedef SoundDelivery = Future<void> Function();

/// Injectable system-notification delivery. Replaced in tests.
typedef SystemDelivery =
    Future<void> Function({required String title, required String body});

SoundDelivery soundDelivery = _deliverSound;
SystemDelivery systemDelivery = _deliverSystem;

class _FocusEntry {
  const _FocusEntry(this.token, this.key);

  final int token;
  final String? key;
}

/// Guard for one screen's contribution to the focus stack.
///
/// A screen releases its guard in `dispose`. Releasing is deliberately a no-op
/// after the app has published a new focus (for example from a bottom-nav tap),
/// so a closing screen can never overwrite the destination tab or chat.
class ConversationFocusGuard {
  const ConversationFocusGuard._(this._token);

  final int _token;

  /// Restore the focus that was visible before this guard was pushed, unless a
  /// newer focus has already replaced it.
  void release() => _releaseFocus(_token);
}

/// Base focus set by the shell: `broadcast`, `dm:<peer-id>`,
/// `group:<group-id>`, or null when no chat is on screen.
String? _baseFocus;

/// Screens push an entry for as long as they are visible. The last entry (or
/// the base focus) is the conversation whose notifications are suppressed.
final List<_FocusEntry> _focusStack = <_FocusEntry>[];

int _nextFocusToken = 0;

String? get _focusedConversation =>
    _focusStack.isEmpty ? _baseFocus : _focusStack.last.key;

/// Whether the app is in the foreground. Background apps must notify even for
/// the previously-focused conversation.
bool _inForeground = true;

/// Publish the conversation currently on screen, discarding any screen-local
/// focus entries. `null` clears the focus.
void setFocusedConversation(String? key) {
  _baseFocus = key;
  _focusStack.clear();
}

/// Take over focus while a screen is open. `null` is a valid pushed focus: a
/// Peer Info page over a chat must not suppress that chat's notifications.
/// The screen must release the returned guard in `dispose`.
ConversationFocusGuard pushFocusedConversation(String? key) {
  final token = ++_nextFocusToken;
  _focusStack.add(_FocusEntry(token, key));
  return ConversationFocusGuard._(token);
}

void _releaseFocus(int token) {
  final index = _focusStack.indexWhere((entry) => entry.token == token);
  if (index < 0) return;
  _focusStack.removeRange(index, _focusStack.length);
}

/// Track foreground state so background messages notify even for the last
/// focused conversation (US-028).
void setAppInForeground(bool value) {
  _inForeground = value;
  if (value) {
    // Clear tray "needs attention" when the app returns to foreground.
    // ignore: discarded_futures
    setTrayAttention(false);
  }
}

/// Deliver a Rust-built notification, applying the single suppression rule:
/// skip when the app is foregrounded *and* that exact conversation is visible.
/// A transport/permission failure is swallowed — notifications are best effort
/// and must never break the message pump.
Future<void> deliverNotification(MessageNotification? notification) async {
  final n = notification;
  if (n == null) return;
  if (_inForeground && _focusedConversation == n.conversationKey) return;

  if (n.sound) {
    try {
      await soundDelivery();
    } catch (e) {
      debugPrint('notification sound failed: $e');
    }
  }
  if (n.desktop) {
    try {
      await systemDelivery(title: n.title, body: n.body);
    } catch (e) {
      debugPrint('system notification failed: $e');
    }
  }
  // Signal unread/attention on the desktop tray when a notification was shown.
  await setTrayAttention(true);
}

// --- Default platform adapters ---

Future<void> _deliverSound() async {
  if (kIsWeb) {
    await platformBeep();
  } else if (isAndroid) {
    await _channel.invokeMethod<void>('playSound');
  } else if (isLinux) {
    await platformBeep();
  }
  // Other native desktop builds have no platform audio adapter; the browser
  // frontend is the primary desktop path and delivers sound via
  // notifications_platform_web.
}

Future<void> _deliverSystem({
  required String title,
  required String body,
}) async {
  if (kIsWeb) {
    await platformShowNotification(title, body);
  } else if (isAndroid) {
    await _channel.invokeMethod<void>('show', {'title': title, 'body': body});
  } else if (isLinux) {
    await platformShowNotification(title, body);
  }
}

/// Ask the platform for permission to show system notifications. Called when
/// the user enables the desktop channel. Native Android's `POST_NOTIFICATIONS`
/// grant is handled when the foreground service is created; the web browser
/// prompt is triggered here. Linux uses best-effort `notify-send` (no prompt).
Future<void> requestNotificationPermission() => platformRequestPermission();

/// Send a test notification regardless of focus/conversation suppression.
/// Used by Settings so the user can confirm the desktop channel works.
Future<void> sendTestNotification({
  bool sound = true,
  bool desktop = true,
}) async {
  if (sound) {
    await soundDelivery();
  }
  if (desktop) {
    await systemDelivery(
      title: 'P2P-Chat',
      body: 'Test notification from P2P-Chat.',
    );
  }
}
