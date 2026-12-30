import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../../app/theme/tokens.dart';
import '../../../l10n/app_localizations.dart';
import '../application/downloads_providers.dart';
import '../domain/download.dart';
import 'format.dart';

String statusLabel(AppLocalizations l, DownloadStatus s) => switch (s) {
  DownloadStatus.queued => l.statusQueued,
  DownloadStatus.downloading => l.statusDownloading,
  DownloadStatus.paused => l.statusPaused,
  DownloadStatus.completed => l.statusCompleted,
  DownloadStatus.failed => l.statusFailed,
};

/// The row's status, or that iOS continues it in the background.
String downloadLabel(AppLocalizations l, Download d) =>
    d.background ? l.bgRowState : statusLabel(l, d.status);

/// Colour of the progress bar and status label, as in the desktop rows.
Color statusColor(RafagaColors c, DownloadStatus s) => switch (s) {
  DownloadStatus.completed => c.success,
  DownloadStatus.failed => c.danger,
  DownloadStatus.paused => c.textMuted,
  _ => c.accent,
};

const _tabular = [FontFeature.tabularFigures()];

/// What a file is, from its extension (row badge, add-sheet preview).
enum FileKind { disk, video, audio, archive, image, app, document, other }

FileKind fileKindOf(String name) {
  final dot = name.lastIndexOf('.');
  final ext = dot < 0 ? '' : name.substring(dot + 1).toLowerCase();
  return switch (ext) {
    'iso' || 'img' || 'dmg' => FileKind.disk,
    'mp4' || 'mkv' || 'mov' || 'webm' || 'avi' => FileKind.video,
    'mp3' || 'flac' || 'm4a' || 'ogg' || 'wav' => FileKind.audio,
    'zip' || 'rar' || '7z' || 'tar' || 'gz' || 'xz' => FileKind.archive,
    'jpg' || 'jpeg' || 'png' || 'gif' || 'webp' || 'heic' => FileKind.image,
    'apk' => FileKind.app,
    'pdf' || 'doc' || 'docx' || 'txt' || 'epub' => FileKind.document,
    _ => FileKind.other,
  };
}

/// Icon for a file name, by extension (the redesign's row badge).
IconData fileIcon(String name) => switch (fileKindOf(name)) {
  FileKind.disk => Icons.album_outlined,
  FileKind.video => Icons.movie_outlined,
  FileKind.audio => Icons.music_note_outlined,
  FileKind.archive => Icons.folder_zip_outlined,
  FileKind.image => Icons.image_outlined,
  FileKind.app => Icons.android_outlined,
  FileKind.document => Icons.description_outlined,
  FileKind.other => Icons.insert_drive_file_outlined,
};

/// One download, laid out like a desktop list row: name, a 4 px bar
/// coloured by status, then sizes, speed and time left, with the status on
/// the right. Tap opens the details sheet (the desktop's inspector).
class DownloadTile extends ConsumerWidget {
  const DownloadTile({
    super.key,
    required this.download,
    this.onTap,
    this.selected = false,
  });

  final Download download;

  /// Replaces opening the detail screen (the two-pane layout selects).
  final VoidCallback? onTap;

  /// Shown in the detail pane next to the list.
  final bool selected;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final repo = ref.read(downloadsRepositoryProvider);
    final files = ref.read(fileActionsProvider)(Theme.of(context).platform);
    final d = download;
    final running = d.status == DownloadStatus.downloading;
    final active = d.canPause;
    final pct = d.progress;
    final sizes = d.totalSize == null
        ? formatBytes(d.downloaded)
        : '${formatBytes(d.downloaded)} / ${formatBytes(d.totalSize!)}';
    final meta = TextStyle(
      color: c.textMuted,
      fontSize: TextSize.xs,
      fontFeatures: _tabular,
    );
    return Material(
      color: selected ? c.accent.withValues(alpha: 0.08) : Colors.transparent,
      child: InkWell(
        onTap: onTap ?? () => showDownloadDetails(context, d.id),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(
            Space.s4,
            Space.s3 + 2,
            Space.s1,
            Space.s3 + 2,
          ),
          child: Row(
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: statusColor(c, d.status).withValues(alpha: 0.12),
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Icon(
                  fileIcon(d.fileName),
                  size: 20,
                  color: statusColor(c, d.status),
                ),
              ),
              const SizedBox(width: Space.s3),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      d.fileName,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: TextSize.md,
                        fontWeight: FontWeight.w600,
                        color: c.text,
                      ),
                    ),
                    const SizedBox(height: Space.s2),
                    ClipRRect(
                      borderRadius: BorderRadius.circular(progressHeight / 2),
                      child: LinearProgressIndicator(
                        // Unknown size while downloading: indeterminate.
                        value: pct ?? (running ? null : 0),
                        // The status for screen readers (the row only writes
                        // it when not downloading).
                        semanticsLabel: downloadLabel(l, d),
                        color: statusColor(c, d.status),
                        minHeight: progressHeight,
                      ),
                    ),
                    const SizedBox(height: Space.s2),
                    LayoutBuilder(
                      builder: (context, box) => Row(
                        children: [
                          Expanded(
                            child: Text(
                              sizes,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: meta,
                            ),
                          ),
                          const SizedBox(width: Space.s3),
                          // While downloading the bar shows the status, so the
                          // right side gives speed and time left instead. At
                          // most 60 % of the row, so a narrow list (two panes)
                          // cuts it rather than overflowing.
                          ConstrainedBox(
                            constraints: BoxConstraints(
                              maxWidth: box.maxWidth * 0.6,
                            ),
                            child: Text(
                              running
                                  ? '${l.perSecond(formatBytes(d.speed))} · ${formatEta(d.totalSize == null ? null : d.totalSize! - d.downloaded, d.speed)}'
                                  : downloadLabel(l, d),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: meta.copyWith(
                                color: switch (d.status) {
                                  _ when d.background => c.accent,
                                  DownloadStatus.completed => c.success,
                                  DownloadStatus.failed => c.danger,
                                  _ => c.textMuted,
                                },
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              if (d.status == DownloadStatus.completed && files != null)
                // iOS: a finished file opens in Quick Look (the redesign).
                Padding(
                  padding: const EdgeInsets.only(right: Space.s3),
                  child: FilledButton.tonal(
                    style: FilledButton.styleFrom(
                      minimumSize: const Size(0, 32),
                      padding: const EdgeInsets.symmetric(horizontal: Space.s3),
                      shape: const StadiumBorder(),
                      foregroundColor: c.accent,
                      backgroundColor: c.accent.withValues(alpha: 0.12),
                    ),
                    onPressed: d.filePath.isEmpty
                        ? null
                        : () => files.open(d.filePath),
                    child: Text(l.openFile),
                  ),
                )
              else
                SizedBox(
                  width: 48,
                  child: d.status == DownloadStatus.completed
                      ? null
                      : IconButton(
                          tooltip: active ? l.pause : l.resume,
                          icon: Icon(
                            active
                                ? Icons.pause_rounded
                                : Icons.play_arrow_rounded,
                          ),
                          onPressed: () =>
                              active ? repo.pause(d.id) : repo.resume(d.id),
                        ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Opens the detail screen for one download (the desktop inspector).
void showDownloadDetails(BuildContext context, int id) =>
    context.go('/download/$id');
