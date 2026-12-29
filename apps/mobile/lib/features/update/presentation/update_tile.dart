import 'package:material_ui/material_ui.dart';

import '../../../l10n/app_localizations.dart';
import '../../downloads/presentation/format.dart';
import '../application/updater.dart';
import '../data/update_source.dart';
import '../domain/release.dart';

/// "Check for updates" on the About page (GitHub build only).
class UpdateTile extends StatefulWidget {
  const UpdateTile({super.key, required this.updater, required this.open});

  final Updater updater;

  /// Opens the release notes.
  final Future<bool> Function(Uri) open;

  @override
  State<UpdateTile> createState() => _UpdateTileState();
}

class _UpdateTileState extends State<UpdateTile> {
  bool _checking = false;

  /// 0.0–1.0 while the APK downloads.
  double? _progress;

  void _say(String text) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(text)));
  }

  Future<void> _check() async {
    final l = AppLocalizations.of(context);
    setState(() => _checking = true);
    final result = await widget.updater.check();
    if (!mounted) return;
    setState(() => _checking = false);
    switch (result) {
      case UpToDate():
        _say(l.upToDate);
      case CheckFailed():
        _say(l.updateCheckFailed);
      case UpdateAvailable(:final release):
        if (await _confirm(release) == true) await _update(release);
    }
  }

  Future<bool?> _confirm(AppRelease release) {
    final l = AppLocalizations.of(context);
    return showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(l.updateAvailableTitle('${release.version}')),
        content: Text(l.updateAvailableBody(formatBytes(release.size))),
        actions: [
          TextButton(
            onPressed: () => widget.open(release.pageUrl),
            child: Text(l.updateNotes),
          ),
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(l.updateLater),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(l.updateInstall),
          ),
        ],
      ),
    );
  }

  Future<void> _update(AppRelease release) async {
    final l = AppLocalizations.of(context);
    setState(() => _progress = 0);
    try {
      final result = await widget.updater.update(release, (p) {
        if (mounted) setState(() => _progress = p);
      });
      switch (result) {
        case InstallResult.started:
          break; // Android's prompt is on screen.
        case InstallResult.needsPermission:
          _say(l.updateNeedsPermission);
        case InstallResult.mismatch || InstallResult.wrongApp:
          _say(l.updateInvalid);
      }
    } on Exception {
      _say(l.updateDownloadFailed);
    } finally {
      if (mounted) setState(() => _progress = null);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final progress = _progress;
    final busy = _checking || progress != null;
    return ListTile(
      leading: const Icon(Icons.system_update_outlined),
      title: Text(l.checkUpdates),
      subtitle: progress != null
          ? Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(l.updateDownloading((progress * 100).round())),
                  const SizedBox(height: 6),
                  LinearProgressIndicator(value: progress),
                ],
              ),
            )
          : _checking
          ? Text(l.checkingUpdates)
          : null,
      onTap: busy ? null : _check,
    );
  }
}
