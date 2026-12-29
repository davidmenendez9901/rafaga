import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rafaga/features/about/presentation/about_page.dart';
import 'package:rafaga/l10n/app_localizations.dart';

Widget page(Future<bool> Function(Uri) open) => MaterialApp(
  locale: const Locale('es'),
  localizationsDelegates: [
    AppLocalizations.delegate,
    ...GlobalMaterialLocalizations.delegates,
  ],
  supportedLocales: AppLocalizations.supportedLocales,
  home: AboutPage(open: open, version: () async => '9.8.7'),
);

void main() {
  testWidgets('the developer links open the right addresses', (tester) async {
    final opened = <Uri>[];
    await tester.pumpWidget(
      page((u) async {
        opened.add(u);
        return true;
      }),
    );
    await tester.tap(find.text('GitHub'));
    await tester.tap(find.text('Sitio web'));
    await tester.tap(find.text('Contacto'));
    await tester.pump();
    expect(opened.map((u) => '$u'), [
      'https://github.com/davidmenendez9901',
      'https://davidmenendez.dev',
      'mailto:hello@davidmenendez.dev',
    ]);
  });

  testWidgets('a link that cannot open says so', (tester) async {
    await tester.pumpWidget(page((_) async => false));
    await tester.tap(find.text('GitHub'));
    await tester.pump();
    expect(find.text('No se pudo abrir el enlace.'), findsOneWidget);
  });

  testWidgets('shows the version the package reports', (tester) async {
    await tester.pumpWidget(page((_) async => true));
    await tester.pump();
    expect(find.text('Versión 9.8.7'), findsOneWidget);
  });
}
