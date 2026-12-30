import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/settings/application/settings_controller.dart';
import 'package:rafaga/features/settings/domain/app_settings.dart';

Widget app() => ProviderScope(
  overrides: [
    downloadsRepositoryProvider.overrideWithValue(MemoryDownloadsRepository()),
    sharedTextSourceProvider.overrideWithValue(() => const Stream.empty()),
  ],
  child: const RafagaApp(),
);

Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 5; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  late List<(String, String)> saved;
  setUp(() {
    saved = [];
    SettingsController.onUiChange = (k, v) => saved.add((k, v));
  });
  tearDown(() {
    SettingsController.initial = const AppSettings();
    SettingsController.onUiChange = null;
  });

  testWidgets('the first launch on iPhone explains what changes, once', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(430, 932);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    SettingsController.initial = const AppSettings(showWelcome: true);
    await tester.pumpWidget(app());
    await settle(tester);
    expect(find.text('Ráfaga on iPhone'), findsOneWidget);
    expect(find.text('No torrents'), findsOneWidget);

    // Longer texts push the button below a lazily built list's end.
    await tester.scrollUntilVisible(find.text('Get started'), 200);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Get started'));
    await tester.pumpAndSettle();
    expect(find.text('Ráfaga on iPhone'), findsNothing);
    expect(find.byType(FloatingActionButton), findsOneWidget);
    expect(saved, [(SettingsController.welcomeKey, '1')]);
  });

  testWidgets('Settings opens it again on iPhone only', (tester) async {
    tester.view.physicalSize = const Size(430, 932);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    addTearDown(() => debugDefaultTargetPlatformOverride = null);
    await tester.pumpWidget(app());
    await settle(tester);
    expect(find.text('Get started'), findsNothing);
    await tester.tap(find.byTooltip('Settings'));
    await settle(tester);
    await tester.ensureVisible(find.text("What's different on iPhone"));
    await tester.pumpAndSettle();
    await tester.tap(find.text("What's different on iPhone"));
    await settle(tester);
    expect(find.text('Your files, in the Files app'), findsOneWidget);
    // An ordinary screen there: back, no "Get started".
    expect(find.text('Get started'), findsNothing);
    await tester.tap(find.byType(BackButton).last);
    await tester.pumpAndSettle();
    expect(find.text("What's different on iPhone"), findsOneWidget);
    expect(saved, isEmpty);
    debugDefaultTargetPlatformOverride = null;
  });
}
