import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../app/theme/tokens.dart';
import '../../../app/widgets/surface_card.dart';
import '../../../l10n/app_localizations.dart';
import '../application/downloads_providers.dart';
import '../domain/download.dart';
import 'download_tile.dart';
import 'format.dart';
import '../../../app/widgets/side_insets.dart';

const _tabular = [FontFeature.tabularFigures()];

/// One download in full (the redesign's detail screen, the desktop
/// inspector's counterpart): big progress, the connection map, facts and
/// actions. Follows the live list, so it keeps moving while open.
class DownloadDetailsPage extends StatelessWidget {
  const DownloadDetailsPage({super.key, required this.id});

  final int id;

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: Text(AppLocalizations.of(context).detailsTitle),
      titleTextStyle: Theme.of(context).appBarTheme.titleTextStyle
          ?.copyWith(fontSize: TextSize.lg + 1),
    ),
    body: SideInsets(
      child: DownloadDetailsView(
        id: id,
        onRemoved: () => Navigator.of(context).maybePop(),
      ),
    ),
  );
}

/// The detail's content: the whole screen on a phone, the right pane on an
/// unfolded foldable or a tablet.
class DownloadDetailsView extends ConsumerWidget {
  const DownloadDetailsView({super.key, required this.id, this.onRemoved});

  final int id;

  /// After Remove (the page goes back; the pane picks another row).
  final VoidCallback? onRemoved;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final repo = ref.read(downloadsRepositoryProvider);
    final d = ref
        .watch(downloadsProvider)
        .value
        ?.where((x) => x.id == id)
        .firstOrNull;
    if (d == null) return const SizedBox.shrink();
    final files = ref.read(fileActionsProvider)(Theme.of(context).platform);
    Future<void> run(
      Future<bool> Function(String) action,
      String failed,
    ) async {
      if (!await action(d.filePath) && context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(failed)));
      }
    }

    final running = d.status == DownloadStatus.downloading;
    final pct = d.progress;
    final color = statusColor(c, d.status);
    void leave() => onRemoved?.call();

    Widget fact(String label, String value, {bool last = false}) => Container(
      padding: const EdgeInsets.symmetric(vertical: Space.s3),
      decoration: BoxDecoration(
        border: last ? null : Border(bottom: BorderSide(color: c.border)),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(label, style: TextStyle(color: c.textMuted)),
          const SizedBox(width: Space.s4),
          Expanded(
            child: Text(
              value,
              textAlign: TextAlign.end,
              style: const TextStyle(
                fontWeight: FontWeight.w600,
                fontFeatures: _tabular,
              ),
            ),
          ),
        ],
      ),
    );

    return ListView(
      padding: const EdgeInsets.fromLTRB(
        Space.s4,
        Space.s2,
        Space.s4,
        Space.s5,
      ),
      children: [
        SurfaceCard(
          padding: const EdgeInsets.all(Space.s5),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              SelectableText(
                d.fileName,
                style: const TextStyle(
                  fontSize: 20,
                  fontWeight: FontWeight.w700,
                ),
              ),
              const SizedBox(height: Space.s3),
              Row(
                crossAxisAlignment: CrossAxisAlignment.baseline,
                textBaseline: TextBaseline.alphabetic,
                children: [
                  Text(
                    pct == null ? '—' : '${(pct * 100).floor()} %',
                    style: TextStyle(
                      fontSize: 40,
                      fontWeight: FontWeight.w700,
                      letterSpacing: -1,
                      color: c.text,
                      fontFeatures: _tabular,
                    ),
                  ),
                  const SizedBox(width: Space.s3),
                  Expanded(
                    child: Text(
                      running
                          ? l.timeLeft(
                              formatEta(
                                d.totalSize == null
                                    ? null
                                    : d.totalSize! - d.downloaded,
                                d.speed,
                              ),
                            )
                          : statusLabel(l, d.status),
                      textAlign: TextAlign.end,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        color: running ? c.textMuted : color,
                        fontFeatures: _tabular,
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: Space.s3),
              ClipRRect(
                borderRadius: BorderRadius.circular(3),
                child: LinearProgressIndicator(
                  value: pct ?? (running ? null : 0),
                  color: color,
                  minHeight: 6,
                  semanticsLabel: statusLabel(l, d.status),
                ),
              ),
              if (d.segments.length > 1) ...[
                const SizedBox(height: Space.s5),
                Row(
                  children: [
                    Text(
                      l.connectionsLabel,
                      style: const TextStyle(fontWeight: FontWeight.w600),
                    ),
                    const Spacer(),
                    Text(
                      running
                          ? '${l.segmentsSummary(d.segments.length)} · ${l.perSecond(formatBytes(d.speed))}'
                          : l.segmentsSummary(d.segments.length),
                      style: TextStyle(
                        color: c.textMuted,
                        fontSize: TextSize.sm,
                        fontFeatures: _tabular,
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: Space.s3),
                SegmentMap(fills: d.segments, color: color),
              ],
            ],
          ),
        ),
        const SizedBox(height: Space.s4),
        SurfaceCard(
          padding: const EdgeInsets.symmetric(horizontal: Space.s4),
          child: Column(
            children: [
              fact(
                l.downloadedLabel,
                d.totalSize == null
                    ? formatBytes(d.downloaded)
                    : '${formatBytes(d.downloaded)} / ${formatBytes(d.totalSize!)}',
              ),
              fact(l.serverLabel, Uri.tryParse(d.url)?.host ?? d.url),
              if (d.error != null) fact(l.statusFailed, d.error!),
              fact(l.savedInLabel, savedIn(context, l), last: true),
            ],
          ),
        ),
        const SizedBox(height: Space.s4),
        Row(
          children: [
            if (d.canPause || d.canResume)
              Expanded(
                child: FilledButton.icon(
                  style: FilledButton.styleFrom(
                    minimumSize: const Size.fromHeight(48),
                  ),
                  icon: Icon(
                    d.canPause ? Icons.pause_rounded : Icons.play_arrow_rounded,
                  ),
                  label: Text(d.canPause ? l.pause : l.resume),
                  onPressed: () =>
                      d.canPause ? repo.pause(d.id) : repo.resume(d.id),
                ),
              ),
            if (d.canPause || d.canResume) const SizedBox(width: Space.s2),
            Expanded(
              child: OutlinedButton.icon(
                style: OutlinedButton.styleFrom(
                  minimumSize: const Size.fromHeight(48),
                ),
                icon: const Icon(Icons.link_rounded),
                label: Text(l.copyLink),
                onPressed: () async {
                  await Clipboard.setData(ClipboardData(text: d.url));
                  if (context.mounted) {
                    ScaffoldMessenger.of(context)
                        .showSnackBar(SnackBar(content: Text(l.linkCopied)));
                  }
                },
              ),
            ),
          ],
        ),
        if (files != null && d.filePath.isNotEmpty) ...[
          const SizedBox(height: Space.s2),
          SurfaceCard(
            child: Column(
              children: [
                ListTile(
                  leading: const Icon(Icons.folder_open_outlined),
                  title: Text(l.showInFiles),
                  onTap: () => run(files.showInFiles, l.filesCantOpen),
                ),
                if (d.status == DownloadStatus.completed) ...[
                  const Divider(indent: Space.s4),
                  ListTile(
                    leading: const Icon(Icons.ios_share),
                    title: Text(l.shareFile),
                    onTap: () => run(files.share, l.shareCantOpen),
                  ),
                ],
              ],
            ),
          ),
        ],
        const SizedBox(height: Space.s2),
        SurfaceCard(
          child: Column(
            children: [
              ListTile(
                title: Text(l.remove),
                onTap: () {
                  repo.remove(d.id);
                  leave();
                },
              ),
              const Divider(indent: Space.s4),
              ListTile(
                title: Text(
                  l.removeAndDelete,
                  style: TextStyle(color: c.danger),
                ),
                onTap: () {
                  repo.remove(d.id, deleteFile: true);
                  leave();
                },
              ),
            ],
          ),
        ),
      ],
    );
  }
}

/// One small bar per connection, filled from the bottom as its byte range
/// arrives (the desktop's segment map, as a grid of 8 per row).
class SegmentMap extends StatelessWidget {
  const SegmentMap({super.key, required this.fills, required this.color});

  final List<double> fills;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return ExcludeSemantics(
      child: GridView.count(
        crossAxisCount: 8,
        mainAxisSpacing: 5,
        crossAxisSpacing: 5,
        childAspectRatio: 1.4,
        shrinkWrap: true,
        physics: const NeverScrollableScrollPhysics(),
        children: [
          for (final f in fills)
            ClipRRect(
              borderRadius: BorderRadius.circular(5),
              child: ColoredBox(
                color: c.track,
                child: Align(
                  alignment: Alignment.bottomCenter,
                  child: FractionallySizedBox(
                    heightFactor: f.clamp(0.0, 1.0),
                    widthFactor: 1,
                    child: ColoredBox(color: color),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
