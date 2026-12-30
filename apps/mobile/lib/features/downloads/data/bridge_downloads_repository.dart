import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../../../src/rust/api.dart' as engine;
import '../domain/download.dart';
import '../domain/notice.dart';
import '../domain/downloads_repository.dart';

/// The real repository: the Rust core through flutter_rust_bridge. The
/// engine must be started first (`engine.startEngine` in `main`).
class BridgeDownloadsRepository implements DownloadsRepository {
  @override
  Stream<List<Download>> watch() => engine.watchDownloads().map(
    // The core lists oldest first; the UI shows the newest on top.
    (list) => list.map(_toDownload).toList()..sort((a, b) => b.id - a.id),
  );

  @override
  Future<int> add(String url) async {
    final link = normalizeLink(url);
    if (link == null) {
      throw ArgumentError.value(url, 'url', 'not an http(s) link');
    }
    final id = await engine.addDownload(url: link);
    await ensureBackground();
    return id;
  }

  @override
  Future<void> pause(int id) => engine.pauseDownload(id: id);

  @override
  Future<void> resume(int id) async {
    await engine.resumeDownload(id: id);
    await ensureBackground();
  }

  @override
  Future<void> remove(int id, {bool deleteFile = false}) =>
      engine.removeDownload(id: id, deleteFile: deleteFile);

  @override
  Future<List<Notice>> notices() async => [
    for (final n in await engine.notices())
      Notice(
        at: DateTime.fromMillisecondsSinceEpoch(n.at),
        id: n.id,
        kind: n.kind,
        name: n.name,
        detail: n.detail,
        completed: n.completed,
        failed: n.failed,
      ),
  ];

  @override
  Future<void> clearNotices() => engine.clearNotices();

  @override
  Future<DateTime?> noticesSeenAt() async {
    final ms = int.tryParse(await engine.uiSetting(key: _seenKey) ?? '');
    return ms == null ? null : DateTime.fromMillisecondsSinceEpoch(ms);
  }

  @override
  Future<void> markNoticesSeen(DateTime at) =>
      engine.setUiSetting(key: _seenKey, value: '${at.millisecondsSinceEpoch}');
}

const _seenKey = 'noticesSeenAt';

const _background = MethodChannel('rafaga/background');

/// Makes sure Android keeps downloading with the app in the background or
/// the screen off (a user-initiated job or a foreground service, see
/// `Background.kt`). Must run while the app is visible.
Future<void> ensureBackground() async {
  try {
    await _background.invokeMethod<void>('ensure');
  } on MissingPluginException {
    // Not on Android (tests, desktop runs).
  } on PlatformException catch (e) {
    // The download itself was added; only keeping it alive failed.
    debugPrint('background: $e');
  }
}

/// Wi-Fi-only and charging-only, kept by Android (the background job needs
/// them without Flutter). `supported` is false below Android 14 and where
/// there is no Android side: the app then hides both settings.
Future<({bool supported, bool wifiOnly, bool chargingOnly})>
backgroundConditions() async {
  try {
    final m = await _background.invokeMapMethod<String, bool>('conditions');
    return (
      supported: m?['supported'] ?? false,
      wifiOnly: m?['wifiOnly'] ?? false,
      chargingOnly: m?['chargingOnly'] ?? false,
    );
  } on MissingPluginException {
    return (supported: false, wifiOnly: false, chargingOnly: false);
  } on PlatformException catch (e) {
    debugPrint('background: $e');
    return (supported: false, wifiOnly: false, chargingOnly: false);
  }
}

Future<void> setBackgroundConditions({
  required bool wifiOnly,
  required bool chargingOnly,
}) async {
  try {
    await _background.invokeMethod<void>('setConditions', {
      'wifiOnly': wifiOnly,
      'chargingOnly': chargingOnly,
    });
  } on MissingPluginException {
    // Not on Android.
  } on PlatformException catch (e) {
    debugPrint('background: $e');
  }
}

Download _toDownload(engine.EngineDownload d) => Download(
  id: d.id,
  url: d.url,
  fileName: d.fileName,
  filePath: d.filePath,
  totalSize: d.totalSize,
  downloaded: d.downloaded,
  status: switch (d.state) {
    engine.EngineState.queued => DownloadStatus.queued,
    engine.EngineState.downloading => DownloadStatus.downloading,
    engine.EngineState.paused => DownloadStatus.paused,
    engine.EngineState.completed => DownloadStatus.completed,
    engine.EngineState.failed => DownloadStatus.failed,
  },
  error: d.error,
  speed: d.speed,
  segments: [for (final f in d.segments) f.toDouble()],
  background: d.background,
);
