import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoSlidingSegmentedControl;
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../../app/theme/tokens.dart';
import '../../../app/widgets/surface_card.dart';
import '../../settings/application/settings_controller.dart';
import '../../../l10n/app_localizations.dart';
import '../application/downloads_providers.dart';
import '../data/away_notices.dart';
import '../domain/download.dart';
import '../domain/downloads_repository.dart';
import 'add_download_sheet.dart';
import 'background_sheet.dart';
import 'download_details_page.dart';
import 'download_tile.dart';
import 'format.dart';
import 'swipe_actions.dart';
import '../../../app/widgets/side_insets.dart';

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

  /// For iOS's segmented control: four equal segments, so short words.
  String shortLabel(AppLocalizations l) => switch (this) {
    all => l.navAll,
    active => l.navActive,
    completed => l.navCompletedShort,
    failed => l.navFailedShort,
  };
}

class DownloadsPage extends ConsumerStatefulWidget {
  const DownloadsPage({super.key});

  @override
  ConsumerState<DownloadsPage> createState() => _DownloadsPageState();
}

class _DownloadsPageState extends ConsumerState<DownloadsPage> {
  var _filter = DownloadFilter.all;

  /// The download shown beside the list when there are two panes. Kept
  /// here, not in the pane, so folding and unfolding again finds it.
  int? _selected;

  /// iOS stops Ráfaga once it leaves the screen: what was running then, so
  /// the return can say so (`_back`) and the notification can go.
  late final AppLifecycleListener _lifecycle;
  List<Download> _leftRunning = const [];
  List<Download> _back = const [];

  /// Bytes iOS downloaded in the background while the app was away.
  int _backBytes = 0;
  StreamSubscription<String>? _shares;
  StreamSubscription<void>? _actions;

  @override
  void initState() {
    super.initState();
    _shares = ref.read(sharedTextSourceProvider)().listen(_onShared);
    _lifecycle = AppLifecycleListener(onHide: _leaving, onShow: _returning);
    // A notification tapped before (it launched the app) or while it runs.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _actions = _away?.actions.listen((_) => _takeAction());
      _takeAction();
      _drainInbox();
    });
  }

  bool get _ios => Theme.of(context).platform == TargetPlatform.iOS;

  /// iOS: swiping a row left shows Pause (or Resume) and Remove.
  Widget _swipe(Download d, Widget row) {
    if (!_ios) return row;
    final l = AppLocalizations.of(context);
    final repo = ref.read(downloadsRepositoryProvider);
    final c = context.colors;
    return SwipeActions(
      key: ValueKey(('swipe', d.id)),
      actions: [
        if (d.canPause)
          SwipeAction(
            label: l.pause,
            icon: Icons.pause_rounded,
            color: c.textMuted,
            onPressed: () => repo.pause(d.id),
          )
        else if (d.canResume)
          SwipeAction(
            label: l.resume,
            icon: Icons.play_arrow_rounded,
            color: c.accent,
            onPressed: () => repo.resume(d.id),
          ),
        SwipeAction(
          label: l.remove,
          icon: Icons.delete_outline_rounded,
          color: c.danger,
          onPressed: () => repo.remove(d.id),
        ),
      ],
      child: row,
    );
  }

  AwayNotices? get _away =>
      ref.read(awayNoticesProvider)(Theme.of(context).platform);

  void _leaving() {
    final away = _away;
    if (away == null) return;
    final running = [
      for (final d in ref.read(downloadsProvider).value ?? const <Download>[])
        if (d.canPause) d,
    ];
    _leftRunning = running;
    final l = AppLocalizations.of(context);
    // Always called: iOS holds the app awake until it is.
    away.leaving(
      (handedOff) => AwayTexts(
        title: running.isEmpty
            ? null
            : handedOff.isNotEmpty
            ? l.bgLeaveTitle
            : l.awayTitle,
        body: running.isEmpty
            ? null
            : handedOff.isNotEmpty
            ? l.bgLeaveBody(handedOff.length, handedOff.first)
            : l.awayBody(running.length, running.first.fileName),
        done: l.bgDone('{name}'),
        failed: l.bgFailed('{name}'),
        open: l.bgOpen,
        retry: l.bgRetry,
      ),
    );
  }

  Future<void> _returning() async {
    final away = _away;
    if (away == null) return;
    final back = await away.back();
    if (!mounted || back == null) return;
    // After the take-back, so new downloads don't race the handed-off ones.
    unawaited(_drainInbox());
    final left = _leftRunning;
    _leftRunning = const [];
    if (left.isEmpty) return;
    setState(() {
      _back = left;
      _backBytes = back.bytes;
    });
  }

  /// iOS: adds the links sent with "Share → Ráfaga" while the app was away.
  Future<void> _drainInbox() async {
    final take = ref.read(sharedInboxProvider)(Theme.of(context).platform);
    if (take == null) return;
    final links = await take();
    if (!mounted || links.isEmpty) return;
    final repo = ref.read(downloadsRepositoryProvider);
    final l = AppLocalizations.of(context);
    final messenger = ScaffoldMessenger.of(context);
    var added = 0;
    for (final link in links) {
      try {
        await repo.add(link);
        added++;
      } catch (_) {
        messenger.showSnackBar(
          SnackBar(content: Text(l.sharedAddFailed(link))),
        );
      }
    }
    if (added == 0) return;
    final uri = Uri.tryParse(links.first);
    final name =
        uri == null || uri.pathSegments.isEmpty || uri.pathSegments.last.isEmpty
        ? (uri?.host ?? links.first)
        : uri.pathSegments.last;
    messenger.showSnackBar(SnackBar(content: Text(l.sharedAdded(added, name))));
  }

  /// Open or Retry from a notification: the download's detail screen.
  Future<void> _takeAction() async {
    final action = await _away?.takeAction();
    if (action == null || !mounted) return;
    if (action.kind == AwayActionKind.retry) {
      final d = ref
          .read(downloadsProvider)
          .value
          ?.where((d) => d.id == action.id)
          .firstOrNull;
      if (d != null && d.status == DownloadStatus.failed) {
        unawaited(ref.read(downloadsRepositoryProvider).resume(d.id));
      }
    }
    if (!mounted) return;
    Navigator.of(context).popUntil((route) => route.isFirst);
    showDownloadDetails(context, action.id);
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    _shares?.cancel();
    _actions?.cancel();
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

  void _openAddSheet([String? link]) =>
      showModalBottomSheet<void>(
        context: context,
        isScrollControlled: true,
        showDragHandle: true,
        builder: (_) => AddDownloadSheet(initialLink: link),
      ).then((_) async {
        if (!mounted ||
            !(ref.read(downloadsProvider).value?.isNotEmpty ?? false)) {
          return;
        }
        // The first download on iPhone: what happens on leaving, once.
        final settings = ref.read(settingsControllerProvider);
        if (_away != null && settings.showBackgroundSheet) {
          await showBackgroundSheet(context);
          ref.read(settingsControllerProvider.notifier).backgroundSheetDone();
        }
        // Then iOS asks once whether Ráfaga may notify.
        if (mounted) await _away?.ask();
      });

  /// Summary, filters and rows; with [onSelect], a tap selects the row for
  /// the detail pane instead of opening the detail screen.
  Widget _list(
    List<Download> value, {
    int? selected,
    void Function(int id)? onSelect,
  }) {
    final l = AppLocalizations.of(context);
    return Column(
      children: [
        _Summary(downloads: value),
        if (_back.isNotEmpty)
          _BackBanner(
            downloads: _back,
            bytes: _backBytes,
            onClose: () => setState(() => _back = const []),
          ),
        (_ios ? _Segments.new : _FilterBar.new)(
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
              return ListView(
                // Room for the add button over the last row.
                padding: EdgeInsets.fromLTRB(
                  Space.s4,
                  Space.s2,
                  Space.s4,
                  _ios ? Space.s5 : 88,
                ),
                children: [
                  SurfaceCard(
                    child: Column(
                      children: [
                        for (final (i, d) in shown.indexed) ...[
                          if (i > 0) const Divider(indent: 68),
                          _swipe(
                            d,
                            DownloadTile(
                              key: ValueKey(d.id),
                              download: d,
                              selected: d.id == selected,
                              onTap: onSelect == null
                                  ? null
                                  : () => onSelect(d.id),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                  if (_ios)
                    Padding(
                      padding: const EdgeInsets.fromLTRB(
                        Space.s4,
                        Space.s2,
                        Space.s4,
                        0,
                      ),
                      child: Text(
                        l.swipeHint,
                        style: TextStyle(
                          color: context.colors.textMuted,
                          fontSize: TextSize.xs,
                        ),
                      ),
                    ),
                ],
              );
            },
          ),
        ),
      ],
    );
  }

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
            tooltip: l.notifications,
            icon: Badge(
              isLabelVisible: ref.watch(noticesProvider).value?.unread ?? false,
              smallSize: 8,
              child: const Icon(Icons.notifications_none_rounded),
            ),
            onPressed: () => context.go('/notices'),
          ),
          IconButton(
            tooltip: l.settings,
            icon: const Icon(Icons.settings_outlined),
            onPressed: () => context.go('/settings'),
          ),
          // iOS puts "add" in the navigation bar, not in a floating button.
          if (_ios)
            IconButton(
              tooltip: l.add,
              icon: Icon(Icons.add_rounded, color: c.accent, size: 28),
              onPressed: _openAddSheet,
            ),
        ],
      ),
      body: SideInsets(
        child: LayoutBuilder(
          builder: (context, box) {
            // An unfolded foldable or a tablet: list and detail side by side.
            final wide = box.maxWidth >= twoPaneWidth;
            final listWidth = twoPaneListWidth(box.maxWidth);
            final twoPane = wide && (downloads.value?.isNotEmpty ?? false);
            return Stack(
              children: [
                Positioned.fill(
                  child: switch (downloads) {
                    AsyncData(:final value) when value.isEmpty => _Empty(
                      l.emptyList,
                    ),
                    AsyncData(:final value) when wide => _TwoPane(
                      list: (selected, onSelect) =>
                          _list(value, selected: selected, onSelect: onSelect),
                      ids: [for (final d in value) d.id],
                      listWidth: listWidth,
                      selected: _selected,
                      onSelect: (id) => setState(() => _selected = id),
                    ),
                    // One pane: a row opens its own screen, and stays the
                    // one shown beside the list once the phone unfolds.
                    AsyncData(:final value) => _list(
                      value,
                      onSelect: (id) {
                        setState(() => _selected = id);
                        showDownloadDetails(context, id);
                      },
                    ),
                    AsyncError(:final error) => _Empty(
                      '$error',
                      color: c.danger,
                    ),
                    _ => const Center(child: CircularProgressIndicator()),
                  },
                ),
                // With two panes the button belongs to the list: over the
                // detail it would cover its actions.
                if (!_ios)
                  Positioned(
                    right: twoPane
                        ? box.maxWidth - listWidth + Space.s4
                        : Space.s4,
                    bottom: MediaQuery.paddingOf(context).bottom + Space.s4,
                    child: FloatingActionButton(
                      tooltip: l.add,
                      onPressed: _openAddSheet,
                      child: const Icon(Icons.add_rounded),
                    ),
                  ),
              ],
            );
          },
        ),
      ),
    );
  }
}

/// From this width the list and the detail sit side by side: an open
/// foldable (iPhone Duo, Android book-style) or a tablet.
const double twoPaneWidth = 600;

/// Width of the list beside the detail: 40 % of the screen, so the detail
/// keeps at least a phone's width on a 600-point screen.
double twoPaneListWidth(double width) => (width * 0.4).clamp(260, 380);

/// Total speed and what is running, above the filters (redesign).
class _Summary extends ConsumerWidget {
  const _Summary({required this.downloads});

  final List<Download> downloads;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final connections = ref.watch(
      settingsControllerProvider.select((s) => s.connections),
    );
    final running = downloads
        .where((d) => d.status == DownloadStatus.downloading)
        .toList();
    final queued = downloads
        .where((d) => d.status == DownloadStatus.queued)
        .length;
    final speed = running.fold<int>(0, (sum, d) => sum + d.speed);
    final idle = running.isEmpty && queued == 0;
    return Padding(
      padding: const EdgeInsets.fromLTRB(Space.s4, Space.s1, Space.s4, 0),
      child: SurfaceCard(
        padding: const EdgeInsets.all(Space.s4),
        child: Row(
          children: [
            Container(
              width: 44,
              height: 44,
              decoration: BoxDecoration(
                color: c.bgSelected,
                borderRadius: BorderRadius.circular(Radii.lg),
              ),
              child: Icon(Icons.speed_rounded, color: c.accent),
            ),
            const SizedBox(width: Space.s4),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    l.perSecond(formatBytes(speed)),
                    style: TextStyle(
                      fontSize: 22,
                      fontWeight: FontWeight.w700,
                      color: c.text,
                      fontFeatures: const [FontFeature.tabularFigures()],
                    ),
                  ),
                  Text(
                    idle
                        ? l.summaryIdle
                        : l.summaryLine(running.length, queued, connections),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: TextSize.sm, color: c.textMuted),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Filter pills with counts; the selected one is filled (redesign).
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
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: const EdgeInsets.fromLTRB(
        Space.s4,
        Space.s4,
        Space.s4,
        Space.s2,
      ),
      child: Row(
        children: [
          for (final f in DownloadFilter.values)
            Padding(
              padding: const EdgeInsets.only(right: Space.s2),
              child: _Pill(
                label: f.label(l),
                count: counts[f] ?? 0,
                selected: f == selected,
                onTap: () => onChanged(f),
                colors: c,
              ),
            ),
        ],
      ),
    );
  }
}

class _Pill extends StatelessWidget {
  const _Pill({
    required this.label,
    required this.count,
    required this.selected,
    required this.onTap,
    required this.colors,
  });

  final String label;
  final int count;
  final bool selected;
  final VoidCallback onTap;
  final RafagaColors colors;

  @override
  Widget build(BuildContext context) {
    final c = colors;
    final fg = selected ? c.bgElevated : c.text;
    return Semantics(
      button: true,
      selected: selected,
      child: Material(
        color: selected ? c.text : c.bgElevated,
        shape: StadiumBorder(
          side: selected ? BorderSide.none : BorderSide(color: c.border),
        ),
        child: InkWell(
          customBorder: const StadiumBorder(),
          onTap: onTap,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 40),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14),
              child: Center(
                widthFactor: 1,
                child: Text.rich(
                  TextSpan(
                    children: [
                      TextSpan(
                        text: label,
                        style: TextStyle(
                          fontWeight: selected
                              ? FontWeight.w600
                              : FontWeight.w500,
                        ),
                      ),
                      TextSpan(
                        text: '  $count',
                        style: TextStyle(
                          color: selected
                              ? fg.withValues(alpha: 0.7)
                              : c.textMuted,
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                    ],
                  ),
                  style: TextStyle(color: fg, fontSize: 14),
                ),
              ),
            ),
          ),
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

/// The list on the left, the selected download on the right (the redesign's
/// open foldable). Keeps a selection; falls back to the first row when the
/// selected one is removed.
class _TwoPane extends StatelessWidget {
  const _TwoPane({
    required this.list,
    required this.ids,
    required this.listWidth,
    required this.selected,
    required this.onSelect,
  });

  final Widget Function(int? selected, void Function(int) onSelect) list;
  final List<int> ids;
  final double listWidth;

  /// Kept by the page, so folding and unfolding again finds it.
  final int? selected;
  final void Function(int?) onSelect;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final shown = ids.contains(selected) ? selected : ids.firstOrNull;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SizedBox(width: listWidth, child: list(shown, onSelect)),
        VerticalDivider(width: 1, color: c.border),
        Expanded(
          child: shown == null
              ? const SizedBox.shrink()
              : DownloadDetailsView(
                  key: ValueKey(shown),
                  id: shown,
                  onRemoved: () => onSelect(null),
                ),
        ),
      ],
    );
  }
}

/// After leaving with downloads running: iOS paused them, and they go on
/// now (the redesign's "Mientras estabas fuera…").
class _BackBanner extends StatelessWidget {
  const _BackBanner({
    required this.downloads,
    required this.bytes,
    required this.onClose,
  });

  final List<Download> downloads;

  /// Downloaded in the background meanwhile; 0: iOS paused them.
  final int bytes;
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    return Padding(
      // Lined up with the summary card above it.
      padding: const EdgeInsets.fromLTRB(Space.s4, Space.s3, Space.s4, 0),
      child: Semantics(
        container: true,
        liveRegion: true,
        child: Container(
          padding: const EdgeInsets.fromLTRB(Space.s3, Space.s2, 0, Space.s2),
          decoration: BoxDecoration(
            color: c.accent.withValues(alpha: 0.12),
            borderRadius: BorderRadius.circular(Radii.lg),
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.only(top: Space.s2),
                child: Icon(
                  bytes > 0
                      ? Icons.cloud_download_outlined
                      : Icons.bedtime_outlined,
                  size: 20,
                  color: c.accent,
                ),
              ),
              const SizedBox(width: Space.s2),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.only(top: Space.s2),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        bytes > 0
                            ? l.bgBackBanner(
                                downloads.length,
                                downloads.first.fileName,
                                formatBytes(bytes),
                              )
                            : l.backBanner(
                                downloads.length,
                                downloads.first.fileName,
                              ),
                      ),
                      TextButton(
                        style: TextButton.styleFrom(
                          padding: EdgeInsets.zero,
                          minimumSize: const Size(0, 36),
                          foregroundColor: c.accent,
                        ),
                        onPressed: () => context.go('/settings/iphone'),
                        child: Text(l.backBannerWhy),
                      ),
                    ],
                  ),
                ),
              ),
              IconButton(
                tooltip: l.closeNotice,
                icon: const Icon(Icons.close_rounded, size: 18),
                onPressed: onClose,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// iOS's filter: a segmented control, four equal parts (the redesign).
class _Segments extends StatelessWidget {
  const _Segments({
    required this.selected,
    required this.counts,
    required this.onChanged,
  });

  final DownloadFilter selected;

  /// Read by screen readers only: the segments have no room for counts.
  final Map<DownloadFilter, int> counts;
  final ValueChanged<DownloadFilter> onChanged;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        Space.s4,
        Space.s4,
        Space.s4,
        Space.s2,
      ),
      child: SizedBox(
        width: double.infinity,
        child: CupertinoSlidingSegmentedControl<DownloadFilter>(
          groupValue: selected,
          onValueChanged: (f) {
            if (f != null) onChanged(f);
          },
          children: {
            for (final f in DownloadFilter.values)
              f: Semantics(
                label: '${f.label(l)}, ${counts[f] ?? 0}',
                excludeSemantics: true,
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: Space.s1),
                  child: Text(
                    f.shortLabel(l),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ),
          },
        ),
      ),
    );
  }
}
