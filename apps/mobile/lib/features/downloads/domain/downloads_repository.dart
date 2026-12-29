import 'download.dart';
import 'notice.dart';

/// What the UI needs from the engine. The real implementation talks to the
/// Rust core through flutter_rust_bridge; tests use an in-memory one.
abstract interface class DownloadsRepository {
  /// The whole list, newest first, each time anything changes.
  Stream<List<Download>> watch();

  /// Adds an http(s) link and starts it; returns its id. Throws
  /// [ArgumentError] for anything else.
  Future<int> add(String url);

  Future<void> pause(int id);

  Future<void> resume(int id);

  /// Removes it from the list; with [deleteFile], also the file on disk.
  Future<void> remove(int id, {bool deleteFile = false});

  /// The notification center's history, newest first.
  Future<List<Notice>> notices();

  Future<void> clearNotices();

  /// When the user last opened the notification center (for the dot on
  /// the bell); null if never.
  Future<DateTime?> noticesSeenAt();

  Future<void> markNoticesSeen(DateTime at);
}

/// The link the add sheet accepts: one http(s) URL, trimmed.
String? normalizeLink(String text) {
  final t = text.trim();
  if (t.isEmpty || t.contains(RegExp(r'\s'))) return null;
  final uri = Uri.tryParse(t);
  if (uri == null || !uri.hasAuthority) return null;
  if (uri.scheme != 'http' && uri.scheme != 'https') return null;
  return t;
}

/// The first http(s) link in text shared from another app, which may wrap
/// it in words ("Look at this: https://…"). Null when there is none.
String? findLink(String text) {
  for (final m in RegExp(
    r'https?://\S+',
    caseSensitive: false,
  ).allMatches(text)) {
    // Punctuation that ends a sentence or closes brackets around the link.
    final candidate = m[0]!.replaceFirst(RegExp(r'''[.,;:!?)\]}>'"»]+$'''), '');
    final link = normalizeLink(candidate);
    if (link != null) return link;
  }
  return null;
}
