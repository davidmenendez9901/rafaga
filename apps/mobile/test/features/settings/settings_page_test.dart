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
  });

  testWidgets('Wi-Fi only and charging only are hidden where unsupported', (
    tester,
  ) async {
    await tester.pumpWidget(page());
    expect(find.text('Wi-Fi only'), findsNothing);
    expect(find.text('Only while charging'), findsNothing);
  });

  testWidgets('switching Wi-Fi only tells Android', (tester) async {
    SettingsController.initial = const AppSettings(conditionsSupported: true);
    AppSettings? sent;
    SettingsController.onConditionsChange = (s) => sent = s;
    await tester.pumpWidget(page());
    await tester.scrollUntilVisible(find.text('Wi-Fi only'), 100);
    await tester.tap(find.text('Wi-Fi only'));
    await tester.pump();
    expect(sent?.wifiOnly, isTrue);
    expect(sent?.chargingOnly, isFalse);
  });
}
