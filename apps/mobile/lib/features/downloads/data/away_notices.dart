import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';

import '../../../src/rust/api.dart' as engine;

/// Texts the notifications use, in the app's language. iOS may show them
/// while the app is not running, so they travel with the hand-off.
class AwayTexts {
  const AwayTexts({
    this.title,
    this.body,
    required this.done,
    required this.failed,
    required this.open,
    required this.retry,
  });

  /// The notification posted on leaving; none when both are null.
  final String? title;
  final String? body;

  /// "{name}" stands for the file name.
  final String done;
  final String failed;
  final String open;
  final String retry;
}

/// What came back from the background.
class AwayReturn {
  const AwayReturn({required this.ids, required this.bytes});

  /// Downloads that went on in the background.
  final List<int> ids;

  /// Bytes iOS downloaded meanwhile.
  final int bytes;

  static const none = AwayReturn(ids: [], bytes: 0);
}

/// A notification action the user tapped.
enum AwayActionKind { open, retry }

class AwayAction {
  const AwayAction(this.kind, this.id);
  final AwayActionKind kind;
  final int id;
}

/// What happens when Ráfaga leaves the screen. iOS suspends an app it no
/// longer shows, so the downloads go to iOS's background transfers and
/// come back when the app does.
abstract interface class AwayNotices {
  /// Asks once for permission to notify (iOS shows its prompt only once).
  Future<void> ask();

  /// Hands the running downloads to the system and posts a notification.
  /// `texts` gets the names of the downloads handed off (empty: none could
  /// be, they wait for the app).
  Future<void> leaving(AwayTexts Function(List<String> handedOff) texts);

  /// Takes them back. Null while the app is still in the background (iOS
  /// launched it for transfer events). `resume`: the engine continues them.
  Future<AwayReturn?> back({bool resume = true});

  /// The notification action tapped last, once.
  Future<AwayAction?> takeAction();

  /// Fires when a notification action is tapped while the app runs.
  Stream<void> get actions;
}

/// iOS: `rafaga/away` in AppDelegate.swift and the engine's hand-off.
class IosAwayNotices implements AwayNotices {
  IosAwayNotices() {
    _channel.setMethodCallHandler((call) async {
      if (call.method == 'action') _actions.add(null);
    });
  }

  static const _channel = MethodChannel('rafaga/away');

  /// At most this many bytes per background transfer: a transfer still
  /// running when the app comes back is lost, so smaller is cheaper; more
  /// transfers cost iOS little.
  static const maxRange = 16 * 1024 * 1024;

  final _actions = StreamController<void>.broadcast();

  @override
  Stream<void> get actions => _actions.stream;

  Future<T?> _call<T>(String method, [Object? args]) async {
    try {
      return await _channel.invokeMethod<T>(method, args);
    } on PlatformException {
      // No permission or no notification center.
      return null;
    } on MissingPluginException {
      // No native side (widget tests).
      return null;
    }
  }

  @override
  Future<void> ask() => _call<void>('ask');

  @override
  Future<void> leaving(AwayTexts Function(List<String>) texts) async {
    var plan = const <engine.EngineHandoff>[];
    try {
      // Plain http only in debug builds, for the local test server (iOS
      // refuses it elsewhere).
      plan = await engine.handOff(maxRange: maxRange, allowHttp: kDebugMode);
    } catch (_) {
      // Engine not started: nothing to hand off.
    }
    final t = texts([for (final h in plan) h.fileName]);
    await _call<void>('leaving', {
      'plan': [
        for (final h in plan)
          {
            'id': h.id,
            'url': h.url,
            'name': h.fileName,
            'path': h.filePath,
            'total': h.totalSize,
            'ifRange': ?h.ifRange,
            'referer': ?h.referer,
            'userAgent': ?h.userAgent,
            'cookies': ?h.cookies,
            'ranges': [
              for (final r in h.ranges) [r.segmentId, r.start, r.end],
            ],
          },
      ],
      'title': ?t.title,
      'body': ?t.body,
      'texts': {
        'done': t.done,
        'failed': t.failed,
        'open': t.open,
        'retry': t.retry,
      },
    });
  }

  @override
  Future<AwayReturn?> back({bool resume = true}) async {
    final r = await _call<Map<Object?, Object?>>('back');
    if (r == null || r['active'] != true) return null;
    final done = [
      for (final id in (r['done'] as List<Object?>? ?? const [])) id as int,
    ];
    try {
      final t = await engine.takeBack(
        done: Int64List.fromList(done),
        resume: resume,
      );
      return AwayReturn(
        ids: [for (final id in t.ids) id.toInt()],
        bytes: t.bytes.toInt(),
      );
    } catch (_) {
      return AwayReturn.none;
    }
  }

  @override
  Future<AwayAction?> takeAction() async {
    final r = await _call<Map<Object?, Object?>>('takeAction');
    final id = r?['id'];
    if (id is! int) return null;
    return AwayAction(
      r?['kind'] == 'retry' ? AwayActionKind.retry : AwayActionKind.open,
      id,
    );
  }
}

/// Where Ráfaga stops when it leaves the screen; null elsewhere (Android
/// keeps downloading in its foreground service).
AwayNotices? platformAwayNotices(TargetPlatform platform) =>
    platform == TargetPlatform.iOS ? _ios ??= IosAwayNotices() : null;

IosAwayNotices? _ios;
