import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../../../app/theme/tokens.dart';
import '../../../app/widgets/surface_card.dart';
import '../../../l10n/app_localizations.dart';
import '../../downloads/application/downloads_providers.dart';
import '../../downloads/domain/notice.dart';
import '../../../app/widgets/side_insets.dart';

/// The in-app notification center (plan.md §6b): what finished or went
/// wrong, kept after the system notification is gone.
class NoticesPage extends ConsumerStatefulWidget {
  const NoticesPage({super.key});

  @override
  ConsumerState<NoticesPage> createState() => _NoticesPageState();
}

class _NoticesPageState extends ConsumerState<NoticesPage> {
  @override
  void initState() {
    super.initState();
    // Opening the center reads everything in it.
    ref.read(downloadsRepositoryProvider).markNoticesSeen(DateTime.now()).then((
      _,
    ) {
      if (mounted) ref.invalidate(noticesProvider);
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final repo = ref.read(downloadsRepositoryProvider);
    final notices = ref.watch(noticesProvider).value?.notices ?? const [];
    final alive = {
      for (final d in ref.watch(downloadsProvider).value ?? const []) d.id,
    };
    return Scaffold(
      appBar: AppBar(
        title: Text(l.notifications),
        titleTextStyle: Theme.of(context).appBarTheme.titleTextStyle
            ?.copyWith(fontSize: TextSize.lg + 1),
        actions: [
          if (notices.isNotEmpty)
            TextButton(
              onPressed: () async {
                await repo.clearNotices();
                ref.invalidate(noticesProvider);
              },
              child: Text(l.clearAll),
            ),
        ],
      ),
      body: SideInsets(
        child: notices.isEmpty
            ? Center(
                child: Padding(
                  padding: const EdgeInsets.all(Space.s5),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        Icons.notifications_none_rounded,
                        size: 40,
                        color: c.textMuted,
                      ),
                      const SizedBox(height: Space.s3),
                      Text(
                        l.notificationsEmpty,
                        textAlign: TextAlign.center,
                        style: TextStyle(color: c.textMuted),
                      ),
                    ],
                  ),
                ),
              )
            : ListView(
                padding: const EdgeInsets.fromLTRB(
                  Space.s4,
                  Space.s2,
                  Space.s4,
                  Space.s5,
                ),
                children: [
                  SurfaceCard(
                    child: Column(
                      children: [
                        for (final (i, n) in notices.indexed) ...[
                          if (i > 0) const Divider(indent: 60),
                          _NoticeRow(
                            notice: n,
                            alive: alive.contains(n.id),
                            onRetry: () => repo.resume(n.id),
                          ),
                        ],
                      ],
                    ),
                  ),
                ],
              ),
      ),
    );
  }
}

class _NoticeRow extends StatelessWidget {
  const _NoticeRow({
    required this.notice,
    required this.alive,
    required this.onRetry,
  });

  final Notice notice;

  /// The download is still in the list (can be opened or retried).
  final bool alive;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final n = notice;
    final (icon, color) = switch (n.kind) {
      'completed' || 'queueFinished' => (Icons.check_circle_rounded, c.success),
      'waiting' || 'restored' => (Icons.wifi_rounded, c.textMuted),
      'dataCap' || 'lowDiskSpace' => (Icons.warning_amber_rounded, c.warning),
      _ => (Icons.error_rounded, c.danger),
    };
    final when = DateFormat.MMMd(
      Localizations.localeOf(context).toLanguageTag(),
    ).add_Hm().format(n.at);
    final subtitle = [
      if (n.name.isNotEmpty) n.name,
      if (n.kind == 'queueFinished')
        l.noticeQueueSummary(n.completed, n.failed),
      if (n.detail != null && n.detail!.isNotEmpty) n.detail!,
    ];
    return InkWell(
      onTap: alive && n.id != 0 ? () => context.go('/download/${n.id}') : null,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(
          Space.s4,
          Space.s3,
          Space.s4,
          Space.s3,
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(icon, color: color, size: 24),
            const SizedBox(width: Space.s4),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Expanded(
                        child: Text(
                          noticeTitle(l, n.kind),
                          style: const TextStyle(fontWeight: FontWeight.w600),
                        ),
                      ),
                      const SizedBox(width: Space.s2),
                      Text(
                        when,
                        style: TextStyle(
                          color: c.textMuted,
                          fontSize: TextSize.sm,
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                    ],
                  ),
                  for (final line in subtitle)
                    Padding(
                      padding: const EdgeInsets.only(top: 2),
                      child: Text(
                        line,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(color: c.textMuted),
                      ),
                    ),
                  if (alive && n.retryable)
                    Padding(
                      padding: const EdgeInsets.only(top: Space.s2),
                      child: OutlinedButton.icon(
                        onPressed: onRetry,
                        icon: const Icon(Icons.refresh_rounded, size: 18),
                        label: Text(l.retry),
                      ),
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

String noticeTitle(AppLocalizations l, String kind) => switch (kind) {
  'completed' => l.noticeCompleted,
  'linkExpired' => l.noticeLinkExpired,
  'fileChanged' => l.noticeFileChanged,
  'checksumMismatch' => l.noticeChecksumMismatch,
  'lowDiskSpace' => l.noticeLowDiskSpace,
  'waiting' => l.noticeWaiting,
  'restored' => l.noticeRestored,
  'queueFinished' => l.noticeQueueFinished,
  'dataCap' => l.noticeDataCap,
  _ => l.noticeFailed,
};
