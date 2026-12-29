import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:package_info_plus/package_info_plus.dart';

import '../data/update_source.dart';
import '../domain/release.dart';

/// The result of asking GitHub for a newer Android release.
sealed class UpdateCheck {
  const UpdateCheck();
}

class UpToDate extends UpdateCheck {
  const UpToDate();
}

class CheckFailed extends UpdateCheck {
  const CheckFailed();
}

class UpdateAvailable extends UpdateCheck {
  const UpdateAvailable(this.release);
  final AppRelease release;
}

/// Self-update of the GitHub build: finds a newer release, downloads its
/// APK and hands it to Android's installer.
class Updater {
  Updater({
    required this.source,
    required this.installer,
    required this.currentVersion,
  });

  final UpdateSource source;
  final UpdateInstaller installer;
  final Future<Version?> Function() currentVersion;

  /// The updater for this build; null where the app does not update
  /// itself: the Play build (the store does), iOS, tests.
  static Updater? forPlatform() {
    if (defaultTargetPlatform != TargetPlatform.android ||
        appFlavor != 'github') {
      return null;
    }
    return Updater(
      source: const GithubUpdateSource(),
      installer: const AndroidUpdateInstaller(),
      currentVersion: () async =>
          Version.tryParse((await PackageInfo.fromPlatform()).version),
    );
  }

  Future<UpdateCheck> check() async {
    final AppRelease? release;
    try {
      release = await source.newest();
    } on UpdateCheckException {
      return const CheckFailed();
    }
    final current = await currentVersion();
    if (current == null) return const CheckFailed();
    // None published yet counts as up to date.
    return release != null && release.version > current
        ? UpdateAvailable(release)
        : const UpToDate();
  }

  /// Downloads and installs; throws [Exception]s from the download.
  Future<InstallResult> update(
    AppRelease release,
    void Function(double) progress,
  ) async {
    final path = await source.download(release, progress);
    return installer.install(path, sha256: release.sha256);
  }
}
