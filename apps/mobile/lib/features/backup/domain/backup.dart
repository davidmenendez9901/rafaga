import 'package:material_ui/material_ui.dart';

import '../../downloads/domain/download.dart';
import '../../settings/domain/app_settings.dart';

/// A file with the app's settings and unfinished downloads, to move them to
/// another phone or keep them after a reinstall.
///
/// It holds no cookies, headers or file paths: a download is its link, its
/// name (for the user, the engine probes the link again) and whether it was
/// paused. Completed downloads are not in it: their files already exist.
class Backup {
  const Backup({required this.settings, required this.queue});

  /// Written in the file so a backup is recognised, and the version so a
  /// newer app can read older files.
  static const format = 'rafaga-backup';
  static const version = 1;

  final BackupSettings settings;
  final List<BackupItem> queue;

  factory Backup.of(AppSettings s, List<Download> downloads) => Backup(
    settings: BackupSettings(
      theme: s.themeMode.name,
      locale: s.locale?.languageCode ?? '',
      connections: s.connections,
      maxConcurrent: s.maxConcurrent,
      wifiOnly: s.wifiOnly,
      chargingOnly: s.chargingOnly,
    ),
    queue: [
      // Oldest first, so importing keeps the queue's order.
      for (final d in downloads.reversed)
        if (d.status != DownloadStatus.completed)
          BackupItem(
            url: d.url,
            fileName: d.fileName,
            paused: d.status == DownloadStatus.paused,
          ),
    ],
  );

  Map<String, Object?> toJson() => {
    'format': format,
    'version': version,
    'settings': settings.toJson(),
    'queue': [for (final i in queue) i.toJson()],
  };

  /// Throws [FormatException] for anything that is not a backup this app
  /// can read.
  factory Backup.fromJson(Object? json) {
    if (json is! Map || json['format'] != format) {
      throw const FormatException('not a Ráfaga backup');
    }
    final v = json['version'];
    if (v is! int || v < 1 || v > version) {
      throw FormatException('unsupported backup version $v');
    }
    final queue = json['queue'];
    return Backup(
      settings: BackupSettings.fromJson(json['settings']),
      queue: [
        if (queue is List)
          for (final i in queue) ?BackupItem.tryFromJson(i),
      ],
    );
  }
}

class BackupSettings {
  const BackupSettings({
    required this.theme,
    required this.locale,
    required this.connections,
    required this.maxConcurrent,
    required this.wifiOnly,
    required this.chargingOnly,
  });

  final String theme;

  /// Empty for the phone's language.
  final String locale;
  final int connections;
  final int maxConcurrent;
  final bool wifiOnly;
  final bool chargingOnly;

  ThemeMode get themeMode => AppSettings.themeFromSaved(theme);
  Locale? get localeOrNull => AppSettings.localeFromSaved(locale);

  Map<String, Object?> toJson() => {
    'theme': theme,
    'locale': locale,
    'connections': connections,
    'maxConcurrent': maxConcurrent,
    'wifiOnly': wifiOnly,
    'chargingOnly': chargingOnly,
  };

  /// Missing or wrong values fall back to the defaults.
  factory BackupSettings.fromJson(Object? json) {
    final m = json is Map ? json : const {};
    const d = AppSettings();
    int number(String k, int fallback) => m[k] is int ? m[k] as int : fallback;
    bool flag(String k) => m[k] == true;
    return BackupSettings(
      theme: m['theme'] is String ? m['theme'] as String : d.themeMode.name,
      locale: m['locale'] is String ? m['locale'] as String : '',
      connections: number('connections', d.connections),
      maxConcurrent: number('maxConcurrent', d.maxConcurrent),
      wifiOnly: flag('wifiOnly'),
      chargingOnly: flag('chargingOnly'),
    );
  }
}

class BackupItem {
  const BackupItem({
    required this.url,
    required this.fileName,
    required this.paused,
  });

  final String url;
  final String fileName;
  final bool paused;

  Map<String, Object?> toJson() => {
    'url': url,
    'fileName': fileName,
    'paused': paused,
  };

  static BackupItem? tryFromJson(Object? json) {
    if (json is! Map || json['url'] is! String) return null;
    return BackupItem(
      url: json['url'] as String,
      fileName: json['fileName'] is String ? json['fileName'] as String : '',
      paused: json['paused'] == true,
    );
  }
}
