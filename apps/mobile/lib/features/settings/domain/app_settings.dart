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
  }) = _AppSettings;
}
