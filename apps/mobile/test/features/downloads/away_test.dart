import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/away_notices.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';

class FakeAway implements AwayNotices {
  final calls = <String>[];

  @override
  Future<void> ask() async => calls.add('ask');

  @override
  Future<void> leaving({required String title, required String body}) async =>
      calls.add('leaving: $title / $body');

  @override
  Future<void> back() async => calls.add('back');
}

Future<void> pump(
  WidgetTester tester,
  FakeAway away,
  List<Download> items,
) async {
  tester.view.physicalSize = const Size(430, 932);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        downloadsRepositoryProvider.overrideWithValue(
          MemoryDownloadsRepository(items),
        ),
        sharedTextSourceProvider.overrideWithValue(() => const Stream.empty()),
        awayNoticesProvider.overrideWithValue(
          (p) => p == TargetPlatform.iOS ? away : null,
        ),
      ],
      child: const RafagaApp(),
    ),
  );
  await tester.pump(const Duration(milliseconds: 100));
}

Future<void> leaveAndComeBack(WidgetTester tester) async {
  final b = tester.binding;
  b.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
  b.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
  b.handleAppLifecycleStateChanged(AppLifecycleState.paused);
  b.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
  b.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
  b.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pump(const Duration(milliseconds: 100));
}

const _running = Download(
  id: 1,
  url: 'https://example.com/a.iso',
  fileName: 'a.iso',
  totalSize: 1000,
  downloaded: 100,
  status: DownloadStatus.downloading,
);

const _done = Download(
  id: 2,
  url: 'https://example.com/b.iso',
  fileName: 'b.iso',
  totalSize: 1000,
  downloaded: 1000,
  status: DownloadStatus.completed,
);

void main() {
  tearDown(() => debugDefaultTargetPlatformOverride = null);

  testWidgets('leaving with a download running: a notice, then a banner', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final away = FakeAway();
    await pump(tester, away, const [_running, _done]);
    await leaveAndComeBack(tester);
    expect(away.calls, [
      'leaving: Your downloads are waiting / '
          'a.iso goes on when you open Ráfaga again.',
      'back',
    ]);
    expect(
      find.text("While you were away, iOS paused a.iso. It's going again."),
      findsOne,
    );
    await tester.tap(find.byTooltip('Close notice'));
    await tester.pump();
    expect(find.textContaining('While you were away'), findsNothing);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('nothing running: no notice and no banner', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final away = FakeAway();
    await pump(tester, away, const [_done]);
    await leaveAndComeBack(tester);
    expect(away.calls, isEmpty);
    expect(find.textContaining('While you were away'), findsNothing);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('Android keeps downloading: no banner', (tester) async {
    final away = FakeAway();
    await pump(tester, away, const [_running]);
    await leaveAndComeBack(tester);
    expect(away.calls, isEmpty);
    expect(find.textContaining('While you were away'), findsNothing);
  });
}
