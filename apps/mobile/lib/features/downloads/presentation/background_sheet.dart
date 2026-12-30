import 'package:material_ui/material_ui.dart';

import '../../../app/theme/tokens.dart';
import '../../../l10n/app_localizations.dart';

/// iPhone, once, after the first download is added: what happens to it on
/// leaving the app (the canvas's "Aviso de segundo plano").
Future<void> showBackgroundSheet(BuildContext context) =>
    showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      isScrollControlled: true,
      builder: (_) => const BackgroundSheet(),
    );

class BackgroundSheet extends StatelessWidget {
  const BackgroundSheet({super.key});

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    const teal = Color(0xFF0F766E);
    Widget step(int n, String text, Color color) => Padding(
      padding: const EdgeInsets.only(bottom: Space.s3),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          ExcludeSemantics(
            child: CircleAvatar(
              radius: 14,
              backgroundColor: color.withValues(alpha: 0.12),
              child: Text(
                '$n',
                style: TextStyle(
                  color: color,
                  fontWeight: FontWeight.w700,
                  fontSize: TextSize.xs,
                ),
              ),
            ),
          ),
          const SizedBox(width: Space.s3),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(text, style: const TextStyle(height: 1.4)),
            ),
          ),
        ],
      ),
    );
    return SafeArea(
      child: SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(Space.s5, 0, Space.s5, Space.s4),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Center(
              child: Container(
                width: 56,
                height: 56,
                decoration: BoxDecoration(
                  color: teal.withValues(alpha: 0.12),
                  borderRadius: BorderRadius.circular(16),
                ),
                child: const Icon(
                  Icons.download_rounded,
                  color: teal,
                  size: 28,
                ),
              ),
            ),
            const SizedBox(height: Space.s4),
            Text(
              l.bgSheetTitle,
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.titleLarge
                  ?.copyWith(fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: Space.s4),
            step(1, l.bgSheetOpen, c.accent),
            step(2, l.bgSheetAway, teal),
            step(3, l.bgSheetBack, c.accent),
            const SizedBox(height: Space.s2),
            FilledButton(
              style: FilledButton.styleFrom(
                minimumSize: const Size.fromHeight(50),
              ),
              onPressed: () => Navigator.of(context).pop(),
              child: Text(l.bgSheetOk),
            ),
          ],
        ),
      ),
    );
  }
}
