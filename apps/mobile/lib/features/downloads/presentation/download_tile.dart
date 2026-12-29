import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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

/// Colour of the progress bar and status label, as in the desktop rows.
Color statusColor(RafagaColors c, DownloadStatus s) => switch (s) {
  DownloadStatus.completed => c.success,
  DownloadStatus.failed => c.danger,
  DownloadStatus.paused => c.textMuted,
  _ => c.accent,
};

const _tabular = [FontFeature.tabularFigures()];

/// Icon for a file name, by extension (the redesign's row badge).
IconData fileIcon(String name) {
  final dot = name.lastIndexOf('.');
  final ext = dot < 0 ? '' : name.substring(dot + 1).toLowerCase();
  return switch (ext) {
    'iso' || 'img' || 'dmg' => Icons.album_outlined,
    'mp4' || 'mkv' || 'mov' || 'webm' || 'avi' => Icons.movie_outlined,
    'mp3' || 'flac' || 'm4a' || 'ogg' || 'wav' => Icons.music_note_outlined,
    'zip' ||
    'rar' ||
    '7z' ||
    'tar' ||
    'gz' ||
    'xz' => Icons.folder_zip_outlined,
    'jpg' ||
    'jpeg' ||
    'png' ||
    'gif' ||
    'webp' ||
    'heic' => Icons.image_outlined,
    'apk' => Icons.android_outlined,
    'pdf' || 'doc' || 'docx' || 'txt' || 'epub' => Icons.description_outlined,
    _ => Icons.insert_drive_file_outlined,
  };
}

/// One download, laid out like a desktop list row: name, a 4 px bar
/// coloured by status, then sizes, speed and time left, with the status on
/// the right. Tap opens the details sheet (the desktop's inspector).
class DownloadTile extends ConsumerWidget {
  const DownloadTile({super.key, required this.download});

  final Download download;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final repo = ref.read(downloadsRepositoryProvider);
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
    return InkWell(
      onTap: () => showDownloadDetails(context, d.id),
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
                      semanticsLabel: statusLabel(l, d.status),
                      color: statusColor(c, d.status),
                      minHeight: progressHeight,
                    ),
                  ),
                  const SizedBox(height: Space.s2),
                  Row(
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
                      // right side gives speed and time left instead.
                      Text(
                        running
                            ? '${l.perSecond(formatBytes(d.speed))} · ${formatEta(d.totalSize == null ? null : d.totalSize! - d.downloaded, d.speed)}'
                            : statusLabel(l, d.status),
                        style: meta.copyWith(
                          color: switch (d.status) {
                            DownloadStatus.completed => c.success,
                            DownloadStatus.failed => c.danger,
                            _ => c.textMuted,
                          },
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
            SizedBox(
              width: 48,
              child: d.status == DownloadStatus.completed
                  ? null
                  : IconButton(
                      tooltip: active ? l.pause : l.resume,
                      icon: Icon(
                        active ? Icons.pause_rounded : Icons.play_arrow_rounded,
                      ),
                      onPressed: () =>
                          active ? repo.pause(d.id) : repo.resume(d.id),
                    ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Details and actions for one download (the desktop inspector).
Future<void> showDownloadDetails(BuildContext context, int id) =>
    showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      builder: (_) => _DetailsSheet(id: id),
    );

class _DetailsSheet extends ConsumerWidget {
  const _DetailsSheet({required this.id});

  final int id;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final repo = ref.read(downloadsRepositoryProvider);
    // Follows the live list, so progress keeps moving while open.
    final d = ref
        .watch(downloadsProvider)
        .value
        ?.where((x) => x.id == id)
        .firstOrNull;
    if (d == null) return const SizedBox(height: Space.s5);
    Widget field(String label, String value, {bool mono = false}) => Padding(
      padding: const EdgeInsets.only(top: Space.s3),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            label,
            style: TextStyle(color: c.textMuted, fontSize: TextSize.xs),
          ),
          const SizedBox(height: 2),
          SelectableText(
            value,
            style: TextStyle(
              fontSize: mono ? TextSize.xs : TextSize.sm,
              fontFamily: mono ? 'monospace' : null,
              fontFeatures: _tabular,
            ),
          ),
        ],
      ),
    );
    void close() => Navigator.of(context).pop();
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(Space.s4, 0, Space.s4, Space.s4),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              d.fileName,
              style: const TextStyle(
                fontSize: TextSize.lg,
                fontWeight: FontWeight.w600,
              ),
            ),
            field(
              statusLabel(l, d.status),
              d.totalSize == null
                  ? formatBytes(d.downloaded)
                  : '${formatBytes(d.downloaded)} / ${formatBytes(d.totalSize!)}',
            ),
            if (d.error != null) field(l.statusFailed, d.error!),
            field(l.linkLabel, d.url, mono: true),
            const SizedBox(height: Space.s5),
            Wrap(
              spacing: Space.s2,
              runSpacing: Space.s2,
              children: [
                if (d.canPause)
                  FilledButton.tonal(
                    onPressed: () => repo.pause(d.id),
                    child: Text(l.pause),
                  ),
                if (d.canResume)
                  FilledButton(
                    onPressed: () => repo.resume(d.id),
                    child: Text(l.resume),
                  ),
                OutlinedButton(
                  onPressed: () {
                    repo.remove(d.id);
                    close();
                  },
                  child: Text(l.remove),
                ),
                OutlinedButton(
                  style: OutlinedButton.styleFrom(foregroundColor: c.danger),
                  onPressed: () {
                    repo.remove(d.id, deleteFile: true);
                    close();
                  },
                  child: Text(l.removeAndDelete),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
