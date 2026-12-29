import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../data/bridge_downloads_repository.dart';
import '../data/shared_links.dart';
import '../domain/download.dart';
import '../domain/downloads_repository.dart';

part 'downloads_providers.g.dart';

/// The engine behind the UI (the Rust core; tests override it with
/// `MemoryDownloadsRepository`). Kept alive: downloads go on while no screen
/// watches them.
@Riverpod(keepAlive: true)
DownloadsRepository downloadsRepository(Ref ref) => BridgeDownloadsRepository();

@riverpod
Stream<List<Download>> downloads(Ref ref) =>
    ref.watch(downloadsRepositoryProvider).watch();

/// Text shared from other apps, for the add sheet (tests override it).
@Riverpod(keepAlive: true)
Stream<String> Function() sharedTextSource(Ref ref) => sharedTexts;
