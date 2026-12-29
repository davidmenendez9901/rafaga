import 'package:material_ui/material_ui.dart';

import '../../../l10n/app_localizations.dart';

/// Sizes in binary units, like the desktop app ("1.5 MiB").
String formatBytes(int bytes) {
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  var value = bytes.toDouble();
  var unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  final text = unit == 0 || value >= 100
      ? value.toStringAsFixed(0)
      : value.toStringAsFixed(1);
  return '$text ${units[unit]}';
}

/// Time left, like the desktop app: "1h 05m", "3m 07s", "42s"; "—" while
/// the size or speed is unknown.
String formatEta(int? remaining, int bytesPerSec) {
  if (remaining == null || bytesPerSec <= 0) return '—';
  final s = (remaining / bytesPerSec).ceil();
  final h = s ~/ 3600;
  final m = (s % 3600) ~/ 60;
  final sec = s % 60;
  String pad(int x) => x.toString().padLeft(2, '0');
  if (h > 0) return '${h}h ${pad(m)}m';
  if (m > 0) return '${m}m ${pad(sec)}s';
  return '${sec}s';
}

/// Where downloads land, as the platform's file browser names it.
String savedIn(BuildContext context, AppLocalizations l) =>
    Theme.of(context).platform == TargetPlatform.iOS
    ? l.savedInValueIos
    : l.savedInValue;
