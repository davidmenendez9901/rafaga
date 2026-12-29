import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../l10n/app_localizations.dart';
import '../../downloads/application/downloads_providers.dart';
import '../../settings/application/settings_controller.dart';
import '../application/backup_service.dart';
import '../data/backup_files.dart';
import '../domain/backup.dart';

/// Where backups are saved and read; null where the app offers no export
/// yet. Tests override it.
final backupFilesProvider = Provider<BackupFiles?>(
  (ref) => platformBackupFiles(defaultTargetPlatform),
);

/// Export and import rows for Settings.
List<Widget> backupTiles(BuildContext context, WidgetRef ref) {
  final files = ref.watch(backupFilesProvider);
  if (files == null) return const [];
  final l = AppLocalizations.of(context);

  void say(String text) => ScaffoldMessenger.of(context)
    ..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(content: Text(text)));

  Future<void> export() async {
    final repo = ref.read(downloadsRepositoryProvider);
    final backup = Backup.of(
      ref.read(settingsControllerProvider),
      await repo.watch().first,
    );
    final day = DateTime.now().toIso8601String().substring(0, 10);
    try {
      if (await files.save('rafaga-$day.json', exportBackup(backup))) {
        say(l.backupSaved);
      }
    } catch (_) {
      say(l.backupFailed);
    }
  }

  Future<void> import() async {
    final String? text;
    try {
      text = await files.open();
    } catch (_) {
      say(l.backupFailed);
      return;
    }
    if (text == null) return;
    final repo = ref.read(downloadsRepositoryProvider);
    try {
      final r = await importBackup(
        text,
        repo: repo,
        current: await repo.watch().first,
        settings: ref.read(settingsControllerProvider.notifier),
        conditionsSupported: ref
            .read(settingsControllerProvider)
            .conditionsSupported,
      );
      say(l.backupImported(r.added, r.skipped));
    } on FormatException {
      say(l.backupInvalid);
    }
  }

  return [
    ListTile(
      leading: const Icon(Icons.upload_file_outlined),
      title: Text(l.exportBackup),
      subtitle: Text(l.exportBackupHint),
      onTap: export,
    ),
    ListTile(
      leading: const Icon(Icons.download_outlined),
      title: Text(l.importBackup),
      subtitle: Text(l.importBackupHint),
      onTap: import,
    ),
  ];
}
