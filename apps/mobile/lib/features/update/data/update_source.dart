import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';

import '../domain/release.dart';

/// GitHub could not be reached, or did not answer with a release list.
class UpdateCheckException implements Exception {
  const UpdateCheckException();
}

/// Where the app looks for Android releases and fetches the APK.
abstract interface class UpdateSource {
  /// The newest Android release, or null when none is published. Throws
  /// [UpdateCheckException] when GitHub cannot be reached or answers badly.
  Future<AppRelease?> newest();

  /// Downloads the release's APK and returns its path. [progress] gets
  /// 0.0–1.0.
  Future<String> download(AppRelease release, void Function(double) progress);
}

class GithubUpdateSource implements UpdateSource {
  const GithubUpdateSource();

  /// Fixed. A debug build may point it at a local server to test updates
  /// (`--dart-define=RAFAGA_UPDATE_URL=...`); release builds ignore that.
  static const _releases =
      'https://api.github.com/repos/davidmenendez9901/rafaga/releases?per_page=30';
  static const _override = String.fromEnvironment('RAFAGA_UPDATE_URL');
  static bool get _testServer => kDebugMode && _override.isNotEmpty;
  static Uri get releasesUrl => Uri.parse(_testServer ? _override : _releases);

  HttpClient _client() => HttpClient()
    ..connectionTimeout = const Duration(seconds: 15)
    // No identifier: the same for every copy of the app.
    ..userAgent = 'Rafaga-Android';

  @override
  Future<AppRelease?> newest() async {
    final client = _client();
    try {
      final req = await client.getUrl(releasesUrl);
      req.headers.set(HttpHeaders.acceptHeader, 'application/vnd.github+json');
      final res = await req.close().timeout(const Duration(seconds: 20));
      if (res.statusCode != 200) throw const UpdateCheckException();
      final body = await res.transform(utf8.decoder).join();
      final json = jsonDecode(body);
      if (json is! List) throw const UpdateCheckException();
      return AppRelease.newestIn(
        json,
        trusted: _testServer ? (_) => true : AppRelease.fromGithub,
      );
    } on IOException {
      throw const UpdateCheckException();
    } on TimeoutException {
      throw const UpdateCheckException();
    } on FormatException {
      throw const UpdateCheckException();
    } finally {
      client.close(force: true);
    }
  }

  @override
  Future<String> download(
    AppRelease release,
    void Function(double) progress,
  ) async {
    // The app's cache: shared with the installer through FileProvider
    // (res/xml/file_paths.xml, "updates/").
    final dir = Directory('${(await getTemporaryDirectory()).path}/updates');
    final file = File('${dir.path}/rafaga-${release.version}.apk');
    // Already here from a try that stopped for the install permission: the
    // installer still checks its hash.
    if (file.existsSync() && file.lengthSync() == release.size) {
      progress(1);
      return file.path;
    }
    if (dir.existsSync()) dir.deleteSync(recursive: true);
    dir.createSync(recursive: true);
    final client = _client();
    try {
      final res = await (await client.getUrl(release.apkUrl)).close();
      if (res.statusCode != 200) {
        throw HttpException('HTTP ${res.statusCode}', uri: release.apkUrl);
      }
      final sink = file.openWrite();
      var got = 0;
      try {
        await for (final chunk in res) {
          got += chunk.length;
          if (got > release.size) {
            throw const HttpException('larger than announced');
          }
          sink.add(chunk);
          progress(got / release.size);
        }
      } finally {
        await sink.close();
      }
      if (got != release.size) {
        file.deleteSync();
        throw const HttpException('incomplete download');
      }
      return file.path;
    } finally {
      client.close(force: true);
    }
  }
}

/// What happened when the app asked Android to install an update.
enum InstallResult {
  /// Android's install prompt is on screen.
  started,

  /// The user must allow Ráfaga to install apps; Settings was opened.
  needsPermission,

  /// The file is not the release that was announced (checksum).
  mismatch,

  /// The file is not an update of this app.
  wrongApp,
}

abstract interface class UpdateInstaller {
  Future<InstallResult> install(String path, {String? sha256});
}

/// Android's package installer, through `rafaga/update` (MainActivity).
/// Android itself refuses an APK signed with another key.
class AndroidUpdateInstaller implements UpdateInstaller {
  const AndroidUpdateInstaller();

  static const _channel = MethodChannel('rafaga/update');

  @override
  Future<InstallResult> install(String path, {String? sha256}) async {
    final r = await _channel.invokeMethod<String>('install', {
      'path': path,
      'sha256': sha256,
    });
    return InstallResult.values.firstWhere(
      (v) => v.name == r,
      orElse: () => InstallResult.mismatch,
    );
  }
}
