// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'download.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$Download {

 int get id; String get url; String get fileName;/// Where the file is on disk; empty where unknown (tests).
 String get filePath; int? get totalSize; int get downloaded; DownloadStatus get status; String? get error;/// Bytes per second while downloading; 0 otherwise.
 int get speed;/// Fill of each connection's byte range (0.0–1.0), in file order.
 List<double> get segments;/// iOS: handed to the system's background transfers until the app
/// takes it back.
 bool get background;
/// Create a copy of Download
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DownloadCopyWith<Download> get copyWith => _$DownloadCopyWithImpl<Download>(this as Download, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as Download;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Download&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.url, _this.url) || other.url == _this.url)&&(identical(other.fileName, _this.fileName) || other.fileName == _this.fileName)&&(identical(other.filePath, _this.filePath) || other.filePath == _this.filePath)&&(identical(other.totalSize, _this.totalSize) || other.totalSize == _this.totalSize)&&(identical(other.downloaded, _this.downloaded) || other.downloaded == _this.downloaded)&&(identical(other.status, _this.status) || other.status == _this.status)&&(identical(other.error, _this.error) || other.error == _this.error)&&(identical(other.speed, _this.speed) || other.speed == _this.speed)&&const DeepCollectionEquality().equals(other.segments, _this.segments)&&(identical(other.background, _this.background) || other.background == _this.background));
}


@override
int get hashCode {
  final _this = this as Download;
  return Object.hash(runtimeType,_this.id,_this.url,_this.fileName,_this.filePath,_this.totalSize,_this.downloaded,_this.status,_this.error,_this.speed,const DeepCollectionEquality().hash(_this.segments),_this.background);
}

@override
String toString() {
  final _this = this as Download;
  return 'Download(id: ${_this.id}, url: ${_this.url}, fileName: ${_this.fileName}, filePath: ${_this.filePath}, totalSize: ${_this.totalSize}, downloaded: ${_this.downloaded}, status: ${_this.status}, error: ${_this.error}, speed: ${_this.speed}, segments: ${_this.segments}, background: ${_this.background})';
}


}

/// @nodoc
abstract mixin class $DownloadCopyWith<$Res>  {
  factory $DownloadCopyWith(Download value, $Res Function(Download) _then) = _$DownloadCopyWithImpl;
@useResult
$Res call({
 int id, String url, String fileName, String filePath, int? totalSize, int downloaded, DownloadStatus status, String? error, int speed, List<double> segments, bool background
});




}
/// @nodoc
class _$DownloadCopyWithImpl<$Res>
    implements $DownloadCopyWith<$Res> {
  _$DownloadCopyWithImpl(this._self, this._then);

  final Download _self;
  final $Res Function(Download) _then;

/// Create a copy of Download
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? url = null,Object? fileName = null,Object? filePath = null,Object? totalSize = freezed,Object? downloaded = null,Object? status = null,Object? error = freezed,Object? speed = null,Object? segments = null,Object? background = null,}) {
  return _then(Download(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as int,url: null == url ? _self.url : url // ignore: cast_nullable_to_non_nullable
as String,fileName: null == fileName ? _self.fileName : fileName // ignore: cast_nullable_to_non_nullable
as String,filePath: null == filePath ? _self.filePath : filePath // ignore: cast_nullable_to_non_nullable
as String,totalSize: freezed == totalSize ? _self.totalSize : totalSize // ignore: cast_nullable_to_non_nullable
as int?,downloaded: null == downloaded ? _self.downloaded : downloaded // ignore: cast_nullable_to_non_nullable
as int,status: null == status ? _self.status : status // ignore: cast_nullable_to_non_nullable
as DownloadStatus,error: freezed == error ? _self.error : error // ignore: cast_nullable_to_non_nullable
as String?,speed: null == speed ? _self.speed : speed // ignore: cast_nullable_to_non_nullable
as int,segments: null == segments ? _self.segments : segments // ignore: cast_nullable_to_non_nullable
as List<double>,background: null == background ? _self.background : background // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}


/// Adds pattern-matching-related methods to [Download].
extension DownloadPatterns on Download {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _Download value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _Download() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _Download value)  $default,){
final _that = this;
switch (_that) {
case _Download():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _Download value)?  $default,){
final _that = this;
switch (_that) {
case _Download() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( int id,  String url,  String fileName,  String filePath,  int? totalSize,  int downloaded,  DownloadStatus status,  String? error,  int speed,  List<double> segments,  bool background)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _Download() when $default != null:
return $default(_that.id,_that.url,_that.fileName,_that.filePath,_that.totalSize,_that.downloaded,_that.status,_that.error,_that.speed,_that.segments,_that.background);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( int id,  String url,  String fileName,  String filePath,  int? totalSize,  int downloaded,  DownloadStatus status,  String? error,  int speed,  List<double> segments,  bool background)  $default,) {final _that = this;
switch (_that) {
case _Download():
return $default(_that.id,_that.url,_that.fileName,_that.filePath,_that.totalSize,_that.downloaded,_that.status,_that.error,_that.speed,_that.segments,_that.background);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( int id,  String url,  String fileName,  String filePath,  int? totalSize,  int downloaded,  DownloadStatus status,  String? error,  int speed,  List<double> segments,  bool background)?  $default,) {final _that = this;
switch (_that) {
case _Download() when $default != null:
return $default(_that.id,_that.url,_that.fileName,_that.filePath,_that.totalSize,_that.downloaded,_that.status,_that.error,_that.speed,_that.segments,_that.background);case _:
  return null;

}
}

}

/// @nodoc


class _Download extends Download {
  const _Download({required this.id, required this.url, required this.fileName, this.filePath = '', this.totalSize, this.downloaded = 0, this.status = DownloadStatus.queued, this.error, this.speed = 0,  List<double> segments = const <double>[], this.background = false}): _segments = segments,super._();
  

@override final  int id;
@override final  String url;
@override final  String fileName;
/// Where the file is on disk; empty where unknown (tests).
@override@JsonKey() final  String filePath;
@override final  int? totalSize;
@override@JsonKey() final  int downloaded;
@override@JsonKey() final  DownloadStatus status;
@override final  String? error;
/// Bytes per second while downloading; 0 otherwise.
@override@JsonKey() final  int speed;
/// Fill of each connection's byte range (0.0–1.0), in file order.
 final  List<double> _segments;
/// Fill of each connection's byte range (0.0–1.0), in file order.
@override@JsonKey() List<double> get segments {
  if (_segments is EqualUnmodifiableListView) return _segments;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_segments);
}

/// iOS: handed to the system's background transfers until the app
/// takes it back.
@override@JsonKey() final  bool background;

/// Create a copy of Download
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DownloadCopyWith<_Download> get copyWith => __$DownloadCopyWithImpl<_Download>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _Download&&(identical(other.id, id) || other.id == id)&&(identical(other.url, url) || other.url == url)&&(identical(other.fileName, fileName) || other.fileName == fileName)&&(identical(other.filePath, filePath) || other.filePath == filePath)&&(identical(other.totalSize, totalSize) || other.totalSize == totalSize)&&(identical(other.downloaded, downloaded) || other.downloaded == downloaded)&&(identical(other.status, status) || other.status == status)&&(identical(other.error, error) || other.error == error)&&(identical(other.speed, speed) || other.speed == speed)&&const DeepCollectionEquality().equals(other.segments, _segments)&&(identical(other.background, background) || other.background == background));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,url,fileName,filePath,totalSize,downloaded,status,error,speed,const DeepCollectionEquality().hash(_segments),background);
}

@override
String toString() {
    return 'Download(id: $id, url: $url, fileName: $fileName, filePath: $filePath, totalSize: $totalSize, downloaded: $downloaded, status: $status, error: $error, speed: $speed, segments: $segments, background: $background)';
}


}

/// @nodoc
abstract mixin class _$DownloadCopyWith<$Res> implements $DownloadCopyWith<$Res> {
  factory _$DownloadCopyWith(_Download value, $Res Function(_Download) _then) = __$DownloadCopyWithImpl;
@override @useResult
$Res call({
 int id, String url, String fileName, String filePath, int? totalSize, int downloaded, DownloadStatus status, String? error, int speed, List<double> segments, bool background
});




}
/// @nodoc
class __$DownloadCopyWithImpl<$Res>
    implements _$DownloadCopyWith<$Res> {
  __$DownloadCopyWithImpl(this._self, this._then);

  final _Download _self;
  final $Res Function(_Download) _then;

/// Create a copy of Download
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? url = null,Object? fileName = null,Object? filePath = null,Object? totalSize = freezed,Object? downloaded = null,Object? status = null,Object? error = freezed,Object? speed = null,Object? segments = null,Object? background = null,}) {
  return _then(_Download(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as int,url: null == url ? _self.url : url // ignore: cast_nullable_to_non_nullable
as String,fileName: null == fileName ? _self.fileName : fileName // ignore: cast_nullable_to_non_nullable
as String,filePath: null == filePath ? _self.filePath : filePath // ignore: cast_nullable_to_non_nullable
as String,totalSize: freezed == totalSize ? _self.totalSize : totalSize // ignore: cast_nullable_to_non_nullable
as int?,downloaded: null == downloaded ? _self.downloaded : downloaded // ignore: cast_nullable_to_non_nullable
as int,status: null == status ? _self.status : status // ignore: cast_nullable_to_non_nullable
as DownloadStatus,error: freezed == error ? _self.error : error // ignore: cast_nullable_to_non_nullable
as String?,speed: null == speed ? _self.speed : speed // ignore: cast_nullable_to_non_nullable
as int,segments: null == segments ? _self._segments : segments // ignore: cast_nullable_to_non_nullable
as List<double>,background: null == background ? _self.background : background // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
