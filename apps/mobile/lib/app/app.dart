import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../features/settings/application/settings_controller.dart';
import '../l10n/app_localizations.dart';
import 'router.dart';
import 'theme/tokens.dart';

/// Root widget: theme, language and routes.
class RafagaApp extends ConsumerWidget {
  const RafagaApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settings = ref.watch(settingsControllerProvider);
    return MaterialApp.router(
      onGenerateTitle: (context) => AppLocalizations.of(context).appTitle,
      // Same tokens as the desktop app (theme/tokens.dart).
      theme: buildTheme(Brightness.light),
      darkTheme: buildTheme(Brightness.dark),
      themeMode: settings.themeMode,
      locale: settings.locale,
      supportedLocales: AppLocalizations.supportedLocales,
      localizationsDelegates: [
        AppLocalizations.delegate,
        // Material, Cupertino and widgets texts for every supported locale.
        ...GlobalMaterialLocalizations.delegates,
      ],
      routerConfig: ref.watch(routerProvider),
      builder: (context, child) => SideInsets(child: child!),
    );
  }
}

/// Keeps every screen clear of side insets: the camera column on the iPhone
/// Duo's closed screen (right only), the notch in landscape, Android
/// cutouts. Scaffolds handle top and bottom but not the sides.
class SideInsets extends StatelessWidget {
  const SideInsets({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final pad = MediaQuery.paddingOf(context);
    if (pad.left == 0 && pad.right == 0) return child;
    return ColoredBox(
      color: Theme.of(context).scaffoldBackgroundColor,
      child: Padding(
        padding: EdgeInsets.only(left: pad.left, right: pad.right),
        child: MediaQuery.removePadding(
          context: context,
          removeLeft: true,
          removeRight: true,
          child: child,
        ),
      ),
    );
  }
}
