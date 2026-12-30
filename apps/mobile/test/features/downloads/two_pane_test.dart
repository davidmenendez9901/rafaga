import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';

const _items = [
  Download(
    id: 2,
    url: 'https://example.com/b.iso',
    fileName: 'b.iso',
    totalSize: 1000,
    downloaded: 1000,
    status: DownloadStatus.completed,
  ),
  Download(
    id: 1,
    url: 'https://mirror.example.org/a.zip',
    fileName: 'a.zip',
    totalSize: 1000,
    downloaded: 250,
    status: DownloadStatus.paused,
  ),
];

Future<void> pumpAt(WidgetTester tester, Size size) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        downloadsRepositoryProvider.overrideWithValue(
          MemoryDownloadsRepository(_items),
        ),
        sharedTextSourceProvider.overrideWithValue(() => const Stream.empty()),
      ],
      child: const RafagaApp(),
    ),
  );
  for (var i = 0; i < 5; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  testWidgets('unfolded: list and the selected download side by side', (
    tester,
  ) async {
    await pumpAt(tester, const Size(1000, 900));
    // The first row is selected; its detail is already on the right.
    expect(find.text('example.com'), findsOne);
    await tester.tap(find.text('a.zip'));
    await tester.pump();
    expect(find.text('mirror.example.org'), findsOne);
    expect(find.text('25 %'), findsOne);
    // Still the list page: no navigation happened.
    expect(find.text('Downloads'), findsOne);
  });

  testWidgets('folded: a row opens the detail screen', (tester) async {
    await pumpAt(tester, const Size(400, 850));
    expect(find.text('example.com'), findsNothing);
    await tester.tap(find.text('a.zip'));
    for (var i = 0; i < 5; i++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(find.text('Details'), findsOne);
    expect(find.text('mirror.example.org'), findsOne);
  });

  testWidgets('unfolded: the add button stays over the list, not the detail', (
    tester,
  ) async {
    await pumpAt(tester, const Size(1000, 900));
    final button = tester.getRect(find.byType(FloatingActionButton));
    expect(button.right, lessThanOrEqualTo(380));
  });

  testWidgets('two panes from 600 points (an open iPhone Duo)', (tester) async {
    await pumpAt(tester, const Size(600, 900));
    expect(find.text('example.com'), findsOne);
    // The detail keeps a phone's width; the list takes the rest.
    final list = tester.getRect(find.text('a.zip'));
    expect(list.right, lessThanOrEqualTo(260));
  });

  testWidgets('one pane below 600 points', (tester) async {
    await pumpAt(tester, const Size(599, 900));
    expect(find.text('example.com'), findsNothing);
  });

  testWidgets('the selection survives folding and unfolding', (tester) async {
    await pumpAt(tester, const Size(1000, 900));
    await tester.tap(find.text('a.zip'));
    await tester.pump();
    expect(find.text('mirror.example.org'), findsOne);

    tester.view.physicalSize = const Size(400, 850);
    await tester.pump();
    expect(find.text('mirror.example.org'), findsNothing);

    tester.view.physicalSize = const Size(1000, 900);
    await tester.pump();
    expect(find.text('mirror.example.org'), findsOne);
  });
}
