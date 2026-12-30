import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_es.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegates.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        ...GlobalMaterialLocalizations.delegates,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('es'),
  ];

  /// No description provided for @appTitle.
  ///
  /// In en, this message translates to:
  /// **'Ráfaga'**
  String get appTitle;

  /// No description provided for @downloadsTitle.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get downloadsTitle;

  /// No description provided for @emptyList.
  ///
  /// In en, this message translates to:
  /// **'No downloads yet. Tap + to add a link.'**
  String get emptyList;

  /// No description provided for @add.
  ///
  /// In en, this message translates to:
  /// **'Add'**
  String get add;

  /// No description provided for @addTitle.
  ///
  /// In en, this message translates to:
  /// **'Add a download'**
  String get addTitle;

  /// No description provided for @linkLabel.
  ///
  /// In en, this message translates to:
  /// **'Link'**
  String get linkLabel;

  /// No description provided for @linkHint.
  ///
  /// In en, this message translates to:
  /// **'https://…'**
  String get linkHint;

  /// No description provided for @invalidLink.
  ///
  /// In en, this message translates to:
  /// **'Paste a single http or https link.'**
  String get invalidLink;

  /// No description provided for @cancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get cancel;

  /// No description provided for @pause.
  ///
  /// In en, this message translates to:
  /// **'Pause'**
  String get pause;

  /// No description provided for @resume.
  ///
  /// In en, this message translates to:
  /// **'Resume'**
  String get resume;

  /// No description provided for @remove.
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get remove;

  /// No description provided for @removeAndDelete.
  ///
  /// In en, this message translates to:
  /// **'Remove and delete file'**
  String get removeAndDelete;

  /// No description provided for @settings.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get settings;

  /// No description provided for @statusQueued.
  ///
  /// In en, this message translates to:
  /// **'Queued'**
  String get statusQueued;

  /// No description provided for @statusDownloading.
  ///
  /// In en, this message translates to:
  /// **'Downloading'**
  String get statusDownloading;

  /// No description provided for @statusPaused.
  ///
  /// In en, this message translates to:
  /// **'Paused'**
  String get statusPaused;

  /// No description provided for @statusCompleted.
  ///
  /// In en, this message translates to:
  /// **'Completed'**
  String get statusCompleted;

  /// No description provided for @statusFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get statusFailed;

  /// No description provided for @perSecond.
  ///
  /// In en, this message translates to:
  /// **'{speed}/s'**
  String perSecond(String speed);

  /// No description provided for @theme.
  ///
  /// In en, this message translates to:
  /// **'Theme'**
  String get theme;

  /// No description provided for @themeSystem.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get themeSystem;

  /// No description provided for @themeLight.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get themeLight;

  /// No description provided for @themeDark.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get themeDark;

  /// No description provided for @language.
  ///
  /// In en, this message translates to:
  /// **'Language'**
  String get language;

  /// No description provided for @languageSystem.
  ///
  /// In en, this message translates to:
  /// **'Phone language'**
  String get languageSystem;

  /// No description provided for @connections.
  ///
  /// In en, this message translates to:
  /// **'Connections per download'**
  String get connections;

  /// No description provided for @maxConcurrent.
  ///
  /// In en, this message translates to:
  /// **'Downloads at the same time'**
  String get maxConcurrent;

  /// No description provided for @navAll.
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get navAll;

  /// No description provided for @navActive.
  ///
  /// In en, this message translates to:
  /// **'Active'**
  String get navActive;

  /// No description provided for @navCompleted.
  ///
  /// In en, this message translates to:
  /// **'Completed'**
  String get navCompleted;

  /// No description provided for @navFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get navFailed;

  /// No description provided for @emptyFilter.
  ///
  /// In en, this message translates to:
  /// **'Nothing here.'**
  String get emptyFilter;

  /// No description provided for @addFailed.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t add it: {error}'**
  String addFailed(String error);

  /// No description provided for @wifiOnly.
  ///
  /// In en, this message translates to:
  /// **'Wi-Fi only'**
  String get wifiOnly;

  /// No description provided for @wifiOnlyHint.
  ///
  /// In en, this message translates to:
  /// **'Wait for Wi-Fi instead of using mobile data.'**
  String get wifiOnlyHint;

  /// No description provided for @chargingOnly.
  ///
  /// In en, this message translates to:
  /// **'Only while charging'**
  String get chargingOnly;

  /// No description provided for @chargingOnlyHint.
  ///
  /// In en, this message translates to:
  /// **'Wait until the phone is plugged in.'**
  String get chargingOnlyHint;

  /// No description provided for @noSharedLink.
  ///
  /// In en, this message translates to:
  /// **'No link found in what was shared.'**
  String get noSharedLink;

  /// No description provided for @about.
  ///
  /// In en, this message translates to:
  /// **'About Ráfaga'**
  String get about;

  /// No description provided for @aboutTagline.
  ///
  /// In en, this message translates to:
  /// **'A free and open-source download manager.'**
  String get aboutTagline;

  /// No description provided for @developer.
  ///
  /// In en, this message translates to:
  /// **'Developer'**
  String get developer;

  /// No description provided for @website.
  ///
  /// In en, this message translates to:
  /// **'Website'**
  String get website;

  /// No description provided for @contact.
  ///
  /// In en, this message translates to:
  /// **'Contact'**
  String get contact;

  /// No description provided for @sourceCode.
  ///
  /// In en, this message translates to:
  /// **'Source code'**
  String get sourceCode;

  /// No description provided for @reportProblem.
  ///
  /// In en, this message translates to:
  /// **'Report a problem'**
  String get reportProblem;

  /// No description provided for @openSourceLicenses.
  ///
  /// In en, this message translates to:
  /// **'Open source licenses'**
  String get openSourceLicenses;

  /// No description provided for @licenseNotice.
  ///
  /// In en, this message translates to:
  /// **'Free software under the GPL-3.0-or-later license.'**
  String get licenseNotice;

  /// No description provided for @linkFailed.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t open the link.'**
  String get linkFailed;

  /// No description provided for @versionLabel.
  ///
  /// In en, this message translates to:
  /// **'Version {version}'**
  String versionLabel(String version);

  /// No description provided for @summaryIdle.
  ///
  /// In en, this message translates to:
  /// **'Nothing downloading'**
  String get summaryIdle;

  /// No description provided for @summaryLine.
  ///
  /// In en, this message translates to:
  /// **'{active} downloading · {queued} queued · {connections} connections'**
  String summaryLine(int active, int queued, int connections);

  /// No description provided for @sectionAppearance.
  ///
  /// In en, this message translates to:
  /// **'Appearance'**
  String get sectionAppearance;

  /// No description provided for @sectionDownloads.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get sectionDownloads;

  /// No description provided for @sectionNetwork.
  ///
  /// In en, this message translates to:
  /// **'Network'**
  String get sectionNetwork;

  /// No description provided for @sectionInfo.
  ///
  /// In en, this message translates to:
  /// **'Information'**
  String get sectionInfo;

  /// No description provided for @detailsTitle.
  ///
  /// In en, this message translates to:
  /// **'Details'**
  String get detailsTitle;

  /// No description provided for @timeLeft.
  ///
  /// In en, this message translates to:
  /// **'{eta} left'**
  String timeLeft(String eta);

  /// No description provided for @connectionsLabel.
  ///
  /// In en, this message translates to:
  /// **'Connections'**
  String get connectionsLabel;

  /// No description provided for @segmentsSummary.
  ///
  /// In en, this message translates to:
  /// **'{count} parts'**
  String segmentsSummary(int count);

  /// No description provided for @downloadedLabel.
  ///
  /// In en, this message translates to:
  /// **'Downloaded'**
  String get downloadedLabel;

  /// No description provided for @serverLabel.
  ///
  /// In en, this message translates to:
  /// **'Server'**
  String get serverLabel;

  /// No description provided for @savedInLabel.
  ///
  /// In en, this message translates to:
  /// **'Saved in'**
  String get savedInLabel;

  /// No description provided for @savedInValue.
  ///
  /// In en, this message translates to:
  /// **'Download/Ráfaga'**
  String get savedInValue;

  /// No description provided for @copyLink.
  ///
  /// In en, this message translates to:
  /// **'Copy link'**
  String get copyLink;

  /// No description provided for @linkCopied.
  ///
  /// In en, this message translates to:
  /// **'Link copied'**
  String get linkCopied;

  /// No description provided for @batteryTitle.
  ///
  /// In en, this message translates to:
  /// **'Background downloads'**
  String get batteryTitle;

  /// No description provided for @batteryIntro.
  ///
  /// In en, this message translates to:
  /// **'Some phones stop apps in the background to save battery, which pauses downloads with the screen off. These steps keep Ráfaga running.'**
  String get batteryIntro;

  /// No description provided for @batteryExempt.
  ///
  /// In en, this message translates to:
  /// **'Android lets Ráfaga run in the background.'**
  String get batteryExempt;

  /// No description provided for @batteryNotExempt.
  ///
  /// In en, this message translates to:
  /// **'Android may pause Ráfaga to save battery.'**
  String get batteryNotExempt;

  /// No description provided for @batteryOpen.
  ///
  /// In en, this message translates to:
  /// **'Remove battery restriction'**
  String get batteryOpen;

  /// No description provided for @batteryAppInfo.
  ///
  /// In en, this message translates to:
  /// **'Open app info'**
  String get batteryAppInfo;

  /// No description provided for @batteryYourPhone.
  ///
  /// In en, this message translates to:
  /// **'Your phone'**
  String get batteryYourPhone;

  /// No description provided for @batteryMore.
  ///
  /// In en, this message translates to:
  /// **'More help for this brand'**
  String get batteryMore;

  /// No description provided for @batteryCantOpen.
  ///
  /// In en, this message translates to:
  /// **'This phone has no such screen. Look under Settings › Apps › Ráfaga.'**
  String get batteryCantOpen;

  /// No description provided for @brandXiaomi.
  ///
  /// In en, this message translates to:
  /// **'Xiaomi, Redmi and POCO'**
  String get brandXiaomi;

  /// No description provided for @brandSamsung.
  ///
  /// In en, this message translates to:
  /// **'Samsung'**
  String get brandSamsung;

  /// No description provided for @brandHuawei.
  ///
  /// In en, this message translates to:
  /// **'Huawei and Honor'**
  String get brandHuawei;

  /// No description provided for @brandOther.
  ///
  /// In en, this message translates to:
  /// **'Other phones'**
  String get brandOther;

  /// No description provided for @stepsXiaomi.
  ///
  /// In en, this message translates to:
  /// **'1. Open app info › Battery saver › No restrictions.\n2. Turn on Autostart.\n3. In recent apps, pull Ráfaga down to lock it.'**
  String get stepsXiaomi;

  /// No description provided for @stepsSamsung.
  ///
  /// In en, this message translates to:
  /// **'1. Open app info › Battery › Unrestricted.\n2. Settings › Battery › Background usage limits: make sure Ráfaga is not in Sleeping or Deep sleeping apps.'**
  String get stepsSamsung;

  /// No description provided for @stepsHuawei.
  ///
  /// In en, this message translates to:
  /// **'1. Settings › Battery › App launch › Ráfaga.\n2. Turn off Manage automatically.\n3. Turn on Auto-launch, Secondary launch and Run in background.'**
  String get stepsHuawei;

  /// No description provided for @stepsOther.
  ///
  /// In en, this message translates to:
  /// **'1. Open app info › Battery › Unrestricted.\n2. If your phone has a battery saver, add Ráfaga to its exceptions.'**
  String get stepsOther;

  /// No description provided for @notifications.
  ///
  /// In en, this message translates to:
  /// **'Notifications'**
  String get notifications;

  /// No description provided for @notificationsEmpty.
  ///
  /// In en, this message translates to:
  /// **'Nothing yet. Finished and failed downloads show up here.'**
  String get notificationsEmpty;

  /// No description provided for @clearAll.
  ///
  /// In en, this message translates to:
  /// **'Clear'**
  String get clearAll;

  /// No description provided for @retry.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get retry;

  /// No description provided for @noticeCompleted.
  ///
  /// In en, this message translates to:
  /// **'Download completed'**
  String get noticeCompleted;

  /// No description provided for @noticeFailed.
  ///
  /// In en, this message translates to:
  /// **'Download failed'**
  String get noticeFailed;

  /// No description provided for @noticeLinkExpired.
  ///
  /// In en, this message translates to:
  /// **'Link expired, needs a new link'**
  String get noticeLinkExpired;

  /// No description provided for @noticeFileChanged.
  ///
  /// In en, this message translates to:
  /// **'File changed on the server'**
  String get noticeFileChanged;

  /// No description provided for @noticeChecksumMismatch.
  ///
  /// In en, this message translates to:
  /// **'Checksum doesn\'t match'**
  String get noticeChecksumMismatch;

  /// No description provided for @noticeLowDiskSpace.
  ///
  /// In en, this message translates to:
  /// **'Low on storage (download paused)'**
  String get noticeLowDiskSpace;

  /// No description provided for @noticeWaiting.
  ///
  /// In en, this message translates to:
  /// **'Waiting for network…'**
  String get noticeWaiting;

  /// No description provided for @noticeRestored.
  ///
  /// In en, this message translates to:
  /// **'Network back, download resumed'**
  String get noticeRestored;

  /// No description provided for @noticeQueueFinished.
  ///
  /// In en, this message translates to:
  /// **'All downloads finished'**
  String get noticeQueueFinished;

  /// No description provided for @noticeDataCap.
  ///
  /// In en, this message translates to:
  /// **'Data cap reached'**
  String get noticeDataCap;

  /// No description provided for @noticeQueueSummary.
  ///
  /// In en, this message translates to:
  /// **'{completed} completed, {failed} failed'**
  String noticeQueueSummary(int completed, int failed);

  /// No description provided for @sharedFromApp.
  ///
  /// In en, this message translates to:
  /// **'Shared from another app'**
  String get sharedFromApp;

  /// No description provided for @kindDisk.
  ///
  /// In en, this message translates to:
  /// **'Disk image'**
  String get kindDisk;

  /// No description provided for @kindVideo.
  ///
  /// In en, this message translates to:
  /// **'Video'**
  String get kindVideo;

  /// No description provided for @kindAudio.
  ///
  /// In en, this message translates to:
  /// **'Audio'**
  String get kindAudio;

  /// No description provided for @kindArchive.
  ///
  /// In en, this message translates to:
  /// **'Archive'**
  String get kindArchive;

  /// No description provided for @kindImage.
  ///
  /// In en, this message translates to:
  /// **'Image'**
  String get kindImage;

  /// No description provided for @kindApp.
  ///
  /// In en, this message translates to:
  /// **'Android app'**
  String get kindApp;

  /// No description provided for @kindDocument.
  ///
  /// In en, this message translates to:
  /// **'Document'**
  String get kindDocument;

  /// No description provided for @kindOther.
  ///
  /// In en, this message translates to:
  /// **'File'**
  String get kindOther;

  /// No description provided for @download.
  ///
  /// In en, this message translates to:
  /// **'Download'**
  String get download;

  /// No description provided for @savedInValueIos.
  ///
  /// In en, this message translates to:
  /// **'On My iPhone › Ráfaga'**
  String get savedInValueIos;

  /// No description provided for @sectionBackup.
  ///
  /// In en, this message translates to:
  /// **'Backup'**
  String get sectionBackup;

  /// No description provided for @exportBackup.
  ///
  /// In en, this message translates to:
  /// **'Export settings and queue'**
  String get exportBackup;

  /// No description provided for @exportBackupHint.
  ///
  /// In en, this message translates to:
  /// **'Unfinished downloads and settings, without cookies'**
  String get exportBackupHint;

  /// No description provided for @importBackup.
  ///
  /// In en, this message translates to:
  /// **'Import settings and queue'**
  String get importBackup;

  /// No description provided for @importBackupHint.
  ///
  /// In en, this message translates to:
  /// **'From a file exported by Ráfaga'**
  String get importBackupHint;

  /// No description provided for @backupSaved.
  ///
  /// In en, this message translates to:
  /// **'Backup saved'**
  String get backupSaved;

  /// No description provided for @backupFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not save or read the file'**
  String get backupFailed;

  /// No description provided for @backupInvalid.
  ///
  /// In en, this message translates to:
  /// **'This file is not a Ráfaga backup'**
  String get backupInvalid;

  /// No description provided for @backupImported.
  ///
  /// In en, this message translates to:
  /// **'{added, plural, =1{1 download added} other{{added} downloads added}}, {skipped} already there'**
  String backupImported(int added, int skipped);

  /// No description provided for @checkUpdates.
  ///
  /// In en, this message translates to:
  /// **'Check for updates'**
  String get checkUpdates;

  /// No description provided for @checkingUpdates.
  ///
  /// In en, this message translates to:
  /// **'Checking…'**
  String get checkingUpdates;

  /// No description provided for @upToDate.
  ///
  /// In en, this message translates to:
  /// **'You have the latest version'**
  String get upToDate;

  /// No description provided for @updateCheckFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not reach GitHub'**
  String get updateCheckFailed;

  /// No description provided for @updateAvailableTitle.
  ///
  /// In en, this message translates to:
  /// **'Ráfaga {version} is available'**
  String updateAvailableTitle(String version);

  /// No description provided for @updateAvailableBody.
  ///
  /// In en, this message translates to:
  /// **'It downloads {size} and installs over this one. Your downloads and settings stay.'**
  String updateAvailableBody(String size);

  /// No description provided for @updateNotes.
  ///
  /// In en, this message translates to:
  /// **'What\'s new'**
  String get updateNotes;

  /// No description provided for @updateLater.
  ///
  /// In en, this message translates to:
  /// **'Later'**
  String get updateLater;

  /// No description provided for @updateInstall.
  ///
  /// In en, this message translates to:
  /// **'Update'**
  String get updateInstall;

  /// No description provided for @updateDownloading.
  ///
  /// In en, this message translates to:
  /// **'Downloading the update… {percent}%'**
  String updateDownloading(int percent);

  /// No description provided for @updateNeedsPermission.
  ///
  /// In en, this message translates to:
  /// **'Allow Ráfaga to install apps, then tap Update again'**
  String get updateNeedsPermission;

  /// No description provided for @updateInvalid.
  ///
  /// In en, this message translates to:
  /// **'The download is not a valid update; nothing was installed'**
  String get updateInvalid;

  /// No description provided for @updateDownloadFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not download the update'**
  String get updateDownloadFailed;

  /// No description provided for @welcomeTitle.
  ///
  /// In en, this message translates to:
  /// **'Ráfaga on iPhone'**
  String get welcomeTitle;

  /// No description provided for @welcomeIntro.
  ///
  /// In en, this message translates to:
  /// **'Almost everything works as on Android and on your computer. Here is what changes:'**
  String get welcomeIntro;

  /// No description provided for @welcomeSpeedTitle.
  ///
  /// In en, this message translates to:
  /// **'Full speed with the app open'**
  String get welcomeSpeedTitle;

  /// No description provided for @welcomeSpeedBody.
  ///
  /// In en, this message translates to:
  /// **'Up to 16 connections per file while Ráfaga is on screen.'**
  String get welcomeSpeedBody;

  /// No description provided for @welcomeAwayTitle.
  ///
  /// In en, this message translates to:
  /// **'When you leave, it goes on in the background'**
  String get welcomeAwayTitle;

  /// No description provided for @welcomeAwayBody.
  ///
  /// In en, this message translates to:
  /// **'iOS keeps downloading, more slowly and when the system decides. When you\'re back, Ráfaga goes on at full speed.'**
  String get welcomeAwayBody;

  /// No description provided for @welcomeTorrentsTitle.
  ///
  /// In en, this message translates to:
  /// **'No torrents'**
  String get welcomeTorrentsTitle;

  /// No description provided for @welcomeTorrentsBody.
  ///
  /// In en, this message translates to:
  /// **'Apple doesn\'t allow torrent apps on the App Store. You have them in Ráfaga for Android and for computers.'**
  String get welcomeTorrentsBody;

  /// No description provided for @welcomeFilesTitle.
  ///
  /// In en, this message translates to:
  /// **'Your files, in the Files app'**
  String get welcomeFilesTitle;

  /// No description provided for @welcomeFilesBody.
  ///
  /// In en, this message translates to:
  /// **'On My iPhone › Ráfaga, instead of a shared Downloads folder.'**
  String get welcomeFilesBody;

  /// No description provided for @welcomeStart.
  ///
  /// In en, this message translates to:
  /// **'Get started'**
  String get welcomeStart;

  /// No description provided for @welcomeAgainHint.
  ///
  /// In en, this message translates to:
  /// **'You can see this again in Settings.'**
  String get welcomeAgainHint;

  /// No description provided for @showInFiles.
  ///
  /// In en, this message translates to:
  /// **'Show in Files'**
  String get showInFiles;

  /// No description provided for @shareFile.
  ///
  /// In en, this message translates to:
  /// **'Share'**
  String get shareFile;

  /// No description provided for @filesCantOpen.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t open Files.'**
  String get filesCantOpen;

  /// No description provided for @shareCantOpen.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t share the file.'**
  String get shareCantOpen;

  /// No description provided for @sectionFiles.
  ///
  /// In en, this message translates to:
  /// **'Files'**
  String get sectionFiles;

  /// No description provided for @openFolderInFiles.
  ///
  /// In en, this message translates to:
  /// **'Open folder in Files'**
  String get openFolderInFiles;

  /// No description provided for @filesHint.
  ///
  /// In en, this message translates to:
  /// **'Your downloads are in Files › On My iPhone › Ráfaga.'**
  String get filesHint;

  /// No description provided for @welcomeSettingsTile.
  ///
  /// In en, this message translates to:
  /// **'What\'s different on iPhone'**
  String get welcomeSettingsTile;

  /// No description provided for @awayTitle.
  ///
  /// In en, this message translates to:
  /// **'Your downloads are waiting'**
  String get awayTitle;

  /// No description provided for @awayBody.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{{name} goes on when you open Ráfaga again.} other{{count} downloads go on when you open Ráfaga again.}}'**
  String awayBody(int count, String name);

  /// No description provided for @backBanner.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{While you were away, iOS paused {name}. It\'s going again.} other{While you were away, iOS paused {count} downloads. They\'re going again.}}'**
  String backBanner(int count, String name);

  /// No description provided for @backBannerWhy.
  ///
  /// In en, this message translates to:
  /// **'Why?'**
  String get backBannerWhy;

  /// No description provided for @closeNotice.
  ///
  /// In en, this message translates to:
  /// **'Close notice'**
  String get closeNotice;

  /// No description provided for @navCompletedShort.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get navCompletedShort;

  /// No description provided for @navFailedShort.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get navFailedShort;

  /// No description provided for @swipeHint.
  ///
  /// In en, this message translates to:
  /// **'Swipe a download to the left to pause or remove it.'**
  String get swipeHint;

  /// No description provided for @openFile.
  ///
  /// In en, this message translates to:
  /// **'Open'**
  String get openFile;

  /// No description provided for @stepLess.
  ///
  /// In en, this message translates to:
  /// **'Fewer'**
  String get stepLess;

  /// No description provided for @stepMore.
  ///
  /// In en, this message translates to:
  /// **'More'**
  String get stepMore;

  /// No description provided for @bgLeaveTitle.
  ///
  /// In en, this message translates to:
  /// **'Ráfaga keeps downloading'**
  String get bgLeaveTitle;

  /// No description provided for @bgLeaveBody.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{{name} goes on in the background, more slowly. Open Ráfaga for full speed.} other{{count} downloads go on in the background, more slowly. Open Ráfaga for full speed.}}'**
  String bgLeaveBody(int count, String name);

  /// No description provided for @bgDone.
  ///
  /// In en, this message translates to:
  /// **'{name} downloaded'**
  String bgDone(String name);

  /// No description provided for @bgFailed.
  ///
  /// In en, this message translates to:
  /// **'{name} couldn\'t finish'**
  String bgFailed(String name);

  /// No description provided for @bgOpen.
  ///
  /// In en, this message translates to:
  /// **'Open'**
  String get bgOpen;

  /// No description provided for @bgRetry.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get bgRetry;

  /// No description provided for @bgBackBanner.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{While you were away, iOS kept downloading {name} ({size}). It\'s back at full speed.} other{While you were away, iOS kept downloading {count} downloads ({size}). They\'re back at full speed.}}'**
  String bgBackBanner(int count, String name, String size);

  /// No description provided for @bgRowState.
  ///
  /// In en, this message translates to:
  /// **'Continues in the background'**
  String get bgRowState;

  /// No description provided for @bgSheetTitle.
  ///
  /// In en, this message translates to:
  /// **'Your downloads go on when you leave'**
  String get bgSheetTitle;

  /// No description provided for @bgSheetOpen.
  ///
  /// In en, this message translates to:
  /// **'With Ráfaga open, each file uses up to 16 connections: full speed.'**
  String get bgSheetOpen;

  /// No description provided for @bgSheetAway.
  ///
  /// In en, this message translates to:
  /// **'When you leave or lock your iPhone, iOS keeps downloading, more slowly and when the system decides.'**
  String get bgSheetAway;

  /// No description provided for @bgSheetBack.
  ///
  /// In en, this message translates to:
  /// **'When you\'re back, Ráfaga picks up where it was, at full speed again.'**
  String get bgSheetBack;

  /// No description provided for @bgSheetOk.
  ///
  /// In en, this message translates to:
  /// **'Got it'**
  String get bgSheetOk;

  /// No description provided for @sharedAdded.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Added from Share: {name}} other{{count} downloads added from Share}}'**
  String sharedAdded(int count, String name);

  /// No description provided for @sharedAddFailed.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t add {link}'**
  String sharedAddFailed(String link);

  /// No description provided for @versionFor.
  ///
  /// In en, this message translates to:
  /// **'Version {version} for {platform}'**
  String versionFor(String version, String platform);

  /// No description provided for @developerRole.
  ///
  /// In en, this message translates to:
  /// **'Creator and developer of Ráfaga'**
  String get developerRole;

  /// No description provided for @project.
  ///
  /// In en, this message translates to:
  /// **'Project'**
  String get project;

  /// No description provided for @privacy.
  ///
  /// In en, this message translates to:
  /// **'Privacy'**
  String get privacy;

  /// No description provided for @privacySummary.
  ///
  /// In en, this message translates to:
  /// **'No account, ads, analytics or telemetry. Your downloads, links and settings stay on your phone, and a download\'s cookies are erased when it completes. Ráfaga only connects to the sites you download from.'**
  String get privacySummary;

  /// No description provided for @privacyUpdates.
  ///
  /// In en, this message translates to:
  /// **'Checking for updates asks GitHub, without sending any identifier.'**
  String get privacyUpdates;

  /// No description provided for @privacyPolicy.
  ///
  /// In en, this message translates to:
  /// **'Full privacy policy'**
  String get privacyPolicy;

  /// No description provided for @madeWith.
  ///
  /// In en, this message translates to:
  /// **'Made with Rust and Flutter.'**
  String get madeWith;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en', 'es'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
    case 'es':
      return AppLocalizationsEs();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
