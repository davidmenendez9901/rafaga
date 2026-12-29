import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path_provider/path_provider.dart';

import 'app/app.dart';
import 'features/settings/application/settings_controller.dart';
import 'features/settings/domain/app_settings.dart';
import 'src/rust/api.dart' as engine;
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  const settings = AppSettings();
  final data = await getApplicationSupportDirectory();
  // App-specific folder for now; MediaStore Downloads comes with Sprint 19.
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
  SettingsController.onEngineChange = (s) {
    engine.setConnections(n: s.connections);
    engine.setMaxConcurrent(n: s.maxConcurrent);
  };
  runApp(const ProviderScope(child: RafagaApp()));
}
