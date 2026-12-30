import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';

/// A downloaded file outside Ráfaga: in the Files app or the share sheet.
abstract interface class FileActions {
  /// Opens Files at the folder holding [path]. False if it could not.
  Future<bool> showInFiles(String path);

  /// The share sheet for [path] (AirDrop, Save to Photos, Open in…).
  Future<bool> share(String path);

  /// Shows the file itself (Quick Look).
  Future<bool> open(String path);

  /// Opens Files at Ráfaga's download folder.
  Future<bool> showDownloadsFolder();
}

/// iOS: `rafaga/files` in AppDelegate.swift.
class IosFileActions implements FileActions {
  const IosFileActions();

  static const _channel = MethodChannel('rafaga/files');

  Future<bool> _call(String method, String path) async {
    try {
      return await _channel.invokeMethod<bool>(method, {'path': path}) == true;
    } on PlatformException {
      return false;
    }
  }

  @override
  Future<bool> showInFiles(String path) => _call('showInFiles', path);

  @override
  Future<bool> share(String path) => _call('share', path);

  @override
  Future<bool> open(String path) => _call('open', path);

  /// The folder `main` gives the engine: Documents/Ráfaga.
  @override
  Future<bool> showDownloadsFolder() async {
    final docs = await getApplicationDocumentsDirectory();
    return showInFiles('${docs.path}/Ráfaga/');
  }
}

/// Where these actions exist; null elsewhere (Android has its own
/// Downloads folder and file managers).
FileActions? platformFileActions(TargetPlatform platform) =>
    platform == TargetPlatform.iOS ? const IosFileActions() : null;
