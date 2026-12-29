import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'app/app.dart';
import 'features/downloads/data/bridge_downloads_repository.dart';
import 'features/settings/application/settings_controller.dart';
import 'features/settings/domain/app_settings.dart';
import 'src/rust/api.dart' as engine;
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  // MainActivity started the engine before Flutter (Engine.kt), with the
  // download folder: Download/Ráfaga on Android 10+.
  const settings = AppSettings();
  // Saved values win over the defaults.
  final saved = await engine.engineSettings();
  final conditions = await backgroundConditions();
  final theme = await engine.uiSetting(key: 'theme');
  final locale = await engine.uiSetting(key: 'locale');
  SettingsController.initial = settings.copyWith(
    themeMode: AppSettings.themeFromSaved(theme),
    locale: AppSettings.localeFromSaved(locale),
    connections: saved[0],
    maxConcurrent: saved[1],
    conditionsSupported: conditions.supported,
    wifiOnly: conditions.wifiOnly,
    chargingOnly: conditions.chargingOnly,
  );
  // Downloads cut off by a kill or a reboot continue, through the
  // background job, which also honors Wi-Fi-only and charging-only.
  if (await engine.interruptedCount() > 0) await ensureBackground();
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
