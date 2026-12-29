import 'package:material_ui/material_ui.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../../l10n/app_localizations.dart';
import '../../../app/widgets/side_insets.dart';
import '../../update/application/updater.dart';
import '../../update/presentation/update_tile.dart';

/// Links on the About page. Public on purpose: the developer chose them.
abstract final class AboutLinks {
  static const github = 'https://github.com/davidmenendez9901';
  static const website = 'https://davidmenendez.dev';
  static const email = 'hello@davidmenendez.dev';
  static const source = 'https://github.com/davidmenendez9901/rafaga';
  static const issues = 'https://github.com/davidmenendez9901/rafaga/issues';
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
    final scheme = Theme.of(context).colorScheme;
    Future<void> go(String link) async {
      final ok = await open(Uri.parse(link)).catchError((_) => false);
      if (!ok && context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(l.linkFailed)));
      }
    }

    return Scaffold(
      appBar: AppBar(title: Text(l.about)),
      body: SideInsets(
        child: ListView(
          padding: const EdgeInsets.symmetric(vertical: 16),
          children: [
            Center(
              child: ClipRRect(
                borderRadius: BorderRadius.circular(18),
                child: Image.asset(
                  'assets/icon.png',
                  width: 72,
                  height: 72,
                  semanticLabel: 'Ráfaga',
                ),
              ),
            ),
            const SizedBox(height: 12),
            Center(
              child: Text(
                'Ráfaga',
                style: Theme.of(context).textTheme.headlineSmall,
              ),
            ),
            FutureBuilder<String>(
              future: version(),
              builder: (context, snap) => Center(
                child: Text(
                  snap.hasData ? l.versionLabel(snap.data!) : ' ',
                  style: TextStyle(color: scheme.onSurfaceVariant),
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 4, 24, 16),
              child: Text(
                l.aboutTagline,
                textAlign: TextAlign.center,
                style: TextStyle(color: scheme.onSurfaceVariant),
              ),
            ),
            _Header(l.developer),
            const ListTile(
              leading: Icon(Icons.person_outline),
              title: Text('David Menendez'),
            ),
            ListTile(
              leading: const Icon(Icons.code),
              title: const Text('GitHub'),
              subtitle: const Text('github.com/davidmenendez9901'),
              onTap: () => go(AboutLinks.github),
            ),
            ListTile(
              leading: const Icon(Icons.public),
              title: Text(l.website),
              subtitle: const Text('davidmenendez.dev'),
              onTap: () => go(AboutLinks.website),
            ),
            ListTile(
              leading: const Icon(Icons.mail_outline),
              title: Text(l.contact),
              subtitle: const Text(AboutLinks.email),
              onTap: () => go('mailto:${AboutLinks.email}'),
            ),
            _Header('Ráfaga'),
            if (updater() case final u?) UpdateTile(updater: u, open: open),
            ListTile(
              leading: const Icon(Icons.source_outlined),
              title: Text(l.sourceCode),
              onTap: () => go(AboutLinks.source),
            ),
            ListTile(
              leading: const Icon(Icons.bug_report_outlined),
              title: Text(l.reportProblem),
              onTap: () => go(AboutLinks.issues),
            ),
            ListTile(
              leading: const Icon(Icons.description_outlined),
              title: Text(l.openSourceLicenses),
              onTap: () => showLicensePage(
                context: context,
                applicationName: 'Ráfaga',
                applicationLegalese: l.licenseNotice,
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 16, 24, 0),
              child: Text(
                l.licenseNotice,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Header extends StatelessWidget {
  const _Header(this.text);
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 16, 16, 4),
    child: Text(
      text,
      style: Theme.of(context).textTheme.labelLarge
          ?.copyWith(color: Theme.of(context).colorScheme.primary),
    ),
  );
}
