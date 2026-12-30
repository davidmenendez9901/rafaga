import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path_provider/path_provider.dart';

import 'app/app.dart';
import 'features/downloads/data/away_notices.dart';
import 'features/downloads/data/bridge_downloads_repository.dart';
import 'features/settings/application/settings_controller.dart';
import 'features/settings/domain/app_settings.dart';
import 'src/rust/api.dart' as engine;
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  // iOS links the Rust core into the app (scripts/build-ios-rust.sh), so its
  // symbols are in the process rather than in a library file.
  await RustLib.init(
    externalLibrary: Platform.isIOS
        ? ExternalLibrary.process(iKnowHowToUseIt: true)
        : null,
  );
  if (Platform.isIOS) {
    // Downloads in Documents show in Files › On My iPhone › Ráfaga.
    final docs = await getApplicationDocumentsDirectory();
    final folder = Directory('${docs.path}/Ráfaga')
      ..createSync(recursive: true);
    final data = await getApplicationSupportDirectory();
    await engine.startEngine(dataDir: data.path, downloadDir: folder.path);
  }
  // MainActivity started the engine before Flutter (Engine.kt), with the
  // download folder: Download/Ráfaga on Android 10+.
  const settings = AppSettings();
  // Saved values win over the defaults.
  final saved = await engine.engineSettings();
  final conditions = await backgroundConditions();
  final theme = await engine.uiSetting(key: 'theme');
  final locale = await engine.uiSetting(key: 'locale');
  final welcomeSeen = await engine.uiSetting(
    key: SettingsController.welcomeKey,
  );
  final backgroundSeen = await engine.uiSetting(
    key: SettingsController.backgroundSheetKey,
  );
  SettingsController.initial = settings.copyWith(
    themeMode: AppSettings.themeFromSaved(theme),
    locale: AppSettings.localeFromSaved(locale),
    connections: saved[0],
    maxConcurrent: saved[1],
    conditionsSupported: conditions.supported,
    wifiOnly: conditions.wifiOnly,
    chargingOnly: conditions.chargingOnly,
    showWelcome: Platform.isIOS && welcomeSeen == null,
    showBackgroundSheet: Platform.isIOS && backgroundSeen == null,
  );
  // Downloads cut off by a kill or a reboot continue, through the
  // background job, which also honors Wi-Fi-only and charging-only.
  if (Platform.isIOS) {
    // Downloads handed to iOS's background transfers come back first, so
    // the engine and iOS never write the same bytes. Null: iOS launched
    // the app in the background for those transfers; leave them be.
    final back = await platformAwayNotices(TargetPlatform.iOS)!
        .back(resume: false);
    if (back != null) await engine.resumeInterrupted();
  } else if (await engine.interruptedCount() > 0) {
    await ensureBackground();
  }
  SettingsController.onConditionsChange = (s) => setBackgroundConditions(
    wifiOnly: s.wifiOnly,
    chargingOnly: s.chargingOnly,
  );
  SettingsController.onUiChange = (key, value) =>
      engine.setUiSetting(key: key, value: value);
  SettingsController.onEngineChange = (s) {
    engine.setConnections(n: s.connections);
    engine.setMaxConcurrent(n: s.maxConcurrent);
  };
  runApp(const ProviderScope(child: RafagaApp()));
}
