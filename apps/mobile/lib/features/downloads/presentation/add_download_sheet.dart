import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../l10n/app_localizations.dart';
import '../application/downloads_providers.dart';
import '../domain/downloads_repository.dart';

/// Bottom sheet with one link field, filled in when the link was shared
/// from another app.
class AddDownloadSheet extends ConsumerStatefulWidget {
  const AddDownloadSheet({super.key, this.initialLink});

  final String? initialLink;

  @override
  ConsumerState<AddDownloadSheet> createState() => _AddDownloadSheetState();
}

class _AddDownloadSheetState extends ConsumerState<AddDownloadSheet> {
  late final _controller = TextEditingController(text: widget.initialLink);
  String? _error;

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
    return Padding(
      padding: EdgeInsets.fromLTRB(
        16,
        0,
        16,
        16 + MediaQuery.viewInsetsOf(context).bottom,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            l.addTitle,
            style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w600),
          ),
          const SizedBox(height: 12),
          TextField(
            key: const Key('link'),
            controller: _controller,
            // A shared link only needs a tap on Add: no keyboard over it.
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
          const SizedBox(height: 12),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              TextButton(
                onPressed: () => Navigator.of(context).pop(),
                child: Text(l.cancel),
              ),
              const SizedBox(width: 8),
              FilledButton(
                onPressed: _busy ? null : _submit,
                child: Text(l.add),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
