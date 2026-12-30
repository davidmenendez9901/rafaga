import 'package:freezed_annotation/freezed_annotation.dart';

part 'download.freezed.dart';

/// Same states as the Rust core's `Status`.
enum DownloadStatus { queued, downloading, paused, completed, failed }

/// One download as the list shows it (mirrors the core's `DownloadView`).
@freezed
abstract class Download with _$Download {
  const Download._();

  const factory Download({
    required int id,
    required String url,
    required String fileName,

    /// Where the file is on disk; empty where unknown (tests).
    @Default('') String filePath,
    int? totalSize,
    @Default(0) int downloaded,
    @Default(DownloadStatus.queued) DownloadStatus status,
    String? error,

    /// Bytes per second while downloading; 0 otherwise.
    @Default(0) int speed,

    /// Fill of each connection's byte range (0.0–1.0), in file order.
    @Default(<double>[]) List<double> segments,

    /// iOS: handed to the system's background transfers until the app
    /// takes it back.
    @Default(false) bool background,
  }) = _Download;

  /// 0.0–1.0, or null while the size is unknown.
  double? get progress {
    final total = totalSize;
    if (total == null || total <= 0) return null;
    return (downloaded / total).clamp(0.0, 1.0);
  }

  bool get canPause =>
      status == DownloadStatus.downloading || status == DownloadStatus.queued;

  bool get canResume =>
      status == DownloadStatus.paused || status == DownloadStatus.failed;
}
