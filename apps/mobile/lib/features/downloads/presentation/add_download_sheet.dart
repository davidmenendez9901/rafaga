import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../app/theme/tokens.dart';
import '../../../l10n/app_localizations.dart';
import '../../settings/application/settings_controller.dart';
import '../application/downloads_providers.dart';
import '../domain/downloads_repository.dart';
import 'download_tile.dart';
import 'format.dart';

/// Bottom sheet with one link field, filled in when the link was shared
/// from another app.
class AddDownloadSheet extends ConsumerStatefulWidget {
  const AddDownloadSheet({super.key, this.initialLink});

  final String? initialLink;

  @override
  ConsumerState<AddDownloadSheet> createState() => _AddDownloadSheetState();
}

class _AddDownloadSheetState extends ConsumerState<AddDownloadSheet> {
  late final _controller = TextEditingController(text: widget.initialLink)
    ..addListener(_changed);
  late String _text = _controller.text;
  String? _error;

  /// A message about the previous text no longer applies once it changes
  /// (moving the cursor alone keeps it).
  void _changed() => setState(() {
        if (_controller.text != _text) {
          _text = _controller.text;
          _error = null;
        }
      });

  /// The engine checks the link (a request to the server) before adding.
  bool _busy = false;

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final l = AppLocalizations.of(context);
    final link = normalizeLink(_controller.text);
    if (link == null) {
      setState(() => _error = l.invalidLink);
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await ref.read(downloadsRepositoryProvider).add(link);
      if (mounted) Navigator.of(context).pop();
    } catch (e) {
      // e.g. the server answered 404, or there is no connection.
      if (mounted) {
        setState(() {
          _busy = false;
          _error = l.addFailed('$e');
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final link = normalizeLink(_controller.text);
    final name = link == null ? null : fileNameOf(link);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        Space.s4,
        0,
        Space.s4,
        Space.s4 + MediaQuery.viewInsetsOf(context).bottom,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // The chip goes under the title when both do not fit (Spanish
          // on a 360 dp phone).
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: Space.s2,
            runSpacing: Space.s2,
            children: [
              Text(
                l.addTitle,
                style: const TextStyle(
                  fontSize: TextSize.lg + 1,
                  fontWeight: FontWeight.w700,
                ),
              ),
              if (widget.initialLink != null)
                Chip(
                  avatar: Icon(Icons.share_outlined, size: 16, color: c.accent),
                  label: Text(l.sharedFromApp),
                  visualDensity: VisualDensity.compact,
                ),
            ],
          ),
          const SizedBox(height: Space.s3),
          TextField(
            key: const Key('link'),
            controller: _controller,
            // A shared link only needs a tap on Download: no keyboard over it.
            autofocus: widget.initialLink == null,
            keyboardType: TextInputType.url,
            decoration: InputDecoration(
              labelText: l.linkLabel,
              hintText: l.linkHint,
              errorText: _error,
            ),
            maxLines: 1,
            onSubmitted: (_) => _busy ? null : _submit(),
          ),
          if (name != null) ...[
            const SizedBox(height: Space.s3),
            _Preview(
              name: name,
              connections: ref.watch(settingsControllerProvider).connections,
            ),
          ],
          const SizedBox(height: Space.s4),
          Row(
            children: [
              Expanded(
                child: OutlinedButton(
                  style: OutlinedButton.styleFrom(
                    minimumSize: const Size.fromHeight(48),
                  ),
                  onPressed: () => Navigator.of(context).pop(),
                  child: Text(l.cancel),
                ),
              ),
              const SizedBox(width: Space.s2),
              Expanded(
                child: FilledButton(
                  style: FilledButton.styleFrom(
                    minimumSize: const Size.fromHeight(48),
                  ),
                  onPressed: _busy ? null : _submit,
                  child: _busy
                      ? const SizedBox.square(
                          dimension: 18,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : Text(l.download),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

/// The file name a link will most likely get (the engine may still take a
/// better one from the server's answer).
String fileNameOf(String link) {
  final uri = Uri.parse(link);
  // The raw path: `pathSegments` would throw on a broken %-escape.
  final last = uri.path.split('/').where((s) => s.isNotEmpty).lastOrNull;
  if (last == null) return uri.host;
  try {
    return Uri.decodeComponent(last);
  } on FormatException {
    return last;
  } on ArgumentError {
    return last;
  }
}

/// What the link will become: name, type, folder and connections.
class _Preview extends StatelessWidget {
  const _Preview({required this.name, required this.connections});

  final String name;
  final int connections;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final kind = switch (fileKindOf(name)) {
      FileKind.disk => l.kindDisk,
      FileKind.video => l.kindVideo,
      FileKind.audio => l.kindAudio,
      FileKind.archive => l.kindArchive,
      FileKind.image => l.kindImage,
      FileKind.app => l.kindApp,
      FileKind.document => l.kindDocument,
      FileKind.other => l.kindOther,
    };
    Widget fact(String label, String value) => Padding(
      padding: const EdgeInsets.only(top: Space.s2),
      child: Row(
        children: [
          Text(label, style: TextStyle(color: c.textMuted)),
          const SizedBox(width: Space.s3),
          // Gives way, not the label, when a translation runs long.
          Expanded(
            child: Text(
              value,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              textAlign: TextAlign.end,
              style: const TextStyle(fontWeight: FontWeight.w600),
            ),
          ),
        ],
      ),
    );
    return Container(
      padding: const EdgeInsets.all(Space.s3),
      decoration: BoxDecoration(
        color: c.bgPage,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: c.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: c.accent.withValues(alpha: 0.12),
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Icon(fileIcon(name), color: c.accent, size: 22),
              ),
              const SizedBox(width: Space.s3),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(fontWeight: FontWeight.w600),
                    ),
                    Text(kind, style: TextStyle(color: c.textMuted)),
                  ],
                ),
              ),
            ],
          ),
          fact(l.savedInLabel, savedIn(context, l)),
          fact(l.connectionsLabel, '$connections'),
        ],
      ),
    );
  }
}
