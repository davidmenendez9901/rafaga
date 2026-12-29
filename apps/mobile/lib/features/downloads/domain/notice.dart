/// One entry of the notification center (plan.md §6b), newest first. The
/// engine records them even while only Android's background job runs.
class Notice {
  const Notice({
    required this.at,
    required this.id,
    required this.kind,
    this.name = '',
    this.detail,
    this.completed = 0,
    this.failed = 0,
  });

  final DateTime at;

  /// The download, or 0 for queue-wide notices.
  final int id;

  /// The desktop's notice key: completed, failed, linkExpired, fileChanged,
  /// checksumMismatch, lowDiskSpace, waiting, restored, queueFinished,
  /// dataCap.
  final String kind;
  final String name;
  final String? detail;

  /// queueFinished only.
  final int completed;
  final int failed;

  /// Problems that the Retry button can fix.
  bool get retryable =>
      kind == 'failed' || kind == 'checksumMismatch' || kind == 'fileChanged';

  bool get isProblem =>
      retryable || kind == 'linkExpired' || kind == 'lowDiskSpace';
}
