import '../../../src/rust/api.dart' as engine;
import '../domain/download.dart';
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
  Future<void> add(String url) async {
    final link = normalizeLink(url);
    if (link == null) {
      throw ArgumentError.value(url, 'url', 'not an http(s) link');
    }
    await engine.addDownload(url: link);
  }

  @override
  Future<void> pause(int id) => engine.pauseDownload(id: id);

  @override
  Future<void> resume(int id) => engine.resumeDownload(id: id);

  @override
  Future<void> remove(int id, {bool deleteFile = false}) =>
      engine.removeDownload(id: id, deleteFile: deleteFile);
}

Download _toDownload(engine.EngineDownload d) => Download(
  id: d.id,
  url: d.url,
  fileName: d.fileName,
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
);
