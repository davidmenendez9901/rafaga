import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rafaga/features/settings/data/battery.dart';
import 'package:rafaga/features/settings/presentation/battery_guide_page.dart';
import 'package:rafaga/l10n/app_localizations.dart';

Widget page(BatteryStatus? status, {Future<bool> Function()? openBattery}) =>
    MaterialApp(
      locale: const Locale('en'),
      localizationsDelegates: [
        AppLocalizations.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      supportedLocales: AppLocalizations.supportedLocales,
      home: BatteryGuidePage(
        status: () async => status,
        openBattery: openBattery ?? () async => true,
        openApp: () async => true,
      ),
    );

void main() {
  test('brands from Build.MANUFACTURER', () {
    expect(brandOf('Xiaomi'), PhoneBrand.xiaomi);
    expect(brandOf('POCO'), PhoneBrand.xiaomi);
    expect(brandOf('samsung'), PhoneBrand.samsung);
    expect(brandOf('HONOR'), PhoneBrand.huawei);
    expect(brandOf('Google'), PhoneBrand.other);
  });

  testWidgets('a restricted Samsung sees the fix and its steps first', (
    tester,
  ) async {
    await tester.pumpWidget(page((exempt: false, brand: PhoneBrand.samsung)));
    await tester.pumpAndSettle();
    expect(find.text('Android may pause Ráfaga to save battery.'), findsOne);
    expect(find.text('Remove battery restriction'), findsOne);
    expect(find.text('Your phone'), findsOne);
    expect(find.textContaining('Background usage limits'), findsOne);
    // Other brands stay closed.
    expect(find.textContaining('Autostart'), findsNothing);
  });

  testWidgets('an exempt phone gets no fix button', (tester) async {
    await tester.pumpWidget(page((exempt: true, brand: PhoneBrand.other)));
    await tester.pumpAndSettle();
    expect(find.text('Android lets Ráfaga run in the background.'), findsOne);
    expect(find.text('Remove battery restriction'), findsNothing);
  });

  testWidgets('a screen the phone lacks says where to look', (tester) async {
    await tester.pumpWidget(
      page((
        exempt: false,
        brand: PhoneBrand.xiaomi,
      ), openBattery: () async => false),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove battery restriction'));
    await tester.pump();
    expect(find.textContaining('Settings › Apps › Ráfaga'), findsOne);
  });
}
