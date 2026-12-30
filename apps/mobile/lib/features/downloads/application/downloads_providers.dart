import 'package:flutter/foundation.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../data/bridge_downloads_repository.dart';
import '../data/away_notices.dart';
import '../data/file_actions.dart';
import '../data/shared_links.dart';
import '../domain/download.dart';
import '../domain/downloads_repository.dart';
import '../domain/notice.dart';

part 'downloads_providers.g.dart';

/// The engine behind the UI (the Rust core; tests override it with
/// `MemoryDownloadsRepository`). Kept alive: downloads go on while no screen
/// watches them.
@Riverpod(keepAlive: true)
DownloadsRepository downloadsRepository(Ref ref) => BridgeDownloadsRepository();

@riverpod
Stream<List<Download>> downloads(Ref ref) =>
    ref.watch(downloadsRepositoryProvider).watch();

/// Files and the share sheet for this platform (tests override it).
@Riverpod(keepAlive: true)
FileActions? Function(TargetPlatform) fileActions(Ref ref) =>
    platformFileActions;

/// The notice for leaving with downloads running (tests override it).
@Riverpod(keepAlive: true)
AwayNotices? Function(TargetPlatform) awayNotices(Ref ref) =>
    platformAwayNotices;

/// Text shared from other apps, for the add sheet (tests override it).
@Riverpod(keepAlive: true)
Stream<String> Function() sharedTextSource(Ref ref) => sharedTexts;

/// iOS: links from the Share extension (tests override it).
@Riverpod(keepAlive: true)
Future<List<String>> Function()? Function(TargetPlatform) sharedInbox(
  Ref ref,
) => platformSharedInbox;

/// The notification center's history and whether any of it is new since
/// the user last looked. Refreshed whenever the list changes, which is when
/// the engine records a notice.
@riverpod
Future<({List<Notice> notices, bool unread})> notices(Ref ref) async {
  ref.watch(downloadsProvider);
  final repo = ref.watch(downloadsRepositoryProvider);
  final all = await repo.notices();
  final seen = await repo.noticesSeenAt();
  return (
    notices: all,
    unread: all.isNotEmpty && (seen == null || all.first.at.isAfter(seen)),
  );
}
