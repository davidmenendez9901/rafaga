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
  String get aboutTagline => 'A free and open-source download manager.';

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

  @override
  String get batteryTitle => 'Background downloads';

  @override
  String get batteryIntro =>
      'Some phones stop apps in the background to save battery, which pauses downloads with the screen off. These steps keep Ráfaga running.';

  @override
  String get batteryExempt => 'Android lets Ráfaga run in the background.';

  @override
  String get batteryNotExempt => 'Android may pause Ráfaga to save battery.';

  @override
  String get batteryOpen => 'Remove battery restriction';

  @override
  String get batteryAppInfo => 'Open app info';

  @override
  String get batteryYourPhone => 'Your phone';

  @override
  String get batteryMore => 'More help for this brand';

  @override
  String get batteryCantOpen =>
      'This phone has no such screen. Look under Settings › Apps › Ráfaga.';

  @override
  String get brandXiaomi => 'Xiaomi, Redmi and POCO';

  @override
  String get brandSamsung => 'Samsung';

  @override
  String get brandHuawei => 'Huawei and Honor';

  @override
  String get brandOther => 'Other phones';

  @override
  String get stepsXiaomi =>
      '1. Open app info › Battery saver › No restrictions.\n2. Turn on Autostart.\n3. In recent apps, pull Ráfaga down to lock it.';

  @override
  String get stepsSamsung =>
      '1. Open app info › Battery › Unrestricted.\n2. Settings › Battery › Background usage limits: make sure Ráfaga is not in Sleeping or Deep sleeping apps.';

  @override
  String get stepsHuawei =>
      '1. Settings › Battery › App launch › Ráfaga.\n2. Turn off Manage automatically.\n3. Turn on Auto-launch, Secondary launch and Run in background.';

  @override
  String get stepsOther =>
      '1. Open app info › Battery › Unrestricted.\n2. If your phone has a battery saver, add Ráfaga to its exceptions.';

  @override
  String get notifications => 'Notifications';

  @override
  String get notificationsEmpty =>
      'Nothing yet. Finished and failed downloads show up here.';

  @override
  String get clearAll => 'Clear';

  @override
  String get retry => 'Retry';

  @override
  String get noticeCompleted => 'Download completed';

  @override
  String get noticeFailed => 'Download failed';

  @override
  String get noticeLinkExpired => 'Link expired, needs a new link';

  @override
  String get noticeFileChanged => 'File changed on the server';

  @override
  String get noticeChecksumMismatch => 'Checksum doesn\'t match';

  @override
  String get noticeLowDiskSpace => 'Low on storage (download paused)';

  @override
  String get noticeWaiting => 'Waiting for network…';

  @override
  String get noticeRestored => 'Network back, download resumed';

  @override
  String get noticeQueueFinished => 'All downloads finished';

  @override
  String get noticeDataCap => 'Data cap reached';

  @override
  String noticeQueueSummary(int completed, int failed) {
    return '$completed completed, $failed failed';
  }

  @override
  String get sharedFromApp => 'Shared from another app';

  @override
  String get kindDisk => 'Disk image';

  @override
  String get kindVideo => 'Video';

  @override
  String get kindAudio => 'Audio';

  @override
  String get kindArchive => 'Archive';

  @override
  String get kindImage => 'Image';

  @override
  String get kindApp => 'Android app';

  @override
  String get kindDocument => 'Document';

  @override
  String get kindOther => 'File';

  @override
  String get download => 'Download';

  @override
  String get savedInValueIos => 'On My iPhone › Ráfaga';

  @override
  String get sectionBackup => 'Backup';

  @override
  String get exportBackup => 'Export settings and queue';

  @override
  String get exportBackupHint =>
      'Unfinished downloads and settings, without cookies';

  @override
  String get importBackup => 'Import settings and queue';

  @override
  String get importBackupHint => 'From a file exported by Ráfaga';

  @override
  String get backupSaved => 'Backup saved';

  @override
  String get backupFailed => 'Could not save or read the file';

  @override
  String get backupInvalid => 'This file is not a Ráfaga backup';

  @override
  String backupImported(int added, int skipped) {
    String _temp0 = intl.Intl.pluralLogic(
      added,
      locale: localeName,
      other: '$added downloads added',
      one: '1 download added',
    );
    return '$_temp0, $skipped already there';
  }

  @override
  String get checkUpdates => 'Check for updates';

  @override
  String get checkingUpdates => 'Checking…';

  @override
  String get upToDate => 'You have the latest version';

  @override
  String get updateCheckFailed => 'Could not reach GitHub';

  @override
  String updateAvailableTitle(String version) {
    return 'Ráfaga $version is available';
  }

  @override
  String updateAvailableBody(String size) {
    return 'It downloads $size and installs over this one. Your downloads and settings stay.';
  }

  @override
  String get updateNotes => 'What\'s new';

  @override
  String get updateLater => 'Later';

  @override
  String get updateInstall => 'Update';

  @override
  String updateDownloading(int percent) {
    return 'Downloading the update… $percent%';
  }

  @override
  String get updateNeedsPermission =>
      'Allow Ráfaga to install apps, then tap Update again';

  @override
  String get updateInvalid =>
      'The download is not a valid update; nothing was installed';

  @override
  String get updateDownloadFailed => 'Could not download the update';

  @override
  String get welcomeTitle => 'Ráfaga on iPhone';

  @override
  String get welcomeIntro =>
      'Almost everything works as on Android and on your computer. Here is what changes:';

  @override
  String get welcomeSpeedTitle => 'Full speed with the app open';

  @override
  String get welcomeSpeedBody =>
      'Up to 16 connections per file while Ráfaga is on screen.';

  @override
  String get welcomeAwayTitle => 'When you leave, it goes on in the background';

  @override
  String get welcomeAwayBody =>
      'iOS keeps downloading, more slowly and when the system decides. When you\'re back, Ráfaga goes on at full speed.';

  @override
  String get welcomeTorrentsTitle => 'No torrents';

  @override
  String get welcomeTorrentsBody =>
      'Apple doesn\'t allow torrent apps on the App Store. You have them in Ráfaga for Android and for computers.';

  @override
  String get welcomeFilesTitle => 'Your files, in the Files app';

  @override
  String get welcomeFilesBody =>
      'On My iPhone › Ráfaga, instead of a shared Downloads folder.';

  @override
  String get welcomeStart => 'Get started';

  @override
  String get welcomeAgainHint => 'You can see this again in Settings.';

  @override
  String get showInFiles => 'Show in Files';

  @override
  String get shareFile => 'Share';

  @override
  String get filesCantOpen => 'Couldn\'t open Files.';

  @override
  String get shareCantOpen => 'Couldn\'t share the file.';

  @override
  String get sectionFiles => 'Files';

  @override
  String get openFolderInFiles => 'Open folder in Files';

  @override
  String get filesHint =>
      'Your downloads are in Files › On My iPhone › Ráfaga.';

  @override
  String get welcomeSettingsTile => 'What\'s different on iPhone';

  @override
  String get awayTitle => 'Your downloads are waiting';

  @override
  String awayBody(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count downloads go on when you open Ráfaga again.',
      one: '$name goes on when you open Ráfaga again.',
    );
    return '$_temp0';
  }

  @override
  String backBanner(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'While you were away, iOS paused $count downloads. They\'re going again.',
      one: 'While you were away, iOS paused $name. It\'s going again.',
    );
    return '$_temp0';
  }

  @override
  String get backBannerWhy => 'Why?';

  @override
  String get closeNotice => 'Close notice';

  @override
  String get navCompletedShort => 'Done';

  @override
  String get navFailedShort => 'Failed';

  @override
  String get swipeHint => 'Swipe a download to the left to pause or remove it.';

  @override
  String get openFile => 'Open';

  @override
  String get stepLess => 'Fewer';

  @override
  String get stepMore => 'More';

  @override
  String get bgLeaveTitle => 'Ráfaga keeps downloading';

  @override
  String bgLeaveBody(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count downloads go on in the background, more slowly. Open Ráfaga for full speed.',
      one:
          '$name goes on in the background, more slowly. Open Ráfaga for full speed.',
    );
    return '$_temp0';
  }

  @override
  String bgDone(String name) {
    return '$name downloaded';
  }

  @override
  String bgFailed(String name) {
    return '$name couldn\'t finish';
  }

  @override
  String get bgOpen => 'Open';

  @override
  String get bgRetry => 'Retry';

  @override
  String bgBackBanner(int count, String name, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'While you were away, iOS kept downloading $count downloads ($size). They\'re back at full speed.',
      one:
          'While you were away, iOS kept downloading $name ($size). It\'s back at full speed.',
    );
    return '$_temp0';
  }

  @override
  String get bgRowState => 'Continues in the background';

  @override
  String get bgSheetTitle => 'Your downloads go on when you leave';

  @override
  String get bgSheetOpen =>
      'With Ráfaga open, each file uses up to 16 connections: full speed.';

  @override
  String get bgSheetAway =>
      'When you leave or lock your iPhone, iOS keeps downloading, more slowly and when the system decides.';

  @override
  String get bgSheetBack =>
      'When you\'re back, Ráfaga picks up where it was, at full speed again.';

  @override
  String get bgSheetOk => 'Got it';

  @override
  String sharedAdded(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count downloads added from Share',
      one: 'Added from Share: $name',
    );
    return '$_temp0';
  }

  @override
  String sharedAddFailed(String link) {
    return 'Couldn\'t add $link';
  }

  @override
  String versionFor(String version, String platform) {
    return 'Version $version for $platform';
  }

  @override
  String get developerRole => 'Creator and developer of Ráfaga';

  @override
  String get project => 'Project';

  @override
  String get privacy => 'Privacy';

  @override
  String get privacySummary =>
      'No account, ads, analytics or telemetry. Your downloads, links and settings stay on your phone, and a download\'s cookies are erased when it completes. Ráfaga only connects to the sites you download from.';

  @override
  String get privacyUpdates =>
      'Checking for updates asks GitHub, without sending any identifier.';

  @override
  String get privacyPolicy => 'Full privacy policy';

  @override
  String get madeWith => 'Made with Rust and Flutter.';
}
