import 'package:flutter/services.dart';

/// What the phone says when Ráfaga leaves the screen with downloads still
/// going: iOS pauses an app it no longer shows, so a local notification
/// tells the user they wait for them.
abstract interface class AwayNotices {
  /// Asks once for permission to notify (iOS shows its prompt only once).
  Future<void> ask();

  /// Posts the notification now, as the app leaves the screen.
  Future<void> leaving({required String title, required String body});

  /// Removes it once the user is back.
  Future<void> back();
}

/// iOS: `rafaga/away` in AppDelegate.swift.
class IosAwayNotices implements AwayNotices {
  const IosAwayNotices();

  static const _channel = MethodChannel('rafaga/away');

  Future<void> _call(String method, [Object? args]) async {
    try {
      await _channel.invokeMethod<void>(method, args);
    } on PlatformException {
      // No permission or no notification center: nothing to show.
    }
  }

  @override
  Future<void> ask() => _call('ask');

  @override
  Future<void> leaving({required String title, required String body}) =>
      _call('leaving', {'title': title, 'body': body});

  @override
  Future<void> back() => _call('back');
}

/// Where Ráfaga stops when it leaves the screen; null elsewhere (Android
/// keeps downloading in its foreground service).
AwayNotices? platformAwayNotices(TargetPlatform platform) =>
    platform == TargetPlatform.iOS ? const IosAwayNotices() : null;
