// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get appTitle => 'Ráfaga';

  @override
  String get downloadsTitle => 'Downloads';

  @override
  String get emptyList => 'No downloads yet. Tap + to add a link.';

  @override
  String get add => 'Add';

  @override
  String get addTitle => 'Add a download';

  @override
  String get linkLabel => 'Link';

  @override
  String get linkHint => 'https://…';

  @override
  String get invalidLink => 'Paste a single http or https link.';

  @override
  String get cancel => 'Cancel';

  @override
  String get pause => 'Pause';

  @override
  String get resume => 'Resume';

  @override
  String get remove => 'Remove';

  @override
  String get removeAndDelete => 'Remove and delete file';

  @override
  String get settings => 'Settings';

  @override
  String get statusQueued => 'Queued';

  @override
  String get statusDownloading => 'Downloading';

  @override
  String get statusPaused => 'Paused';

  @override
  String get statusCompleted => 'Completed';

  @override
  String get statusFailed => 'Failed';

  @override
  String perSecond(String speed) {
    return '$speed/s';
  }

  @override
  String get theme => 'Theme';

  @override
  String get themeSystem => 'System';

  @override
  String get themeLight => 'Light';

  @override
  String get themeDark => 'Dark';

  @override
  String get language => 'Language';

  @override
  String get languageSystem => 'Phone language';

  @override
  String get connections => 'Connections per download';

  @override
  String get maxConcurrent => 'Downloads at the same time';

  @override
  String get navAll => 'All';

  @override
  String get navActive => 'Active';

  @override
  String get navCompleted => 'Completed';

  @override
  String get navFailed => 'Failed';

  @override
  String get emptyFilter => 'Nothing here.';

  @override
  String addFailed(String error) {
    return 'Couldn\'t add it: $error';
  }

  @override
  String get wifiOnly => 'Wi-Fi only';

  @override
  String get wifiOnlyHint => 'Wait for Wi-Fi instead of using mobile data.';

  @override
  String get chargingOnly => 'Only while charging';

  @override
  String get chargingOnlyHint => 'Wait until the phone is plugged in.';

  @override
  String get noSharedLink => 'No link found in what was shared.';

  @override
  String get about => 'About Ráfaga';

  @override
  String get aboutTagline => 'Fast downloads, free and open source.';

  @override
  String get developer => 'Developer';

  @override
  String get website => 'Website';

  @override
  String get contact => 'Contact';

  @override
  String get sourceCode => 'Source code';

  @override
  String get reportProblem => 'Report a problem';

  @override
  String get openSourceLicenses => 'Open source licenses';

  @override
  String get licenseNotice =>
      'Free software under the GPL-3.0-or-later license.';

  @override
  String get linkFailed => 'Couldn\'t open the link.';

  @override
  String versionLabel(String version) {
    return 'Version $version';
  }

  @override
  String get summaryIdle => 'Nothing downloading';

  @override
  String summaryLine(int active, int queued, int connections) {
    return '$active downloading · $queued queued · $connections connections';
  }

  @override
  String get sectionAppearance => 'Appearance';

  @override
  String get sectionDownloads => 'Downloads';

  @override
  String get sectionNetwork => 'Network';

  @override
  String get sectionInfo => 'Information';

  @override
  String get detailsTitle => 'Details';

  @override
  String timeLeft(String eta) {
    return '$eta left';
  }

  @override
  String get connectionsLabel => 'Connections';

  @override
  String segmentsSummary(int count) {
    return '$count parts';
  }

  @override
  String get downloadedLabel => 'Downloaded';

  @override
  String get serverLabel => 'Server';

  @override
  String get savedInLabel => 'Saved in';

  @override
  String get savedInValue => 'Download/Ráfaga';

  @override
  String get copyLink => 'Copy link';

  @override
  String get linkCopied => 'Link copied';
}
