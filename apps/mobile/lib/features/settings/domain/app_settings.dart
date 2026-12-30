import 'package:material_ui/material_ui.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

part 'app_settings.freezed.dart';

@freezed
abstract class AppSettings with _$AppSettings {
  const factory AppSettings({
    @Default(ThemeMode.system) ThemeMode themeMode,

    /// null = the phone's language.
    Locale? locale,

    /// Connections per download (same range as the desktop: 1–16).
    @Default(16) int connections,

    /// Downloads running at the same time.
    @Default(3) int maxConcurrent,

    /// Whether this phone can wait for Wi-Fi or charging (Android 14+).
    @Default(false) bool conditionsSupported,

    /// Download only on an unmetered network (Wi-Fi, Ethernet).
    @Default(false) bool wifiOnly,

    /// Download only while the phone is charging.
    @Default(false) bool chargingOnly,

    /// The iPhone's first-run screen has not been seen yet.
    @Default(false) bool showWelcome,

    /// iPhone: the sheet on background downloads has not been seen yet.
    @Default(false) bool showBackgroundSheet,
  }) = _AppSettings;

  /// Theme from its saved name; the phone's setting for anything else.
  static ThemeMode themeFromSaved(String? name) => ThemeMode.values.firstWhere(
    (m) => m.name == name,
    orElse: () => ThemeMode.system,
  );

  /// Language from its saved code; the phone's language when unset.
  static Locale? localeFromSaved(String? code) =>
      code == null || code.isEmpty ? null : Locale(code);
}
