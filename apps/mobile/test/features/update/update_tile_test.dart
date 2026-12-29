import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/features/about/presentation/about_page.dart';
import 'package:rafaga/features/update/application/updater.dart';
import 'package:rafaga/features/update/data/update_source.dart';
import 'package:rafaga/features/update/domain/release.dart';
import 'package:rafaga/l10n/app_localizations.dart';

final _release = AppRelease(
  version: const Version(0, 2, 0),
  apkUrl: Uri.parse('https://github.com/x/rafaga.apk'),
  size: 2 * 1024 * 1024,
  pageUrl: Uri.parse('https://github.com/x/releases/tag/android-v0.2.0'),
  sha256: 'abc',
);

class _Source implements UpdateSource {
  _Source(this.release, {this.fail = false, this.offline = false});
  final AppRelease? release;
  final bool fail;
  final bool offline;

  @override
  Future<AppRelease?> newest() async {
    if (offline) throw const UpdateCheckException();
    return release;
  }

  @override
  Future<String> download(AppRelease r, void Function(double) progress) async {
    if (fail) throw Exception('offline');
    progress(0.5);
    progress(1);
    return '/cache/updates/rafaga.apk';
  }
}

class _Installer implements UpdateInstaller {
  _Installer(this.result);
  final InstallResult result;
  final calls = <(String, String?)>[];

  @override
  Future<InstallResult> install(String path, {String? sha256}) async {
    calls.add((path, sha256));
    return result;
  }
}

Widget _page(Updater? updater, {List<Uri>? opened}) => MaterialApp(
  locale: const Locale('en'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: AboutPage(
    version: () async => '0.1.0',
    open: (u) async {
      opened?.add(u);
      return true;
    },
    updater: () => updater,
  ),
);

Updater _updater(_Source s, _Installer i, [String current = '0.1.0']) =>
    Updater(
      source: s,
      installer: i,
      currentVersion: () async => Version.tryParse(current),
    );

void main() {
  setUp(() {
    final view =
        TestWidgetsFlutterBinding.instance.platformDispatcher.views.first;
    view.physicalSize = const Size(800, 2000);
    view.devicePixelRatio = 1;
  });
  tearDown(
    () => TestWidgetsFlutterBinding.instance.platformDispatcher.views.first
        .reset(),
  );

  testWidgets('no row where the app does not update itself', (tester) async {
    await tester.pumpWidget(_page(null));
    expect(find.text('Check for updates'), findsNothing);
  });

  testWidgets('up to date and offline say so', (tester) async {
    await tester.pumpWidget(
      _page(
        _updater(_Source(_release), _Installer(InstallResult.started), '0.2.0'),
      ),
    );
    await tester.tap(find.text('Check for updates'));
    await tester.pumpAndSettle();
    expect(find.text('You have the latest version'), findsOneWidget);

    // No Android release published yet: nothing to install, not an error.
    await tester.pumpWidget(
      _page(_updater(_Source(null), _Installer(InstallResult.started))),
    );
    await tester.tap(find.text('Check for updates'));
    await tester.pumpAndSettle();
    expect(find.text('You have the latest version'), findsOneWidget);

    await tester.pumpWidget(
      _page(
        _updater(
          _Source(_release, offline: true),
          _Installer(InstallResult.started),
        ),
      ),
    );
    await tester.tap(find.text('Check for updates'));
    await tester.pumpAndSettle();
    expect(find.text('Could not reach GitHub'), findsOneWidget);
  });

  testWidgets('a newer release asks, downloads and installs with its hash', (
    tester,
  ) async {
    final installer = _Installer(InstallResult.started);
    await tester.pumpWidget(_page(_updater(_Source(_release), installer)));
    await tester.tap(find.text('Check for updates'));
    await tester.pumpAndSettle();
    expect(find.text('Ráfaga 0.2.0 is available'), findsOneWidget);
    expect(find.textContaining('2.0 MiB'), findsOneWidget);

    await tester.tap(find.text('Later'));
    await tester.pumpAndSettle();
    expect(installer.calls, isEmpty);

    await tester.tap(find.text('Check for updates'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Update'));
    await tester.pumpAndSettle();
    expect(installer.calls, [('/cache/updates/rafaga.apk', 'abc')]);
  });

  testWidgets('a bad file or a failed download installs nothing', (
    tester,
  ) async {
    await tester.pumpWidget(
      _page(_updater(_Source(_release), _Installer(InstallResult.mismatch))),
    );
    await tester.tap(find.text('Check for updates'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Update'));
    await tester.pumpAndSettle();
    expect(
      find.text('The download is not a valid update; nothing was installed'),
      findsOneWidget,
    );

    final installer = _Installer(InstallResult.started);
    await tester.pumpWidget(
      _page(_updater(_Source(_release, fail: true), installer)),
    );
    await tester.tap(find.text('Check for updates'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Update'));
    await tester.pumpAndSettle();
    expect(find.text('Could not download the update'), findsOneWidget);
    expect(installer.calls, isEmpty);
  });
}
