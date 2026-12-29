import 'package:material_ui/material_ui.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../domain/app_settings.dart';

part 'settings_controller.g.dart';

/// App settings. Connections and downloads at once are saved by the engine
/// (its settings table, which the background job also reads); `main` seeds
/// them through [initial]. Theme and language are held in memory for now.
@Riverpod(keepAlive: true)
class SettingsController extends _$SettingsController {
  @override
  AppSettings build() => initial;

  /// What `main` read from the engine. The default in tests.
  static AppSettings initial = const AppSettings();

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

  void setWifiOnly(bool on) {
    state = state.copyWith(wifiOnly: on);
    onConditionsChange?.call(state);
  }

  void setChargingOnly(bool on) {
    state = state.copyWith(chargingOnly: on);
    onConditionsChange?.call(state);
  }

  /// Set in `main` to pass Wi-Fi-only and charging-only to Android's
  /// background job. Null in tests.
  static void Function(AppSettings)? onConditionsChange;

  /// Set in `main` to pass connections and downloads-at-once to the engine.
  /// Null in tests.
  static void Function(AppSettings)? onEngineChange;
}
