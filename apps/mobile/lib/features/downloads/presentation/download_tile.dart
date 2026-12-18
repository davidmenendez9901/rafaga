import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../l10n/app_localizations.dart';
import '../application/downloads_providers.dart';
import '../domain/download.dart';
import 'format.dart';

enum _Action { remove, removeAndDelete }

class DownloadTile extends ConsumerWidget {
  const DownloadTile({super.key, required this.download});

  final Download download;

  String _status(AppLocalizations l) => switch (download.status) {
    DownloadStatus.queued => l.statusQueued,
    DownloadStatus.downloading => l.statusDownloading,
    DownloadStatus.paused => l.statusPaused,
    DownloadStatus.completed => l.statusCompleted,
    DownloadStatus.failed => l.statusFailed,
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final repo = ref.read(downloadsRepositoryProvider);
    final d = download;
    final size = d.totalSize == null
        ? formatBytes(d.downloaded)
        : '${formatBytes(d.downloaded)} / ${formatBytes(d.totalSize!)}';
    final details = [
      _status(l),
      size,
      if (d.speed > 0) l.perSecond(formatBytes(d.speed)),
      if (d.error != null) d.error!,
    ].join(' · ');
    return ListTile(
      title: Text(d.fileName, maxLines: 1, overflow: TextOverflow.ellipsis),
      subtitle: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (d.status != DownloadStatus.completed)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 4),
              child: LinearProgressIndicator(value: d.progress),
            ),
          Text(details, maxLines: 2, overflow: TextOverflow.ellipsis),
        ],
      ),
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (d.canPause)
            IconButton(
              tooltip: l.pause,
              icon: const Icon(Icons.pause),
              onPressed: () => repo.pause(d.id),
            ),
          if (d.canResume)
            IconButton(
              tooltip: l.resume,
              icon: const Icon(Icons.play_arrow),
              onPressed: () => repo.resume(d.id),
            ),
          PopupMenuButton<_Action>(
            onSelected: (a) =>
                repo.remove(d.id, deleteFile: a == _Action.removeAndDelete),
            itemBuilder: (context) => [
              PopupMenuItem(value: _Action.remove, child: Text(l.remove)),
              PopupMenuItem(
                value: _Action.removeAndDelete,
                child: Text(l.removeAndDelete),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
