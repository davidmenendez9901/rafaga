import 'package:flutter/services.dart';

/// Saving and opening a backup file where the user chooses.
abstract interface class BackupFiles {
  /// Asks where to save [text] as [name]. False if the user cancelled.
  Future<bool> save(String name, String text);

  /// Asks for a file and returns its text; null if the user cancelled.
  Future<String?> open();
}

/// Android's document picker (Storage Access Framework): no storage
/// permission, the user picks the place.
class AndroidBackupFiles implements BackupFiles {
  const AndroidBackupFiles();

  static const _channel = MethodChannel('rafaga/files');

  @override
  Future<bool> save(String name, String text) async =>
      await _channel.invokeMethod<bool>('save', {'name': name, 'text': text}) ==
      true;

  @override
  Future<String?> open() => _channel.invokeMethod<String>('open');
}

/// The picker for this platform; null where export and import are not
/// offered yet (iOS gets them with its own document picker, Sprint 22).
BackupFiles? platformBackupFiles(TargetPlatform platform) =>
    platform == TargetPlatform.android ? const AndroidBackupFiles() : null;
