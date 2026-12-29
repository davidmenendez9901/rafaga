import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path_provider/path_provider.dart';

import 'app/app.dart';
import 'features/downloads/data/bridge_downloads_repository.dart';
import 'features/settings/application/settings_controller.dart';
import 'features/settings/domain/app_settings.dart';
import 'src/rust/api.dart' as engine;
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  const settings = AppSettings();
  final data = await getApplicationSupportDirectory();
  // App-specific folder (the same path Kotlin's Engine.kt uses); MediaStore
  // Downloads comes later in Sprint 19.
  final downloads = Directory(
    '${(await getExternalStorageDirectory() ?? data).path}/Downloads',
  );
  await downloads.create(recursive: true);
  await engine.startEngine(
    dataDir: data.path,
    downloadDir: downloads.path,
    connections: settings.connections,
    maxConcurrent: settings.maxConcurrent,
  );
  // Saved values win over the defaults passed above.
  final saved = await engine.engineSettings();
  SettingsController.initial = settings.copyWith(
    connections: saved[0],
    maxConcurrent: saved[1],
  );
  // Downloads cut off by a kill or a reboot continue.
  if (await engine.resumeInterrupted() > 0) await ensureBackground();
  SettingsController.onEngineChange = (s) {
    engine.setConnections(n: s.connections);
    engine.setMaxConcurrent(n: s.maxConcurrent);
  };
  runApp(const ProviderScope(child: RafagaApp()));
}
