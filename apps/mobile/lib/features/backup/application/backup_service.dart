import 'dart:convert';

import '../../downloads/domain/download.dart';
import '../../downloads/domain/downloads_repository.dart';
import '../../settings/application/settings_controller.dart';
import '../domain/backup.dart';

/// The backup as text: indented JSON, readable if someone opens it.
String exportBackup(Backup backup) =>
    const JsonEncoder.withIndent('  ').convert(backup.toJson());

/// What an import did.
class ImportResult {
  const ImportResult({required this.added, required this.skipped});

  /// Downloads added to the list.
  final int added;

  /// Links already in the list, or not http(s).
  final int skipped;
}

/// Applies a backup's settings and adds its downloads that are not in
/// [current] yet. Paused ones stay paused; the others join the queue.
/// Throws [FormatException] when [text] is not a backup.
Future<ImportResult> importBackup(
  String text, {
  required DownloadsRepository repo,
  required List<Download> current,
  required SettingsController settings,
  required bool conditionsSupported,
}) async {
  final Object? json;
  try {
    json = jsonDecode(text);
  } on FormatException {
    throw const FormatException('not a Ráfaga backup');
  }
  final backup = Backup.fromJson(json);

  final s = backup.settings;
  settings
    ..setThemeMode(s.themeMode)
    ..setLocale(s.localeOrNull)
    ..setConnections(s.connections)
    ..setMaxConcurrent(s.maxConcurrent);
  // Only where this phone can wait for Wi-Fi or charging (Android 14+).
  if (conditionsSupported) {
    settings
      ..setWifiOnly(s.wifiOnly)
      ..setChargingOnly(s.chargingOnly);
  }

  final have = {for (final d in current) d.url};
  var added = 0;
  var skipped = 0;
  for (final item in backup.queue) {
    if (!have.add(item.url) || normalizeLink(item.url) == null) {
      skipped++;
      continue;
    }
    final id = await repo.add(item.url);
    if (item.paused) await repo.pause(id);
    added++;
  }
  return ImportResult(added: added, skipped: skipped);
}
