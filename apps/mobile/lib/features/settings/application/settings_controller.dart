import 'package:material_ui/material_ui.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../domain/app_settings.dart';

part 'settings_controller.g.dart';

/// App settings. Connections and downloads at once are saved by the engine
/// (its settings table, which the background job also reads); `main` seeds
/// them through [initial]. Theme and language are saved in the same table
/// through [onUiChange].
@Riverpod(keepAlive: true)
class SettingsController extends _$SettingsController {
  @override
  AppSettings build() => initial;

  /// What `main` read from the engine. The default in tests.
  static AppSettings initial = const AppSettings();

  void setThemeMode(ThemeMode mode) {
    state = state.copyWith(themeMode: mode);
    onUiChange?.call('theme', mode.name);
  }

  void setLocale(Locale? locale) {
    state = state.copyWith(locale: locale);
    onUiChange?.call('locale', locale?.languageCode ?? '');
  }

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

  /// The first-run screen was closed: not shown on later launches.
  void welcomeDone() {
    state = state.copyWith(showWelcome: false);
    onUiChange?.call(welcomeKey, '1');
  }

  /// Saved once the iPhone's first-run screen has been seen.
  static const welcomeKey = 'iphoneWelcomeSeen';

  /// The sheet on background downloads was closed: shown only once.
  void backgroundSheetDone() {
    state = state.copyWith(showBackgroundSheet: false);
    onUiChange?.call(backgroundSheetKey, '1');
  }

  /// Saved once the iPhone's sheet on background downloads has been seen.
  static const backgroundSheetKey = 'iphoneBackgroundSeen';

  /// Set in `main` to pass Wi-Fi-only and charging-only to Android's
  /// background job. Null in tests.
  static void Function(AppSettings)? onConditionsChange;

  /// Set in `main` to save theme and language (key, value; empty clears).
  /// Null in tests.
  static void Function(String key, String value)? onUiChange;

  /// Set in `main` to pass connections and downloads-at-once to the engine.
  /// Null in tests.
  static void Function(AppSettings)? onEngineChange;
}
