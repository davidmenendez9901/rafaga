import 'package:material_ui/material_ui.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../domain/app_settings.dart';

part 'settings_controller.g.dart';

/// App settings. Held in memory for now; they move to the core's settings
/// table with the bridge.
@Riverpod(keepAlive: true)
class SettingsController extends _$SettingsController {
  @override
  AppSettings build() => const AppSettings();

  void setThemeMode(ThemeMode mode) => state = state.copyWith(themeMode: mode);

  void setLocale(Locale? locale) => state = state.copyWith(locale: locale);

  void setConnections(int n) {
    state = state.copyWith(connections: n.clamp(1, 16));
    onEngineChange?.call(state);
  }

  void setMaxConcurrent(int n) {
    state = state.copyWith(maxConcurrent: n.clamp(1, 10));
    onEngineChange?.call(state);
  }

  /// Set in `main` to pass connections and downloads-at-once to the engine.
  /// Null in tests.
  static void Function(AppSettings)? onEngineChange;
}
