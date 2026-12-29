// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'settings_controller.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning
/// App settings. Connections and downloads at once are saved by the engine
/// (its settings table, which the background job also reads); `main` seeds
/// them through [initial]. Theme and language are held in memory for now.

@ProviderFor(SettingsController)
final settingsControllerProvider = SettingsControllerProvider._();

/// App settings. Connections and downloads at once are saved by the engine
/// (its settings table, which the background job also reads); `main` seeds
/// them through [initial]. Theme and language are held in memory for now.
final class SettingsControllerProvider
    extends $NotifierProvider<SettingsController, AppSettings> {
  /// App settings. Connections and downloads at once are saved by the engine
  /// (its settings table, which the background job also reads); `main` seeds
  /// them through [initial]. Theme and language are held in memory for now.
  SettingsControllerProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'settingsControllerProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$settingsControllerHash();

  @$internal
  @override
  SettingsController create() => SettingsController();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(AppSettings value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<AppSettings>(value),
    );
  }
}

String _$settingsControllerHash() =>
    r'bc21aa61f84a2c7025bc9e5eca314d3bdc39b060';

/// App settings. Connections and downloads at once are saved by the engine
/// (its settings table, which the background job also reads); `main` seeds
/// them through [initial]. Theme and language are held in memory for now.

abstract class _$SettingsController extends $Notifier<AppSettings> {
  AppSettings build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AppSettings, AppSettings>;
    final element =
        ref.element
            as $ClassProviderElement<
              AnyNotifier<AppSettings, AppSettings>,
              AppSettings,
              Object?,
              Object?
            >;
    return element.handleCreate(ref, build);
  }
}
