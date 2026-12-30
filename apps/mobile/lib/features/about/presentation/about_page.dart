import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../../l10n/app_localizations.dart';
import '../../../app/theme/tokens.dart';
import '../../../app/widgets/side_insets.dart';
import '../../../app/widgets/surface_card.dart';
import '../../update/application/updater.dart';
import '../../update/presentation/update_tile.dart';

/// Links on the About page. Public on purpose: the developer chose them.
abstract final class AboutLinks {
  static const github = 'https://github.com/davidmenendez9901';
  static const website = 'https://davidmenendez.dev';
  static const email = 'hello@davidmenendez.dev';
  static const source = 'https://github.com/davidmenendez9901/rafaga';
  static const issues = 'https://github.com/davidmenendez9901/rafaga/issues';
  static const privacy = 'https://davidmenendez9901.github.io/rafaga/privacy/';
}

class AboutPage extends StatelessWidget {
  const AboutPage({
    super.key,
    this.open = _launch,
    this.version = _version,
    this.updater = Updater.forPlatform,
  });

  /// The self-updater; returns null where the app has none (Play, iOS).
  final Updater? Function() updater;

  /// Opens a link; replaced in tests.
  final Future<bool> Function(Uri) open;

  /// The installed app's version, read from the package at run time (from
  /// `version:` in pubspec.yaml, which the build writes into the APK), so it
  /// never needs updating by hand. Replaced in tests.
  final Future<String> Function() version;

  static Future<String> _version() async =>
      (await PackageInfo.fromPlatform()).version;

  static Future<bool> _launch(Uri uri) =>
      launchUrl(uri, mode: LaunchMode.externalApplication);

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    Future<void> go(String link) async {
      final ok = await open(Uri.parse(link)).catchError((_) => false);
      if (!ok && context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(l.linkFailed)));
      }
    }

    final c = context.colors;
    final muted = TextStyle(color: c.textMuted);
    final platform = switch (defaultTargetPlatform) {
      TargetPlatform.android => 'Android',
      TargetPlatform.iOS => 'iPhone',
      _ => null,
    };
    final update = updater();
    final spanish = Localizations.localeOf(context).languageCode == 'es';

    return Scaffold(
      appBar: AppBar(title: Text(l.about)),
      body: SideInsets(
        child: ListView(
          padding: const EdgeInsets.fromLTRB(Space.s4, Space.s2, Space.s4, 32),
          children: [
            // The app: icon, name, version for this platform, one line.
            SurfaceCard(
              padding: const EdgeInsets.all(Space.s5),
              child: Row(
                children: [
                  ClipRRect(
                    borderRadius: BorderRadius.circular(16),
                    child: Image.asset(
                      'assets/icon.png',
                      width: 64,
                      height: 64,
                      semanticLabel: 'Ráfaga',
                    ),
                  ),
                  const SizedBox(width: Space.s4),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Ráfaga',
                          style: const TextStyle(
                            fontSize: 22,
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                        FutureBuilder<String>(
                          future: version(),
                          builder: (context, snap) => Text(
                            !snap.hasData
                                ? ' '
                                : platform == null
                                ? l.versionLabel(snap.data!)
                                : l.versionFor(snap.data!, platform),
                            style: muted,
                          ),
                        ),
                        Text(l.aboutTagline, style: muted),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            _Group(
              l.developer,
              SurfaceCard(
                padding: const EdgeInsets.all(Space.s4),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        CircleAvatar(
                          radius: 28,
                          backgroundColor: c.accent.withValues(alpha: 0.14),
                          child: Text(
                            'DM',
                            style: TextStyle(
                              color: c.accent,
                              fontWeight: FontWeight.w700,
                              fontSize: TextSize.lg,
                            ),
                          ),
                        ),
                        const SizedBox(width: Space.s4),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              const Text(
                                'David Menendez',
                                style: TextStyle(
                                  fontSize: TextSize.lg,
                                  fontWeight: FontWeight.w700,
                                ),
                              ),
                              Text(l.developerRole, style: muted),
                            ],
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: Space.s4),
                    Row(
                      children: [
                        Expanded(
                          child: OutlinedButton.icon(
                            icon: const Icon(Icons.code, size: 20),
                            label: const Text('GitHub'),
                            onPressed: () => go(AboutLinks.github),
                          ),
                        ),
                        const SizedBox(width: Space.s3),
                        Expanded(
                          child: OutlinedButton.icon(
                            icon: const Icon(Icons.public, size: 20),
                            label: Text(l.website),
                            onPressed: () => go(AboutLinks.website),
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: Space.s3),
                    Wrap(
                      children: [
                        Text('${l.contact}: ', style: muted),
                        InkWell(
                          onTap: () => go('mailto:${AboutLinks.email}'),
                          child: Text(
                            AboutLinks.email,
                            style: muted.copyWith(
                              decoration: TextDecoration.underline,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
            _Group(
              l.project,
              SurfaceCard(
                child: Column(
                  children: [
                    if (update != null) ...[
                      UpdateTile(updater: update, open: open),
                      const Divider(indent: Space.s4),
                    ],
                    _Link(l.sourceCode, () => go(AboutLinks.source)),
                    const Divider(indent: Space.s4),
                    _Link(l.reportProblem, () => go(AboutLinks.issues)),
                    const Divider(indent: Space.s4),
                    _Link(
                      l.openSourceLicenses,
                      () => showLicensePage(
                        context: context,
                        applicationName: 'Ráfaga',
                        applicationLegalese: l.licenseNotice,
                      ),
                      external: false,
                    ),
                  ],
                ),
              ),
            ),
            _Group(
              l.privacy,
              SurfaceCard(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Padding(
                      padding: const EdgeInsets.all(Space.s4),
                      child: Text(
                        update == null
                            ? l.privacySummary
                            : '${l.privacySummary} ${l.privacyUpdates}',
                        style: muted,
                      ),
                    ),
                    const Divider(indent: Space.s4),
                    _Link(
                      l.privacyPolicy,
                      () => go(
                        spanish
                            ? '${AboutLinks.privacy}#política-de-privacidad--ráfaga'
                            : AboutLinks.privacy,
                      ),
                    ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: Space.s5),
            Text(
              '${l.licenseNotice}\n${l.madeWith}',
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodySmall
                  ?.copyWith(color: c.textMuted),
            ),
          ],
        ),
      ),
    );
  }
}

/// A row that opens something: outside the app (↗) or a page in it (›).
class _Link extends StatelessWidget {
  const _Link(this.title, this.onTap, {this.external = true});

  final String title;
  final VoidCallback onTap;
  final bool external;

  @override
  Widget build(BuildContext context) => ListTile(
    title: Text(title),
    trailing: Icon(
      external ? Icons.north_east : Icons.chevron_right,
      size: 20,
      color: context.colors.textMuted,
    ),
    onTap: onTap,
  );
}

/// A titled group: the redesign's uppercase heading over one card.
class _Group extends StatelessWidget {
  const _Group(this.title, this.card);

  final String title;
  final Widget card;

  @override
  Widget build(BuildContext context) => Column(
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
            color: context.colors.textMuted,
          ),
        ),
      ),
      card,
    ],
  );
}
