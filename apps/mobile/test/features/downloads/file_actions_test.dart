import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/file_actions.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';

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
    filePath: '/docs/Ráfaga/a.zip',
    totalSize: 1000,
    downloaded: 250,
    status: DownloadStatus.paused,
  ),
];

class FakeFiles implements FileActions {
  final calls = <String>[];
  bool ok = true;

  @override
  Future<bool> showInFiles(String path) async {
    calls.add('files $path');
    return ok;
  }

  @override
  Future<bool> share(String path) async {
    calls.add('share $path');
    return ok;
  }

  @override
  Future<bool> open(String path) async {
    calls.add('open $path');
    return ok;
  }

  @override
  Future<bool> showDownloadsFolder() async {
    calls.add('folder');
    return ok;
  }
}

Future<void> pump(WidgetTester tester, FakeFiles files) async {
  tester.view.physicalSize = const Size(430, 932);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        downloadsRepositoryProvider.overrideWithValue(
          MemoryDownloadsRepository(_items),
        ),
        sharedTextSourceProvider.overrideWithValue(() => const Stream.empty()),
        // Only iOS has these, as in the app.
        fileActionsProvider.overrideWithValue(
          (p) => p == TargetPlatform.iOS ? files : null,
        ),
      ],
      child: const RafagaApp(),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> open(WidgetTester tester, String name) async {
  await tester.tap(find.text(name));
  await tester.pumpAndSettle();
}

void main() {
  tearDown(() => debugDefaultTargetPlatformOverride = null);

  testWidgets('a finished file opens in Files or the share sheet (iPhone)', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final files = FakeFiles();
    await pump(tester, files);
    await open(tester, 'b.iso');
    await tester.ensureVisible(find.text('Show in Files'));
    await tester.tap(find.text('Show in Files'));
    await tester.tap(find.text('Share'));
    await tester.pumpAndSettle();
    expect(files.calls, [
      'files /docs/Ráfaga/b.iso',
      'share /docs/Ráfaga/b.iso',
    ]);

    files.ok = false;
    await tester.tap(find.text('Share'));
    await tester.pumpAndSettle();
    expect(find.text("Couldn't share the file."), findsOneWidget);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('an unfinished file can be shown but not shared', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    await pump(tester, FakeFiles());
    await open(tester, 'a.zip');
    expect(find.text('Show in Files'), findsOneWidget);
    expect(find.text('Share'), findsNothing);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('Android has neither', (tester) async {
    await pump(tester, FakeFiles());
    await open(tester, 'b.iso');
    expect(find.text('Show in Files'), findsNothing);
    expect(find.text('Share'), findsNothing);
  });

  testWidgets('Settings opens the download folder in Files (iPhone)', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final files = FakeFiles();
    await pump(tester, files);
    await tester.tap(find.byTooltip('Settings'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('Open folder in Files'));
    await tester.tap(find.text('Open folder in Files'));
    await tester.pumpAndSettle();
    expect(files.calls, ['folder']);
    debugDefaultTargetPlatformOverride = null;
  });
}
