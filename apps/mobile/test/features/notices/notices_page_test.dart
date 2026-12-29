import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';
import 'package:rafaga/features/downloads/domain/notice.dart';

Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 5; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  testWidgets('the bell shows new notices; Retry and Clear work', (
    tester,
  ) async {
    final repo = MemoryDownloadsRepository(
      [
        const Download(
          id: 1,
          url: 'https://example.com/a.zip',
          fileName: 'a.zip',
          status: DownloadStatus.failed,
          error: 'HTTP 500',
        ),
      ],
      [
        Notice(
          at: DateTime(2026, 12, 29, 10, 5),
          id: 1,
          kind: 'failed',
          name: 'a.zip',
          detail: 'HTTP 500',
        ),
        Notice(
          at: DateTime(2026, 12, 29, 9),
          id: 0,
          kind: 'queueFinished',
          completed: 3,
          failed: 1,
        ),
      ],
    );
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          downloadsRepositoryProvider.overrideWithValue(repo),
          sharedTextSourceProvider.overrideWithValue(
            () => const Stream.empty(),
          ),
        ],
        child: const RafagaApp(),
      ),
    );
    await settle(tester);
    Badge bell() => tester.widget<Badge>(find.byType(Badge));
    expect(bell().isLabelVisible, isTrue, reason: 'never opened yet');

    await tester.tap(find.byTooltip('Notifications'));
    await settle(tester);
    expect(find.text('Download failed'), findsOne);
    expect(find.text('HTTP 500'), findsWidgets);
    expect(find.text('All downloads finished'), findsOne);
    expect(find.text('3 completed, 1 failed'), findsOne);

    await tester.tap(find.text('Retry'));
    await settle(tester);
    final list = await repo.watch().first;
    expect(list.single.status, DownloadStatus.downloading);

    await tester.tap(find.text('Clear'));
    await settle(tester);
    expect(find.textContaining('Nothing yet'), findsOne);

    await tester.pageBack();
    await settle(tester);
    expect(bell().isLabelVisible, isFalse, reason: 'seen');
  });

  test('Retry only after a plain failure', () {
    Notice of(String kind) =>
        Notice(at: DateTime(2026), id: 1, kind: kind, name: 'a.zip');
    expect(of('failed').retryable, isTrue);
    // The bytes on disk are no good: resuming would fail again.
    for (final kind in ['fileChanged', 'checksumMismatch']) {
      expect(of(kind).retryable, isFalse, reason: kind);
      expect(of(kind).isProblem, isTrue, reason: kind);
    }
  });
}
