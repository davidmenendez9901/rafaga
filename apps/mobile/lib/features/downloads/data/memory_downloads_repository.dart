import 'dart:async';

import '../domain/download.dart';
import '../domain/notice.dart';
import '../domain/downloads_repository.dart';

/// Keeps downloads in memory and never transfers anything. Used by tests
/// and until the Rust bridge is built for Android.
class MemoryDownloadsRepository implements DownloadsRepository {
  MemoryDownloadsRepository([
    List<Download> initial = const [],
    List<Notice> notices = const [],
  ]) : _items = [...initial],
       _notices = [...notices],
       _nextId = initial.fold(0, (m, d) => d.id > m ? d.id : m) + 1;

  final List<Download> _items;
  final List<Notice> _notices;
  DateTime? _seenAt;

  @override
  Future<List<Notice>> notices() async => List.unmodifiable(_notices);

  @override
  Future<void> clearNotices() async {
    _notices.clear();
    _emit();
  }

  @override
  Future<DateTime?> noticesSeenAt() async => _seenAt;

  @override
  Future<void> markNoticesSeen(DateTime at) async => _seenAt = at;

  int _nextId;
  final _changes = StreamController<List<Download>>.broadcast();

  void _emit() => _changes.add(List.unmodifiable(_items));

  @override
  Stream<List<Download>> watch() async* {
    yield List.unmodifiable(_items);
    yield* _changes.stream;
  }

  @override
  Future<int> add(String url) async {
    final link = normalizeLink(url);
    if (link == null) {
      throw ArgumentError.value(url, 'url', 'not an http(s) link');
    }
    final name = Uri.parse(link).pathSegments
        .where((s) => s.isNotEmpty)
        .lastOrNull;
    final id = _nextId++;
    _items.insert(
      0,
      Download(
        id: id,
        url: link,
        fileName: name ?? 'download',
        status: DownloadStatus.downloading,
      ),
    );
    _emit();
    return id;
  }

  void _update(int id, Download Function(Download) f) {
    final i = _items.indexWhere((d) => d.id == id);
    if (i < 0) return;
    _items[i] = f(_items[i]);
    _emit();
  }

  @override
  Future<void> pause(int id) async =>
      _update(id, (d) => d.copyWith(status: DownloadStatus.paused, speed: 0));

  @override
  Future<void> resume(int id) async => _update(
    id,
    (d) => d.copyWith(status: DownloadStatus.downloading, error: null),
  );

  @override
  Future<void> remove(int id, {bool deleteFile = false}) async {
    _items.removeWhere((d) => d.id == id);
    _emit();
  }
}
