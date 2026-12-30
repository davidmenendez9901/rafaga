import 'package:material_ui/material_ui.dart';

import '../../../app/theme/tokens.dart';
import '../../../app/widgets/side_insets.dart';
import '../../../l10n/app_localizations.dart';

/// "Ráfaga en iPhone": what works differently from Android and the desktop
/// (Sprint 22). Shown once on the first launch, and again from Settings.
class WelcomePage extends StatelessWidget {
  const WelcomePage({super.key, required this.onDone, this.firstRun = true});

  /// "Get started" (first launch) or back (from Settings).
  final VoidCallback onDone;

  /// From Settings it is an ordinary screen with a back button.
  final bool firstRun;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final points = [
      (Icons.speed, l.welcomeSpeedTitle, l.welcomeSpeedBody),
      (Icons.pause_circle_outline, l.welcomeAwayTitle, l.welcomeAwayBody),
      (Icons.block, l.welcomeTorrentsTitle, l.welcomeTorrentsBody),
      (Icons.folder_outlined, l.welcomeFilesTitle, l.welcomeFilesBody),
    ];
    return Scaffold(
      appBar: firstRun ? null : AppBar(),
      body: SideInsets(
        child: SafeArea(
          child: Center(
            child: ConstrainedBox(
              // Readable on the open iPhone Duo and in landscape.
              constraints: const BoxConstraints(maxWidth: 520),
              child: ListView(
                padding: const EdgeInsets.fromLTRB(
                  Space.s5,
                  Space.s5,
                  Space.s5,
                  Space.s5,
                ),
                children: [
                  Text(
                    l.welcomeTitle,
                    style: Theme.of(context).textTheme.headlineMedium
                        ?.copyWith(fontWeight: FontWeight.w700),
                  ),
                  const SizedBox(height: Space.s3),
                  Text(
                    l.welcomeIntro,
                    style: TextStyle(fontSize: TextSize.md, color: c.textMuted),
                  ),
                  const SizedBox(height: Space.s5),
                  for (final (icon, title, body) in points)
                    Padding(
                      padding: const EdgeInsets.only(bottom: Space.s5),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Container(
                            width: 40,
                            height: 40,
                            decoration: BoxDecoration(
                              color: c.bgSelected,
                              borderRadius: BorderRadius.circular(Radii.lg),
                            ),
                            child: Icon(icon, color: c.accent, size: 22),
                          ),
                          const SizedBox(width: Space.s4),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  title,
                                  style: const TextStyle(
                                    fontSize: TextSize.lg,
                                    fontWeight: FontWeight.w600,
                                  ),
                                ),
                                const SizedBox(height: Space.s1),
                                Text(
                                  body,
                                  style: TextStyle(
                                    fontSize: TextSize.md,
                                    color: c.textMuted,
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ],
                      ),
                    ),
                  if (firstRun) ...[
                    const SizedBox(height: Space.s3),
                    FilledButton(
                      onPressed: onDone,
                      style: FilledButton.styleFrom(
                        minimumSize: const Size.fromHeight(50),
                      ),
                      child: Text(l.welcomeStart),
                    ),
                    const SizedBox(height: Space.s3),
                    Text(
                      l.welcomeAgainHint,
                      textAlign: TextAlign.center,
                      style: TextStyle(
                        fontSize: TextSize.sm,
                        color: c.textMuted,
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
