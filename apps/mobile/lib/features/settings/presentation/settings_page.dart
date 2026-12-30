import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../../app/theme/tokens.dart';
import '../../../app/widgets/surface_card.dart';
import '../../../l10n/app_localizations.dart';
import '../../backup/presentation/backup_tiles.dart';
import '../../downloads/application/downloads_providers.dart';
import '../application/settings_controller.dart';
import '../../../app/widgets/side_insets.dart';

class SettingsPage extends ConsumerWidget {
  const SettingsPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = AppLocalizations.of(context);
    final s = ref.watch(settingsControllerProvider);
    final c = ref.read(settingsControllerProvider.notifier);
    final files = ref.read(fileActionsProvider)(Theme.of(context).platform);
    final ios = Theme.of(context).platform == TargetPlatform.iOS;
    return Scaffold(
      appBar: AppBar(title: Text(l.settings)),
      body: SideInsets(
        child: ListView(
          padding: const EdgeInsets.fromLTRB(Space.s4, 0, Space.s4, Space.s5),
          children: [
            _Section(l.sectionAppearance, [
              ListTile(
                title: Text(l.theme),
                // Capped, so a long label or a large system font shortens
                // the choice instead of pushing it out of the row.
                trailing: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 170),
                  child: DropdownButton<ThemeMode>(
                    isExpanded: true,
                    // iOS: the value and a chevron, no underline.
                    underline: ios ? const SizedBox.shrink() : null,
                    icon: ios ? const Icon(Icons.chevron_right_rounded) : null,
                    alignment: ios
                        ? AlignmentDirectional.centerEnd
                        : AlignmentDirectional.centerStart,
                    style: ios
                        ? TextStyle(
                            color: context.colors.textMuted,
                            fontSize: TextSize.md,
                          )
                        : null,
                    value: s.themeMode,
                    onChanged: (m) => m == null ? null : c.setThemeMode(m),
                    items: [
                      DropdownMenuItem(
                        value: ThemeMode.system,
                        child: Text(
                          l.themeSystem,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      DropdownMenuItem(
                        value: ThemeMode.light,
                        child: Text(
                          l.themeLight,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      DropdownMenuItem(
                        value: ThemeMode.dark,
                        child: Text(
                          l.themeDark,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              ListTile(
                title: Text(l.language),
                // Capped, so a long label or a large system font shortens
                // the choice instead of pushing it out of the row.
                trailing: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 170),
                  child: DropdownButton<String>(
                    isExpanded: true,
                    // iOS: the value and a chevron, no underline.
                    underline: ios ? const SizedBox.shrink() : null,
                    icon: ios ? const Icon(Icons.chevron_right_rounded) : null,
                    alignment: ios
                        ? AlignmentDirectional.centerEnd
                        : AlignmentDirectional.centerStart,
                    style: ios
                        ? TextStyle(
                            color: context.colors.textMuted,
                            fontSize: TextSize.md,
                          )
                        : null,
                    value: s.locale?.languageCode ?? '',
                    onChanged: (code) => c.setLocale(
                      code == null || code.isEmpty ? null : Locale(code),
                    ),
                    items: [
                      DropdownMenuItem(
                        value: '',
                        child: Text(
                          l.languageSystem,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      const DropdownMenuItem(
                        value: 'es',
                        child: Text('Español'),
                      ),
                      const DropdownMenuItem(
                        value: 'en',
                        child: Text('English'),
                      ),
                    ],
                  ),
                ),
              ),
            ]),
            _Section(l.sectionDownloads, [
              // iOS uses steppers (the redesign); elsewhere, sliders.
              if (ios) ...[
                ListTile(
                  title: Text(l.connections),
                  trailing: _Stepper(
                    value: s.connections,
                    min: 1,
                    max: 16,
                    onChanged: c.setConnections,
                  ),
                ),
                ListTile(
                  title: Text(l.maxConcurrent),
                  trailing: _Stepper(
                    value: s.maxConcurrent,
                    min: 1,
                    max: 10,
                    onChanged: c.setMaxConcurrent,
                  ),
                ),
              ] else ...[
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
              ],
            ]),
            _Section(l.sectionNetwork, [
              // Battery optimisation and OEM task killers are Android's.
              if (Theme.of(context).platform == TargetPlatform.android)
                ListTile(
                  leading: const Icon(Icons.battery_saver_outlined),
                  title: Text(l.batteryTitle),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () => context.go('/settings/battery'),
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
            ]),
            if (files != null)
              _Section(l.sectionFiles, [
                ListTile(
                  leading: const Icon(Icons.folder_open_outlined),
                  title: Text(l.openFolderInFiles),
                  subtitle: Text(l.filesHint),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () async {
                    if (!await files.showDownloadsFolder() && context.mounted) {
                      ScaffoldMessenger.of(
                        context,
                      ).showSnackBar(SnackBar(content: Text(l.filesCantOpen)));
                    }
                  },
                ),
              ]),
            _Section(l.sectionBackup, backupTiles(context, ref)),
            _Section(l.sectionInfo, [
              if (Theme.of(context).platform == TargetPlatform.iOS)
                ListTile(
                  leading: const Icon(Icons.phone_iphone),
                  title: Text(l.welcomeSettingsTile),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () => context.go('/settings/iphone'),
                ),
              ListTile(
                leading: const Icon(Icons.info_outline),
                title: Text(l.about),
                trailing: const Icon(Icons.chevron_right),
                onTap: () => context.go('/settings/about'),
              ),
            ]),
          ],
        ),
      ),
    );
  }
}

/// A titled group of settings in one card (redesign).
class _Section extends StatelessWidget {
  const _Section(this.title, this.children);

  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    // Network has no rows on iOS (no battery guide, no Wi-Fi or charging
    // conditions): no heading over an empty card.
    if (children.isEmpty) return const SizedBox.shrink();
    final c = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.s4, Space.s5, 0, Space.s2),
          child: Text(
            title.toUpperCase(),
            style: TextStyle(
              fontSize: TextSize.xs,
              fontWeight: FontWeight.w600,
              letterSpacing: 0.6,
              color: c.textMuted,
            ),
          ),
        ),
        SurfaceCard(
          child: Column(
            children: [
              for (final (i, w) in children.indexed) ...[
                if (i > 0) const Divider(indent: Space.s4),
                w,
              ],
            ],
          ),
        ),
      ],
    );
  }
}

/// An iOS stepper: the value, then − and + side by side.
class _Stepper extends StatelessWidget {
  const _Stepper({
    required this.value,
    required this.min,
    required this.max,
    required this.onChanged,
  });

  final int value;
  final int min;
  final int max;
  final ValueChanged<int> onChanged;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    Widget button(String label, IconData icon, int? to) => SizedBox(
      width: 46,
      height: 32,
      child: IconButton(
        tooltip: label,
        padding: EdgeInsets.zero,
        iconSize: 18,
        icon: Icon(icon),
        onPressed: to == null ? null : () => onChanged(to),
      ),
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          '$value',
          style: TextStyle(
            color: c.textMuted,
            fontFeatures: const [FontFeature.tabularFigures()],
          ),
        ),
        const SizedBox(width: Space.s3),
        DecoratedBox(
          decoration: BoxDecoration(
            color: c.textMuted.withValues(alpha: 0.14),
            borderRadius: BorderRadius.circular(Radii.md),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              button(
                l.stepLess,
                Icons.remove_rounded,
                value > min ? value - 1 : null,
              ),
              SizedBox(
                width: 1,
                height: 18,
                child: ColoredBox(color: c.border),
              ),
              button(
                l.stepMore,
                Icons.add_rounded,
                value < max ? value + 1 : null,
              ),
            ],
          ),
        ),
      ],
    );
  }
}
