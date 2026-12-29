import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../../l10n/app_localizations.dart';
import '../application/settings_controller.dart';

class SettingsPage extends ConsumerWidget {
  const SettingsPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final s = ref.watch(settingsControllerProvider);
    final c = ref.read(settingsControllerProvider.notifier);
    return Scaffold(
      appBar: AppBar(title: Text(l.settings)),
      body: ListView(
        children: [
          ListTile(
            title: Text(l.theme),
            trailing: DropdownButton<ThemeMode>(
              value: s.themeMode,
              onChanged: (m) => m == null ? null : c.setThemeMode(m),
              items: [
                DropdownMenuItem(
                  value: ThemeMode.system,
                  child: Text(l.themeSystem),
                ),
                DropdownMenuItem(
                  value: ThemeMode.light,
                  child: Text(l.themeLight),
                ),
                DropdownMenuItem(
                  value: ThemeMode.dark,
                  child: Text(l.themeDark),
                ),
              ],
            ),
          ),
          ListTile(
            title: Text(l.language),
            trailing: DropdownButton<String>(
              value: s.locale?.languageCode ?? '',
              onChanged: (code) => c.setLocale(
                code == null || code.isEmpty ? null : Locale(code),
              ),
              items: [
                DropdownMenuItem(value: '', child: Text(l.languageSystem)),
                const DropdownMenuItem(value: 'es', child: Text('Español')),
                const DropdownMenuItem(value: 'en', child: Text('English')),
              ],
            ),
          ),
          ListTile(
            title: Text(l.connections),
            subtitle: Slider(
              value: s.connections.toDouble(),
              min: 1,
              max: 16,
              divisions: 15,
              label: '${s.connections}',
              onChanged: (v) => c.setConnections(v.round()),
            ),
            trailing: Text('${s.connections}'),
          ),
          ListTile(
            title: Text(l.maxConcurrent),
            subtitle: Slider(
              value: s.maxConcurrent.toDouble(),
              min: 1,
              max: 10,
              divisions: 9,
              label: '${s.maxConcurrent}',
              onChanged: (v) => c.setMaxConcurrent(v.round()),
            ),
            trailing: Text('${s.maxConcurrent}'),
          ),
          if (s.conditionsSupported) ...[
            SwitchListTile(
              title: Text(l.wifiOnly),
              subtitle: Text(l.wifiOnlyHint),
              value: s.wifiOnly,
              onChanged: c.setWifiOnly,
            ),
            SwitchListTile(
              title: Text(l.chargingOnly),
              subtitle: Text(l.chargingOnlyHint),
              value: s.chargingOnly,
              onChanged: c.setChargingOnly,
            ),
          ],
          const Divider(),
          ListTile(
            leading: const Icon(Icons.info_outline),
            title: Text(l.about),
            trailing: const Icon(Icons.chevron_right),
            onTap: () => context.go('/settings/about'),
          ),
        ],
      ),
    );
  }
}
