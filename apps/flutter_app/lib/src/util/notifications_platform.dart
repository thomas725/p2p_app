// Native notification primitives.
//
// The web build selects `notifications_platform_web.dart` via the conditional
// import in `notifications.dart`; on native targets this file is used. Android
// sound/system notifications are delivered through the MethodChannel in
// `notifications.dart`. Linux desktop gets best-effort sound/notification
// commands; other native desktop builds remain no-ops (the browser frontend is
// the primary desktop path and delivers both channels through the web
// implementation).

import 'dart:io';

import 'package:flutter/foundation.dart' show visibleForTesting;

import 'ui_utils.dart' show isLinux;

/// Process runner seam for tests. Defaults to [Process.run].
@visibleForTesting
typedef ProcessRunner = Future<ProcessResult> Function(
  String executable,
  List<String> arguments,
);

ProcessRunner _processRunner = Process.run;

/// Override the process runner in tests.
@visibleForTesting
void setProcessRunnerForTest(ProcessRunner? runner) {
  _processRunner = runner ?? Process.run;
}

Future<ProcessResult> _run(String executable, List<String> arguments) {
  return _processRunner(executable, arguments);
}

/// Best-effort desktop notification sound. No-op on non-Linux native targets.
Future<void> platformBeep() async {
  if (!isLinux) return;
  const candidates = <List<String>>[
    <String>['canberra-gtk-play', '-i', 'message-new-instant'],
    <String>[
      'pw-play',
      '--volume',
      '0.4',
      '/usr/share/sounds/freedesktop/stereo/message-new-instant.oga',
    ],
    <String>['paplay', '/usr/share/sounds/freedesktop/stereo/message-new-instant.oga'],
  ];
  for (final cmd in candidates) {
    try {
      final result = await _run(cmd.first, cmd.sublist(1));
      if (result.exitCode == 0) return;
    } on Object {
      // Try next candidate.
    }
  }
}

/// Best-effort Linux desktop notification.
///
/// Tries `notify-send` first, then a direct `gdbus` call to the freedesktop
/// Notifications service (works on systems without notify-send, e.g. NixOS
/// minimal desktops). Fails silently when no notification daemon/tool is
/// available so a headless/CI run is unaffected. No-op on non-Linux native
/// targets.
Future<void> platformShowNotification(String title, String body) async {
  if (!isLinux) return;
  try {
    final result = await _run('notify-send', <String>[
      '--app-name=P2P-Chat',
      title,
      body,
    ]);
    if (result.exitCode == 0) return;
  } on Object {
    // Fall through to gdbus.
  }
  try {
    await _run('gdbus', <String>[
      'call',
      '--session',
      '--dest',
      'org.freedesktop.Notifications',
      '--object-path',
      '/org/freedesktop/Notifications',
      '--method',
      'org.freedesktop.Notifications.Notify',
      'P2P-Chat',
      '0',
      '',
      title,
      body,
      '[]',
      '{}',
      '5000',
    ]);
  } on Object {
    // No notification daemon/tool available; best effort.
  }
}

/// No browser permission prompt on native targets (Android's POST_NOTIFICATIONS
/// grant is handled when the foreground service starts; Linux desktop needs no
/// permission prompt).
Future<void> platformRequestPermission() async {}
