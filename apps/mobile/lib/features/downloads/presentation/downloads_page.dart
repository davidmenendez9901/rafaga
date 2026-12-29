import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../../app/theme/tokens.dart';
import '../../../l10n/app_localizations.dart';
import '../application/downloads_providers.dart';
import '../domain/download.dart';
import '../domain/downloads_repository.dart';
import 'add_download_sheet.dart';
import 'download_tile.dart';

/// The desktop sidebar's filters (torrents come with the torrent support).
enum DownloadFilter {
  all,
  active,
  completed,
  failed;

  bool matches(Download d) => switch (this) {
    all => true,
    active => d.canPause || d.status == DownloadStatus.paused,
    completed => d.status == DownloadStatus.completed,
    failed => d.status == DownloadStatus.failed,
  };

  String label(AppLocalizations l) => switch (this) {
    all => l.navAll,
    active => l.navActive,
    completed => l.navCompleted,
    failed => l.navFailed,
  };
}

class DownloadsPage extends ConsumerStatefulWidget {
  const DownloadsPage({super.key});

  @override
  ConsumerState<DownloadsPage> createState() => _DownloadsPageState();
}

class _DownloadsPageState extends ConsumerState<DownloadsPage> {
  var _filter = DownloadFilter.all;
  StreamSubscription<String>? _shares;

  @override
  void initState() {
    super.initState();
    _shares = ref.read(sharedTextSourceProvider)().listen(_onShared);
  }

  @override
  void dispose() {
    _shares?.cancel();
    super.dispose();
  }

  /// "Share → Ráfaga": the add sheet with the link, over whatever was open.
  void _onShared(String text) {
    if (!mounted) return;
    final link = findLink(text);
    if (link == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(AppLocalizations.of(context).noSharedLink)),
      );
      return;
    }
    // Closes open sheets and dialogs, and the settings page.
    Navigator.of(context).popUntil((route) => route.isFirst);
    _openAddSheet(link);
  }

  void _openAddSheet([String? link]) => showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => AddDownloadSheet(initialLink: link),
  );

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final downloads = ref.watch(downloadsProvider);
    return Scaffold(
      appBar: AppBar(
        title: Text(l.downloadsTitle),
        actions: [
          IconButton(
            tooltip: l.settings,
            icon: const Icon(Icons.settings_outlined),
            onPressed: () => context.go('/settings'),
          ),
        ],
      ),
      body: switch (downloads) {
        AsyncData(:final value) when value.isEmpty => _Empty(l.emptyList),
        AsyncData(:final value) => Column(
          children: [
            _FilterBar(
              selected: _filter,
              counts: {
                for (final f in DownloadFilter.values)
                  f: value.where(f.matches).length,
              },
              onChanged: (f) => setState(() => _filter = f),
            ),
            Expanded(
              child: Builder(
                builder: (context) {
                  final shown = value.where(_filter.matches).toList();
                  if (shown.isEmpty) return _Empty(l.emptyFilter);
                  return ListView.separated(
                    // Room for the add button over the last row.
                    padding: const EdgeInsets.only(bottom: 88),
                    itemCount: shown.length,
                    separatorBuilder: (_, _) => const Divider(),
                    itemBuilder: (context, i) => DownloadTile(
                      key: ValueKey(shown[i].id),
                      download: shown[i],
                    ),
                  );
                },
              ),
            ),
          ],
        ),
        AsyncError(:final error) => _Empty('$error', color: c.danger),
        _ => const Center(child: CircularProgressIndicator()),
      },
      floatingActionButton: FloatingActionButton(
        tooltip: l.add,
        onPressed: _openAddSheet,
        child: const Icon(Icons.add_rounded),
      ),
    );
  }
}

/// Filter chips with counts, on the toolbar colour like the desktop sidebar.
class _FilterBar extends StatelessWidget {
  const _FilterBar({
    required this.selected,
    required this.counts,
    required this.onChanged,
  });

  final DownloadFilter selected;
  final Map<DownloadFilter, int> counts;
  final ValueChanged<DownloadFilter> onChanged;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.bgSidebar,
        border: Border(bottom: BorderSide(color: c.border)),
      ),
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        padding: const EdgeInsets.symmetric(
          horizontal: Space.s3,
          vertical: Space.s2,
        ),
        child: Row(
          children: [
            for (final f in DownloadFilter.values)
              Padding(
                padding: const EdgeInsets.only(right: Space.s2),
                child: ChoiceChip(
                  selected: f == selected,
                  onSelected: (_) => onChanged(f),
                  label: Text.rich(
                    TextSpan(
                      children: [
                        TextSpan(text: f.label(l)),
                        TextSpan(
                          text: '  ${counts[f] ?? 0}',
                          style: TextStyle(
                            color: c.textMuted,
                            fontFeatures: const [FontFeature.tabularFigures()],
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Empty extends StatelessWidget {
  const _Empty(this.text, {this.color});

  final String text;
  final Color? color;

  @override
  Widget build(BuildContext context) => Center(
    child: Padding(
      padding: const EdgeInsets.all(Space.s5),
      child: Text(
        text,
        textAlign: TextAlign.center,
        style: TextStyle(color: color ?? context.colors.textMuted),
      ),
    ),
  );
}
