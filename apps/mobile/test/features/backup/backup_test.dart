import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/features/backup/application/backup_service.dart';
import 'package:rafaga/features/backup/data/backup_files.dart';
import 'package:rafaga/features/backup/domain/backup.dart';
import 'package:rafaga/features/backup/presentation/backup_tiles.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';
import 'package:rafaga/features/settings/application/settings_controller.dart';
import 'package:rafaga/features/settings/domain/app_settings.dart';
import 'package:rafaga/features/settings/presentation/settings_page.dart';
import 'package:rafaga/l10n/app_localizations.dart';

const _list = [
  Download(
    id: 3,
    url: 'https://example.com/c.iso',
    fileName: 'c.iso',
    status: DownloadStatus.paused,
  ),
  Download(
    id: 2,
    url: 'https://example.com/b.zip',
    fileName: 'b.zip',
    status: DownloadStatus.completed,
  ),
  Download(
    id: 1,
    url: 'https://example.com/a.bin',
    fileName: 'a.bin',
    status: DownloadStatus.downloading,
  ),
];

class _Files implements BackupFiles {
  String? saved;
  String? toOpen;

  @override
  Future<bool> save(String name, String text) async {
    saved = text;
    return true;
  }

  @override
  Future<String?> open() async => toOpen;
}

void main() {
  tearDown(() => SettingsController.initial = const AppSettings());

  test('a backup keeps unfinished downloads, oldest first, and settings', () {
    final b = Backup.of(
      const AppSettings(themeMode: ThemeMode.dark, connections: 8),
      _list,
    );
    final json = jsonDecode(exportBackup(b)) as Map<String, Object?>;
    expect(json['format'], 'rafaga-backup');
    expect(json['version'], 1);
    expect((json['queue'] as List).map((i) => (i as Map)['url']), [
      'https://example.com/a.bin',
      'https://example.com/c.iso',
    ]);
    // Only these keys: no cookies, headers or paths.
    expect(((json['queue'] as List).first as Map).keys.toSet(), {
      'url',
      'fileName',
      'paused',
    });
    final back = Backup.fromJson(json);
    expect(back.settings.themeMode, ThemeMode.dark);
    expect(back.settings.connections, 8);
    expect(back.queue.last.paused, isTrue);
  });

  test('other files are refused', () {
    expect(() => Backup.fromJson({'a': 1}), throwsFormatException);
    expect(
      () => Backup.fromJson({'format': 'rafaga-backup', 'version': 99}),
      throwsFormatException,
    );
  });

  test(
    'import adds new links, skips known ones, keeps paused ones paused',
    () async {
      final source = Backup.of(const AppSettings(maxConcurrent: 5), _list);
      final repo = MemoryDownloadsRepository([_list.last]); // a.bin is known
      final container = ProviderContainer();
      addTearDown(container.dispose);
      final r = await importBackup(
        exportBackup(source),
        repo: repo,
        current: await repo.watch().first,
        settings: container.read(settingsControllerProvider.notifier),
        conditionsSupported: false,
      );
      expect((r.added, r.skipped), (1, 1));
      final now = await repo.watch().first;
      final c = now.firstWhere((d) => d.url.endsWith('c.iso'));
      expect(c.status, DownloadStatus.paused);
      expect(container.read(settingsControllerProvider).maxConcurrent, 5);
    },
  );

  test('a file that is not JSON is not a backup', () async {
    final repo = MemoryDownloadsRepository();
    final container = ProviderContainer();
    addTearDown(container.dispose);
    expect(
      importBackup(
        'hello',
        repo: repo,
        current: const [],
        settings: container.read(settingsControllerProvider.notifier),
        conditionsSupported: false,
      ),
      throwsFormatException,
    );
  });

  Widget page(_Files files, MemoryDownloadsRepository repo) => ProviderScope(
    overrides: [
      backupFilesProvider.overrideWithValue(files),
      downloadsRepositoryProvider.overrideWithValue(repo),
    ],
    child: MaterialApp(
      locale: const Locale('en'),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      home: const SettingsPage(),
    ),
  );

  testWidgets('Settings exports and imports through the file picker', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(400, 1400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final files = _Files();
    final repo = MemoryDownloadsRepository(_list);
    await tester.pumpWidget(page(files, repo));

    await tester.tap(find.text('Export settings and queue'));
    await tester.pumpAndSettle();
    expect(files.saved, contains('https://example.com/a.bin'));
    expect(find.text('Backup saved'), findsOneWidget);

    files.toOpen = 'not json';
    await tester.tap(find.text('Import settings and queue'));
    await tester.pumpAndSettle();
    expect(find.text('This file is not a Ráfaga backup'), findsOneWidget);

    files.toOpen = files.saved;
    await tester.tap(find.text('Import settings and queue'));
    await tester.pumpAndSettle();
    expect(find.text('0 downloads added, 2 already there'), findsOneWidget);
  });

  testWidgets('no backup rows where there is no file picker', (tester) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [backupFilesProvider.overrideWithValue(null)],
        child: MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: const SettingsPage(),
        ),
      ),
    );
    expect(find.text('Export settings and queue'), findsNothing);
    expect(find.text('BACKUP'), findsNothing);
  });
}
