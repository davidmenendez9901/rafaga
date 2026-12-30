import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';
import 'package:rafaga/features/downloads/domain/downloads_repository.dart';
import 'package:rafaga/features/downloads/presentation/add_download_sheet.dart';
import 'package:rafaga/features/downloads/presentation/format.dart';

Widget app(MemoryDownloadsRepository repo, {Stream<String>? shared}) =>
    ProviderScope(
      overrides: [
        downloadsRepositoryProvider.overrideWithValue(repo),
        sharedTextSourceProvider.overrideWithValue(
          () => shared ?? const Stream.empty(),
        ),
      ],
      child: const RafagaApp(),
    );

/// These tests cover the phone layout (one pane); the default 800×600 test
/// window would get the two-pane one.
void phoneSize(WidgetTester tester) {
  tester.view.physicalSize = const Size(400, 850);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
}

/// Lets taps and streams land. Not `pumpAndSettle`: a download with an
/// unknown size shows an endless progress animation.
Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 5; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}

/// What a screen reader announces for the first row.
String rowSemantics(WidgetTester tester) =>
    tester.getSemantics(find.byType(LinearProgressIndicator).first).label;

void main() {
  test('only single http(s) links are accepted', () {
    expect(
      normalizeLink(' https://example.com/a.zip '),
      'https://example.com/a.zip',
    );
    expect(normalizeLink('http://x.org/f'), 'http://x.org/f');
    expect(normalizeLink('ftp://x.org/f'), isNull);
    expect(normalizeLink('https://a.com/1 https://a.com/2'), isNull);
    expect(normalizeLink('not a link'), isNull);
    expect(normalizeLink(''), isNull);
  });

  test('the sheet previews the file name from the link', () {
    expect(fileNameOf('https://a.com/dir/Mi%20foto.jpg?x=1'), 'Mi foto.jpg');
    expect(fileNameOf('https://a.com/'), 'a.com');
    expect(fileNameOf('https://a.com/bad%E0'), 'bad%E0');
  });

  test('the first link in shared text is found', () {
    expect(findLink('https://a.com/f.zip'), 'https://a.com/f.zip');
    expect(
      findLink('Look at this: https://a.com/f.zip.'),
      'https://a.com/f.zip',
    );
    expect(findLink('Ubuntu (https://u.com/x.iso)'), 'https://u.com/x.iso');
    expect(
      findLink('Title\nHTTPS://A.com/1 https://a.com/2'),
      'HTTPS://A.com/1',
    );
    expect(findLink('magnet:?xt=urn:btih:abc'), isNull);
    expect(findLink('no links here'), isNull);
  });

  test('sizes use binary units', () {
    expect(formatBytes(0), '0 B');
    expect(formatBytes(1536), '1.5 KiB');
    expect(formatBytes(150 * 1024 * 1024), '150 MiB');
  });

  test('time left reads like the desktop app', () {
    expect(formatEta(null, 100), '—');
    expect(formatEta(1000, 0), '—');
    expect(formatEta(42, 1), '42s');
    expect(formatEta(187, 1), '3m 07s');
    expect(formatEta(3900, 1), '1h 05m');
  });

  test('progress is unknown without a size', () {
    const d = Download(id: 1, url: 'https://a/b', fileName: 'b', downloaded: 5);
    expect(d.progress, isNull);
    expect(d.copyWith(totalSize: 10).progress, 0.5);
  });

  testWidgets('add, pause, resume and remove a download', (tester) async {
    final semantics = tester.ensureSemantics();
    final repo = MemoryDownloadsRepository();
    phoneSize(tester);
    await tester.pumpWidget(app(repo));
    await settle(tester);
    expect(find.textContaining('No downloads yet'), findsOneWidget);

    await tester.tap(find.byType(FloatingActionButton));
    await settle(tester);
    await tester.enterText(find.byKey(const Key('link')), 'not a link');
    await tester.tap(find.widgetWithText(FilledButton, 'Download'));
    await settle(tester);
    expect(find.text('Paste a single http or https link.'), findsOneWidget);

    await tester.enterText(
      find.byKey(const Key('link')),
      'https://example.com/files/big.iso',
    );
    await settle(tester);
    // The message was about the old text.
    expect(find.text('Paste a single http or https link.'), findsNothing);
    await tester.tap(find.widgetWithText(FilledButton, 'Download'));
    await settle(tester);
    expect(find.text('big.iso'), findsOneWidget);
    expect(rowSemantics(tester), contains('Downloading'));

    await tester.tap(find.byTooltip('Pause'));
    await settle(tester);
    expect(find.textContaining('Paused'), findsOneWidget);

    await tester.tap(find.byTooltip('Resume'));
    await settle(tester);
    expect(rowSemantics(tester), contains('Downloading'));

    // The row opens the detail screen (the desktop's inspector).
    await tester.tap(find.text('big.iso'));
    await settle(tester);
    await tester.tap(find.text('Remove'));
    await settle(tester);
    expect(find.text('big.iso'), findsNothing);
    semantics.dispose();
  });

  testWidgets('a link the server rejects shows why and keeps the sheet open', (
    tester,
  ) async {
    phoneSize(tester);
    await tester.pumpWidget(app(_RejectingRepository()));
    await settle(tester);
    await tester.tap(find.byType(FloatingActionButton));
    await settle(tester);
    await tester.enterText(
      find.byKey(const Key('link')),
      'https://example.com/missing.bin',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Download'));
    await settle(tester);
    expect(find.text("Couldn't add it: HTTP 404"), findsOneWidget);
    expect(find.widgetWithText(FilledButton, 'Download'), findsOneWidget);
  });

  testWidgets('a shared link opens the add sheet with it, over settings', (
    tester,
  ) async {
    final shares = StreamController<String>();
    final repo = MemoryDownloadsRepository();
    phoneSize(tester);
    await tester.pumpWidget(app(repo, shared: shares.stream));
    await settle(tester);
    await tester.tap(find.byTooltip('Settings'));
    await settle(tester);

    shares.add('Big file https://example.com/files/shared.iso');
    // The settings page slides away under the sheet.
    await settle(tester);
    await settle(tester);
    expect(find.text('Settings'), findsNothing);
    final field = tester.widget<TextField>(find.byKey(const Key('link')));
    expect(field.controller!.text, 'https://example.com/files/shared.iso');
    await tester.tap(find.widgetWithText(FilledButton, 'Download'));
    await settle(tester);
    expect(find.text('shared.iso'), findsOneWidget);

    shares.add('just words');
    await settle(tester);
    expect(find.text('No link found in what was shared.'), findsOneWidget);
    await shares.close();
  });

  testWidgets('a shared link fits a small phone in Spanish', (tester) async {
    tester.view.physicalSize = const Size(360, 740);
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.localesTestValue = const [Locale('es')];
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearLocalesTestValue);
    final shares = StreamController<String>();
    await tester.pumpWidget(
      app(MemoryDownloadsRepository(), shared: shares.stream),
    );
    await settle(tester);
    shares.add('https://example.com/files/ubuntu-26.04-desktop-amd64.iso');
    await settle(tester);
    await settle(tester);
    expect(find.text('Compartido desde otra app'), findsOneWidget);
    // An overflowing row throws in debug builds.
    expect(tester.takeException(), isNull);
    await shares.close();
  });

  testWidgets('settings change the language', (tester) async {
    phoneSize(tester);
    await tester.pumpWidget(app(MemoryDownloadsRepository()));
    await settle(tester);
    await tester.tap(find.byTooltip('Settings'));
    await settle(tester);
    await tester.tap(find.text('Phone language'));
    await settle(tester);
    await tester.tap(find.text('Español').last);
    await settle(tester);
    expect(find.text('Ajustes'), findsOneWidget);
    expect(find.text('Conexiones por descarga'), findsOneWidget);
  });
}

class _RejectingRepository extends MemoryDownloadsRepository {
  @override
  Future<int> add(String url) async => throw 'HTTP 404';
}
