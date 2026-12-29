import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../../app/theme/tokens.dart';
import '../../../app/widgets/surface_card.dart';
import '../../../l10n/app_localizations.dart';
import '../data/battery.dart';
import '../../../app/widgets/side_insets.dart';

typedef BatteryStatus = ({bool exempt, PhoneBrand brand});

/// How to keep downloads running with the screen off on phones that stop
/// background apps (Sprint 19). The phone's own brand comes first and open.
class BatteryGuidePage extends StatefulWidget {
  const BatteryGuidePage({
    super.key,
    this.status = batteryStatus,
    this.openBattery = openBatterySettings,
    this.openApp = openAppSettings,
  });

  /// Replaced in tests.
  final Future<BatteryStatus?> Function() status;
  final Future<bool> Function() openBattery;
  final Future<bool> Function() openApp;

  @override
  State<BatteryGuidePage> createState() => _BatteryGuidePageState();
}

class _BatteryGuidePageState extends State<BatteryGuidePage>
    with WidgetsBindingObserver {
  BatteryStatus? _status;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _refresh();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// Back from Android's settings: the exemption may have changed.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) _refresh();
  }

  Future<void> _refresh() async {
    final s = await widget.status();
    if (mounted) setState(() => _status = s);
  }

  Future<void> _go(Future<bool> Function() open) async {
    final l = AppLocalizations.of(context);
    if (!await open() && mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(l.batteryCantOpen)));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final c = context.colors;
    final s = _status;
    final mine = s?.brand ?? PhoneBrand.other;
    final brands = [mine, ...PhoneBrand.values.where((b) => b != mine)];
    return Scaffold(
      appBar: AppBar(
        title: Text(l.batteryTitle),
        titleTextStyle: Theme.of(context).appBarTheme.titleTextStyle
            ?.copyWith(fontSize: TextSize.lg + 1),
      ),
      body: SideInsets(
        child: ListView(
          padding: const EdgeInsets.fromLTRB(
            Space.s4,
            Space.s2,
            Space.s4,
            Space.s5,
          ),
          children: [
            Text(l.batteryIntro, style: TextStyle(color: c.textMuted)),
            const SizedBox(height: Space.s4),
            if (s != null)
              SurfaceCard(
                padding: const EdgeInsets.all(Space.s4),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        Icon(
                          s.exempt
                              ? Icons.check_circle_rounded
                              : Icons.battery_alert_rounded,
                          color: s.exempt ? c.success : c.warning,
                        ),
                        const SizedBox(width: Space.s3),
                        Expanded(
                          child: Text(
                            s.exempt ? l.batteryExempt : l.batteryNotExempt,
                            style: const TextStyle(fontWeight: FontWeight.w600),
                          ),
                        ),
                      ],
                    ),
                    if (!s.exempt) ...[
                      const SizedBox(height: Space.s3),
                      FilledButton(
                        onPressed: () => _go(widget.openBattery),
                        child: Text(l.batteryOpen),
                      ),
                    ],
                    const SizedBox(height: Space.s2),
                    OutlinedButton(
                      onPressed: () => _go(widget.openApp),
                      child: Text(l.batteryAppInfo),
                    ),
                  ],
                ),
              ),
            const SizedBox(height: Space.s4),
            SurfaceCard(
              child: Column(
                children: [
                  for (final (i, b) in brands.indexed) ...[
                    if (i > 0) const Divider(),
                    ExpansionTile(
                      key: PageStorageKey(b),
                      initiallyExpanded: s != null && b == mine,
                      shape: const Border(),
                      collapsedShape: const Border(),
                      title: Text(_brandName(l, b)),
                      subtitle: s != null && b == mine
                          ? Text(l.batteryYourPhone)
                          : null,
                      childrenPadding: const EdgeInsets.fromLTRB(
                        Space.s4,
                        0,
                        Space.s4,
                        Space.s3,
                      ),
                      expandedAlignment: Alignment.centerLeft,
                      expandedCrossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(_steps(l, b), style: const TextStyle(height: 1.5)),
                        TextButton(
                          style: TextButton.styleFrom(padding: EdgeInsets.zero),
                          onPressed: () => launchUrl(
                            Uri.parse(_moreHelp(b)),
                            mode: LaunchMode.externalApplication,
                          ),
                          child: Text(l.batteryMore),
                        ),
                      ],
                    ),
                  ],
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

String _brandName(AppLocalizations l, PhoneBrand b) => switch (b) {
  PhoneBrand.xiaomi => l.brandXiaomi,
  PhoneBrand.samsung => l.brandSamsung,
  PhoneBrand.huawei => l.brandHuawei,
  PhoneBrand.other => l.brandOther,
};

String _steps(AppLocalizations l, PhoneBrand b) => switch (b) {
  PhoneBrand.xiaomi => l.stepsXiaomi,
  PhoneBrand.samsung => l.stepsSamsung,
  PhoneBrand.huawei => l.stepsHuawei,
  PhoneBrand.other => l.stepsOther,
};

/// dontkillmyapp.com keeps up-to-date, per-model instructions.
String _moreHelp(PhoneBrand b) => switch (b) {
  PhoneBrand.xiaomi => 'https://dontkillmyapp.com/xiaomi',
  PhoneBrand.samsung => 'https://dontkillmyapp.com/samsung',
  PhoneBrand.huawei => 'https://dontkillmyapp.com/huawei',
  PhoneBrand.other => 'https://dontkillmyapp.com/',
};
