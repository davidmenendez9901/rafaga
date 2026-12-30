import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rafaga/features/settings/application/settings_controller.dart';
import 'package:rafaga/features/settings/domain/app_settings.dart';
import 'package:rafaga/features/settings/presentation/settings_page.dart';
import 'package:rafaga/l10n/app_localizations.dart';

Widget page() => ProviderScope(
  child: MaterialApp(
    locale: const Locale('en'),
    localizationsDelegates: [
      AppLocalizations.delegate,
      ...GlobalMaterialLocalizations.delegates,
    ],
    supportedLocales: AppLocalizations.supportedLocales,
    home: const SettingsPage(),
  ),
);

void main() {
  tearDown(() {
    SettingsController.initial = const AppSettings();
    SettingsController.onConditionsChange = null;
    SettingsController.onUiChange = null;
  });

  testWidgets('Wi-Fi only and charging only are hidden where unsupported', (
    tester,
  ) async {
    await tester.pumpWidget(page());
    expect(find.text('Wi-Fi only'), findsNothing);
    expect(find.text('Only while charging'), findsNothing);
  });

  testWidgets('on iOS the empty Network section is not shown', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    await tester.pumpWidget(page());
    expect(find.text('NETWORK'), findsNothing);
    expect(find.text('Background downloads'), findsNothing);
    await tester.scrollUntilVisible(find.text('About Ráfaga'), 100);
    expect(find.text('About Ráfaga'), findsOneWidget);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('on Android the battery guide is under Network', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.android;
    await tester.pumpWidget(page());
    expect(find.text('NETWORK'), findsOneWidget);
    expect(find.text('Background downloads'), findsOneWidget);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('switching Wi-Fi only tells Android', (tester) async {
    SettingsController.initial = const AppSettings(conditionsSupported: true);
    AppSettings? sent;
    SettingsController.onConditionsChange = (s) => sent = s;
    await tester.pumpWidget(page());
    await tester.scrollUntilVisible(find.text('Wi-Fi only'), 100);
    await tester.ensureVisible(find.text('Wi-Fi only'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Wi-Fi only'));
    await tester.pump();
    expect(sent?.wifiOnly, isTrue);
    expect(sent?.chargingOnly, isFalse);
  });

  test('theme and language are saved and read back', () {
    final saved = <String, String>{};
    SettingsController.onUiChange = (k, v) => saved[k] = v;
    final container = ProviderContainer();
    addTearDown(container.dispose);
    final c = container.read(settingsControllerProvider.notifier);
    c.setThemeMode(ThemeMode.dark);
    c.setLocale(const Locale('es'));
    expect(saved, {'theme': 'dark', 'locale': 'es'});
    expect(AppSettings.themeFromSaved(saved['theme']), ThemeMode.dark);
    expect(AppSettings.localeFromSaved(saved['locale']), const Locale('es'));
    c.setLocale(null);
    expect(AppSettings.localeFromSaved(saved['locale']), isNull);
    expect(AppSettings.themeFromSaved(null), ThemeMode.system);
    expect(AppSettings.themeFromSaved('nonsense'), ThemeMode.system);
  });

  testWidgets('on iOS the counts use steppers, not sliders', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    SettingsController.initial = const AppSettings(connections: 16);
    await tester.pumpWidget(page());
    expect(find.byType(Slider), findsNothing);
    // At the maximum, "More" can't go further.
    final more = find.ancestor(
      of: find.byTooltip('More').first,
      matching: find.byType(IconButton),
    );
    expect(tester.widget<IconButton>(more.first).onPressed, isNull);
    await tester.tap(find.byTooltip('Fewer').first);
    await tester.pump();
    expect(find.text('15'), findsOneWidget);
    debugDefaultTargetPlatformOverride = null;
  });
}
