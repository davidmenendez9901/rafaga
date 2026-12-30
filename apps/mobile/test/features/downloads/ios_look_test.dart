import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';

import 'file_actions_test.dart' show FakeFiles;

const _items = [
  Download(
    id: 2,
    url: 'https://example.com/b.iso',
    fileName: 'b.iso',
    filePath: '/docs/Ráfaga/b.iso',
    totalSize: 1000,
    downloaded: 1000,
    status: DownloadStatus.completed,
  ),
  Download(
    id: 1,
    url: 'https://example.org/a.zip',
    fileName: 'a.zip',
    totalSize: 1000,
    downloaded: 250,
    status: DownloadStatus.downloading,
  ),
];

Future<MemoryDownloadsRepository> pump(
  WidgetTester tester,
  FakeFiles files,
) async {
  tester.view.physicalSize = const Size(430, 932);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final repo = MemoryDownloadsRepository(_items);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        downloadsRepositoryProvider.overrideWithValue(repo),
        sharedTextSourceProvider.overrideWithValue(() => const Stream.empty()),
        fileActionsProvider.overrideWithValue(
          (p) => p == TargetPlatform.iOS ? files : null,
        ),
        awayNoticesProvider.overrideWithValue((_) => null),
      ],
      child: const RafagaApp(),
    ),
  );
  await tester.pump(const Duration(milliseconds: 100));
  return repo;
}

Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 5; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  tearDown(() => debugDefaultTargetPlatformOverride = null);

  testWidgets('iPhone: add in the navigation bar, segmented filters', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    await pump(tester, FakeFiles());
    expect(find.byType(FloatingActionButton), findsNothing);
    expect(find.text('Done'), findsOne);
    expect(
      find.text('Swipe a download to the left to pause or remove it.'),
      findsOne,
    );
    await tester.tap(find.text('Done'));
    await settle(tester);
    expect(find.text('a.zip'), findsNothing);
    expect(find.text('b.iso'), findsOne);
    await tester.tap(find.byTooltip('Add'));
    await settle(tester);
    expect(find.text('Add a download'), findsOne);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('iPhone: swiping a row left offers Pause and Remove', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final repo = await pump(tester, FakeFiles());
    await tester.fling(find.text('a.zip'), const Offset(-300, 0), 1000);
    await settle(tester);
    expect(find.text('Pause'), findsWidgets);
    await tester.tap(find.text('Remove').last);
    await settle(tester);
    expect(find.text('a.zip'), findsNothing);
    expect((await repo.watch().first).map((d) => d.id), [2]);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('iPhone: a finished row opens its file', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final files = FakeFiles();
    await pump(tester, files);
    await tester.tap(find.text('Open'));
    await tester.pump();
    expect(files.calls, ['open /docs/Ráfaga/b.iso']);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('Android keeps the floating button and the pills', (
    tester,
  ) async {
    await pump(tester, FakeFiles());
    expect(find.byType(FloatingActionButton), findsOne);
    expect(find.text('Done'), findsNothing);
    expect(find.text('Open'), findsNothing);
  });
}
