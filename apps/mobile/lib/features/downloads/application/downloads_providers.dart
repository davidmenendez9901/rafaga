import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../data/memory_downloads_repository.dart';
import '../domain/download.dart';
import '../domain/downloads_repository.dart';

part 'downloads_providers.g.dart';

/// The engine behind the UI. Kept alive: downloads go on while no screen
/// watches them.
@Riverpod(keepAlive: true)
DownloadsRepository downloadsRepository(Ref ref) => MemoryDownloadsRepository();

@riverpod
Stream<List<Download>> downloads(Ref ref) =>
    ref.watch(downloadsRepositoryProvider).watch();
