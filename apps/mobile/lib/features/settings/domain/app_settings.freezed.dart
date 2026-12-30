// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'app_settings.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$AppSettings {

 ThemeMode get themeMode;/// null = the phone's language.
 Locale? get locale;/// Connections per download (same range as the desktop: 1–16).
 int get connections;/// Downloads running at the same time.
 int get maxConcurrent;/// Whether this phone can wait for Wi-Fi or charging (Android 14+).
 bool get conditionsSupported;/// Download only on an unmetered network (Wi-Fi, Ethernet).
 bool get wifiOnly;/// Download only while the phone is charging.
 bool get chargingOnly;/// The iPhone's first-run screen has not been seen yet.
 bool get showWelcome;/// iPhone: the sheet on background downloads has not been seen yet.
 bool get showBackgroundSheet;
/// Create a copy of AppSettings
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppSettingsCopyWith<AppSettings> get copyWith => _$AppSettingsCopyWithImpl<AppSettings>(this as AppSettings, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AppSettings;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AppSettings&&(identical(other.themeMode, _this.themeMode) || other.themeMode == _this.themeMode)&&(identical(other.locale, _this.locale) || other.locale == _this.locale)&&(identical(other.connections, _this.connections) || other.connections == _this.connections)&&(identical(other.maxConcurrent, _this.maxConcurrent) || other.maxConcurrent == _this.maxConcurrent)&&(identical(other.conditionsSupported, _this.conditionsSupported) || other.conditionsSupported == _this.conditionsSupported)&&(identical(other.wifiOnly, _this.wifiOnly) || other.wifiOnly == _this.wifiOnly)&&(identical(other.chargingOnly, _this.chargingOnly) || other.chargingOnly == _this.chargingOnly)&&(identical(other.showWelcome, _this.showWelcome) || other.showWelcome == _this.showWelcome)&&(identical(other.showBackgroundSheet, _this.showBackgroundSheet) || other.showBackgroundSheet == _this.showBackgroundSheet));
}


@override
int get hashCode {
  final _this = this as AppSettings;
  return Object.hash(runtimeType,_this.themeMode,_this.locale,_this.connections,_this.maxConcurrent,_this.conditionsSupported,_this.wifiOnly,_this.chargingOnly,_this.showWelcome,_this.showBackgroundSheet);
}

@override
String toString() {
  final _this = this as AppSettings;
  return 'AppSettings(themeMode: ${_this.themeMode}, locale: ${_this.locale}, connections: ${_this.connections}, maxConcurrent: ${_this.maxConcurrent}, conditionsSupported: ${_this.conditionsSupported}, wifiOnly: ${_this.wifiOnly}, chargingOnly: ${_this.chargingOnly}, showWelcome: ${_this.showWelcome}, showBackgroundSheet: ${_this.showBackgroundSheet})';
}


}

/// @nodoc
abstract mixin class $AppSettingsCopyWith<$Res>  {
  factory $AppSettingsCopyWith(AppSettings value, $Res Function(AppSettings) _then) = _$AppSettingsCopyWithImpl;
@useResult
$Res call({
 ThemeMode themeMode, Locale? locale, int connections, int maxConcurrent, bool conditionsSupported, bool wifiOnly, bool chargingOnly, bool showWelcome, bool showBackgroundSheet
});




}
/// @nodoc
class _$AppSettingsCopyWithImpl<$Res>
    implements $AppSettingsCopyWith<$Res> {
  _$AppSettingsCopyWithImpl(this._self, this._then);

  final AppSettings _self;
  final $Res Function(AppSettings) _then;

/// Create a copy of AppSettings
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? themeMode = null,Object? locale = freezed,Object? connections = null,Object? maxConcurrent = null,Object? conditionsSupported = null,Object? wifiOnly = null,Object? chargingOnly = null,Object? showWelcome = null,Object? showBackgroundSheet = null,}) {
  return _then(AppSettings(
themeMode: null == themeMode ? _self.themeMode : themeMode // ignore: cast_nullable_to_non_nullable
as ThemeMode,locale: freezed == locale ? _self.locale : locale // ignore: cast_nullable_to_non_nullable
as Locale?,connections: null == connections ? _self.connections : connections // ignore: cast_nullable_to_non_nullable
as int,maxConcurrent: null == maxConcurrent ? _self.maxConcurrent : maxConcurrent // ignore: cast_nullable_to_non_nullable
as int,conditionsSupported: null == conditionsSupported ? _self.conditionsSupported : conditionsSupported // ignore: cast_nullable_to_non_nullable
as bool,wifiOnly: null == wifiOnly ? _self.wifiOnly : wifiOnly // ignore: cast_nullable_to_non_nullable
as bool,chargingOnly: null == chargingOnly ? _self.chargingOnly : chargingOnly // ignore: cast_nullable_to_non_nullable
as bool,showWelcome: null == showWelcome ? _self.showWelcome : showWelcome // ignore: cast_nullable_to_non_nullable
as bool,showBackgroundSheet: null == showBackgroundSheet ? _self.showBackgroundSheet : showBackgroundSheet // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}


/// Adds pattern-matching-related methods to [AppSettings].
extension AppSettingsPatterns on AppSettings {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _AppSettings value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _AppSettings() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _AppSettings value)  $default,){
final _that = this;
switch (_that) {
case _AppSettings():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _AppSettings value)?  $default,){
final _that = this;
switch (_that) {
case _AppSettings() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( ThemeMode themeMode,  Locale? locale,  int connections,  int maxConcurrent,  bool conditionsSupported,  bool wifiOnly,  bool chargingOnly,  bool showWelcome,  bool showBackgroundSheet)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _AppSettings() when $default != null:
return $default(_that.themeMode,_that.locale,_that.connections,_that.maxConcurrent,_that.conditionsSupported,_that.wifiOnly,_that.chargingOnly,_that.showWelcome,_that.showBackgroundSheet);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( ThemeMode themeMode,  Locale? locale,  int connections,  int maxConcurrent,  bool conditionsSupported,  bool wifiOnly,  bool chargingOnly,  bool showWelcome,  bool showBackgroundSheet)  $default,) {final _that = this;
switch (_that) {
case _AppSettings():
return $default(_that.themeMode,_that.locale,_that.connections,_that.maxConcurrent,_that.conditionsSupported,_that.wifiOnly,_that.chargingOnly,_that.showWelcome,_that.showBackgroundSheet);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( ThemeMode themeMode,  Locale? locale,  int connections,  int maxConcurrent,  bool conditionsSupported,  bool wifiOnly,  bool chargingOnly,  bool showWelcome,  bool showBackgroundSheet)?  $default,) {final _that = this;
switch (_that) {
case _AppSettings() when $default != null:
return $default(_that.themeMode,_that.locale,_that.connections,_that.maxConcurrent,_that.conditionsSupported,_that.wifiOnly,_that.chargingOnly,_that.showWelcome,_that.showBackgroundSheet);case _:
  return null;

}
}

}

/// @nodoc


class _AppSettings implements AppSettings {
  const _AppSettings({this.themeMode = ThemeMode.system, this.locale, this.connections = 16, this.maxConcurrent = 3, this.conditionsSupported = false, this.wifiOnly = false, this.chargingOnly = false, this.showWelcome = false, this.showBackgroundSheet = false});
  

@override@JsonKey() final  ThemeMode themeMode;
/// null = the phone's language.
@override final  Locale? locale;
/// Connections per download (same range as the desktop: 1–16).
@override@JsonKey() final  int connections;
/// Downloads running at the same time.
@override@JsonKey() final  int maxConcurrent;
/// Whether this phone can wait for Wi-Fi or charging (Android 14+).
@override@JsonKey() final  bool conditionsSupported;
/// Download only on an unmetered network (Wi-Fi, Ethernet).
@override@JsonKey() final  bool wifiOnly;
/// Download only while the phone is charging.
@override@JsonKey() final  bool chargingOnly;
/// The iPhone's first-run screen has not been seen yet.
@override@JsonKey() final  bool showWelcome;
/// iPhone: the sheet on background downloads has not been seen yet.
@override@JsonKey() final  bool showBackgroundSheet;

/// Create a copy of AppSettings
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AppSettingsCopyWith<_AppSettings> get copyWith => __$AppSettingsCopyWithImpl<_AppSettings>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AppSettings&&(identical(other.themeMode, themeMode) || other.themeMode == themeMode)&&(identical(other.locale, locale) || other.locale == locale)&&(identical(other.connections, connections) || other.connections == connections)&&(identical(other.maxConcurrent, maxConcurrent) || other.maxConcurrent == maxConcurrent)&&(identical(other.conditionsSupported, conditionsSupported) || other.conditionsSupported == conditionsSupported)&&(identical(other.wifiOnly, wifiOnly) || other.wifiOnly == wifiOnly)&&(identical(other.chargingOnly, chargingOnly) || other.chargingOnly == chargingOnly)&&(identical(other.showWelcome, showWelcome) || other.showWelcome == showWelcome)&&(identical(other.showBackgroundSheet, showBackgroundSheet) || other.showBackgroundSheet == showBackgroundSheet));
}


@override
int get hashCode {
    return Object.hash(runtimeType,themeMode,locale,connections,maxConcurrent,conditionsSupported,wifiOnly,chargingOnly,showWelcome,showBackgroundSheet);
}

@override
String toString() {
    return 'AppSettings(themeMode: $themeMode, locale: $locale, connections: $connections, maxConcurrent: $maxConcurrent, conditionsSupported: $conditionsSupported, wifiOnly: $wifiOnly, chargingOnly: $chargingOnly, showWelcome: $showWelcome, showBackgroundSheet: $showBackgroundSheet)';
}


}

/// @nodoc
abstract mixin class _$AppSettingsCopyWith<$Res> implements $AppSettingsCopyWith<$Res> {
  factory _$AppSettingsCopyWith(_AppSettings value, $Res Function(_AppSettings) _then) = __$AppSettingsCopyWithImpl;
@override @useResult
$Res call({
 ThemeMode themeMode, Locale? locale, int connections, int maxConcurrent, bool conditionsSupported, bool wifiOnly, bool chargingOnly, bool showWelcome, bool showBackgroundSheet
});




}
/// @nodoc
class __$AppSettingsCopyWithImpl<$Res>
    implements _$AppSettingsCopyWith<$Res> {
  __$AppSettingsCopyWithImpl(this._self, this._then);

  final _AppSettings _self;
  final $Res Function(_AppSettings) _then;

/// Create a copy of AppSettings
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? themeMode = null,Object? locale = freezed,Object? connections = null,Object? maxConcurrent = null,Object? conditionsSupported = null,Object? wifiOnly = null,Object? chargingOnly = null,Object? showWelcome = null,Object? showBackgroundSheet = null,}) {
  return _then(_AppSettings(
themeMode: null == themeMode ? _self.themeMode : themeMode // ignore: cast_nullable_to_non_nullable
as ThemeMode,locale: freezed == locale ? _self.locale : locale // ignore: cast_nullable_to_non_nullable
as Locale?,connections: null == connections ? _self.connections : connections // ignore: cast_nullable_to_non_nullable
as int,maxConcurrent: null == maxConcurrent ? _self.maxConcurrent : maxConcurrent // ignore: cast_nullable_to_non_nullable
as int,conditionsSupported: null == conditionsSupported ? _self.conditionsSupported : conditionsSupported // ignore: cast_nullable_to_non_nullable
as bool,wifiOnly: null == wifiOnly ? _self.wifiOnly : wifiOnly // ignore: cast_nullable_to_non_nullable
as bool,chargingOnly: null == chargingOnly ? _self.chargingOnly : chargingOnly // ignore: cast_nullable_to_non_nullable
as bool,showWelcome: null == showWelcome ? _self.showWelcome : showWelcome // ignore: cast_nullable_to_non_nullable
as bool,showBackgroundSheet: null == showBackgroundSheet ? _self.showBackgroundSheet : showBackgroundSheet // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
