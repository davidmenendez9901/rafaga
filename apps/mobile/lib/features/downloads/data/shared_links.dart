import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

const _share = MethodChannel('rafaga/share');

/// Text other apps share to Ráfaga ("Share → Ráfaga", see MainActivity):
/// first what opened the app, then each share while it is open. Empty where
/// there is no Android side (tests, desktop runs).
Stream<String> sharedTexts() {
  late final StreamController<String> controller;
  controller = StreamController<String>(
    onListen: () async {
      _share.setMethodCallHandler((call) async {
        if (call.method == 'shared' && call.arguments is String) {
          controller.add(call.arguments as String);
        }
      });
      try {
        final first = await _share.invokeMethod<String>('initial');
        if (first != null) controller.add(first);
      } on MissingPluginException {
        // Not on Android.
      } on PlatformException catch (e) {
        debugPrint('share: $e');
      }
    },
    onCancel: () => _share.setMethodCallHandler(null),
  );
  return controller.stream;
}

const _inbox = MethodChannel('rafaga/inbox');

/// iOS: links sent with "Share → Ráfaga" (the Share extension) since the
/// last call, oldest first. They were confirmed there, so they are added
/// as they are. Empty without the native side.
Future<List<String>> takeSharedInbox() async {
  try {
    return await _inbox.invokeListMethod<String>('take') ?? const [];
  } on MissingPluginException {
    return const [];
  } on PlatformException catch (e) {
    debugPrint('inbox: $e');
    return const [];
  }
}

/// Where the Share extension's links come from on this platform.
Future<List<String>> Function()? platformSharedInbox(TargetPlatform p) =>
    p == TargetPlatform.iOS ? takeSharedInbox : null;
