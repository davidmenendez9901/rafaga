import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rafaga/app/app.dart';
import 'package:rafaga/features/downloads/application/downloads_providers.dart';
import 'package:rafaga/features/downloads/data/away_notices.dart';
import 'package:rafaga/features/downloads/data/memory_downloads_repository.dart';
import 'package:rafaga/features/downloads/domain/download.dart';
import 'package:rafaga/features/settings/application/settings_controller.dart';
import 'package:rafaga/features/settings/domain/app_settings.dart';
import 'package:rafaga/features/downloads/presentation/download_details_page.dart';

class FakeAway implements AwayNotices {
  FakeAway({this.handedOff = const [], this.bytes = 0, this.action});

  /// What the "engine" hands off on leaving, and downloaded meanwhile.
  final List<String> handedOff;
  final int bytes;
  AwayAction? action;
  final calls = <String>[];
  AwayTexts? texts;

  @override
  Future<void> ask() async => calls.add('ask');

  @override
  Future<void> leaving(AwayTexts Function(List<String>) build) async {
    final t = texts = build(handedOff);
    calls.add('leaving: ${t.title} / ${t.body}');
  }

  @override
  Future<AwayReturn?> back({bool resume = true}) async {
    calls.add('back');
    return AwayReturn(ids: const [1], bytes: bytes);
  }

  @override
  Future<AwayAction?> takeAction() async {
    final a = action;
    action = null;
    return a;
  }

  @override
  Stream<void> get actions => const Stream.empty();
}

/// Links "shared" with the Share extension, taken once.
final inbox = <String>[];

extension on List<String> {
  List<String> splice() {
    final all = [...this];
    clear();
    return all;
  }
}

Future<void> pump(
  WidgetTester tester,
  FakeAway away,
  List<Download> items,
) async {
  tester.view.physicalSize = const Size(430, 932);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        downloadsRepositoryProvider.overrideWithValue(
          MemoryDownloadsRepository(items),
        ),
        sharedTextSourceProvider.overrideWithValue(() => const Stream.empty()),
        awayNoticesProvider.overrideWithValue(
          (p) => p == TargetPlatform.iOS ? away : null,
        ),
        sharedInboxProvider.overrideWithValue(
          (p) => p == TargetPlatform.iOS ? () async => inbox.splice() : null,
        ),
      ],
      child: const RafagaApp(),
    ),
  );
  await tester.pump(const Duration(milliseconds: 100));
}

Future<void> leaveAndComeBack(WidgetTester tester) async {
  final b = tester.binding;
  b.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
  b.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
  b.handleAppLifecycleStateChanged(AppLifecycleState.paused);
  b.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
  b.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
  b.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pump(const Duration(milliseconds: 100));
}

const _running = Download(
  id: 1,
  url: 'https://example.com/a.iso',
  fileName: 'a.iso',
  totalSize: 1000,
  downloaded: 100,
  status: DownloadStatus.downloading,
);

const _done = Download(
  id: 2,
  url: 'https://example.com/b.iso',
  fileName: 'b.iso',
  totalSize: 1000,
  downloaded: 1000,
  status: DownloadStatus.completed,
);

void main() {
  tearDown(() => debugDefaultTargetPlatformOverride = null);

  testWidgets('leaving with a download running: a notice, then a banner', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final away = FakeAway();
    await pump(tester, away, const [_running, _done]);
    await leaveAndComeBack(tester);
    expect(away.calls, [
      'leaving: Your downloads are waiting / '
          'a.iso goes on when you open Ráfaga again.',
      'back',
    ]);
    expect(
      find.text("While you were away, iOS paused a.iso. It's going again."),
      findsOne,
    );
    await tester.tap(find.byTooltip('Close notice'));
    await tester.pump();
    expect(find.textContaining('While you were away'), findsNothing);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('nothing running: no notice and no banner', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final away = FakeAway();
    await pump(tester, away, const [_done]);
    await leaveAndComeBack(tester);
    // Called anyway (iOS holds the app awake until then), with no notice.
    expect(away.calls, ['leaving: null / null', 'back']);
    expect(find.textContaining('While you were away'), findsNothing);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('handed to iOS: says it goes on, then what came back', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final away = FakeAway(handedOff: ['a.iso'], bytes: 5 * 1024 * 1024);
    await pump(tester, away, const [_running, _done]);
    await leaveAndComeBack(tester);
    expect(
      away.calls.first,
      'leaving: Ráfaga keeps downloading / a.iso goes on in the background, '
      'more slowly. Open Ráfaga for full speed.',
    );
    expect(away.texts!.done, '{name} downloaded');
    expect(away.texts!.retry, 'Retry');
    expect(
      find.textContaining('While you were away, iOS kept downloading a.iso ('),
      findsOne,
    );
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('a row iOS continues says so', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    await pump(tester, FakeAway(), [
      _running.copyWith(status: DownloadStatus.paused, background: true),
    ]);
    expect(find.text('Continues in the background'), findsOne);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('a tapped notification opens its download', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final away = FakeAway(action: const AwayAction(AwayActionKind.open, 2));
    await pump(tester, away, const [_running, _done]);
    for (var i = 0; i < 5; i++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(find.byType(DownloadDetailsPage), findsOne);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('Android keeps downloading: no banner', (tester) async {
    final away = FakeAway();
    await pump(tester, away, const [_running]);
    await leaveAndComeBack(tester);
    expect(away.calls, isEmpty);
    expect(find.textContaining('While you were away'), findsNothing);
  });

  testWidgets('the first download explains the background once', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    SettingsController.initial = const AppSettings(showBackgroundSheet: true);
    addTearDown(() => SettingsController.initial = const AppSettings());
    final away = FakeAway();
    await pump(tester, away, const [_running]);
    Future<void> openAndCloseAddSheet() async {
      await tester.tap(find.byTooltip('Add'));
      await tester.pump(const Duration(milliseconds: 400));
      expect(find.text('Add a download'), findsOne);
      tester.state<NavigatorState>(find.byType(Navigator).first).pop();
      for (var i = 0; i < 5; i++) {
        await tester.pump(const Duration(milliseconds: 200));
      }
    }

    await openAndCloseAddSheet();
    expect(find.text('Your downloads go on when you leave'), findsOne);
    expect(away.calls, isNot(contains('ask')));
    await tester.ensureVisible(find.text('Got it'));
    await tester.tap(find.text('Got it'));
    for (var i = 0; i < 4; i++) {
      await tester.pump(const Duration(milliseconds: 200));
    }
    expect(find.text('Your downloads go on when you leave'), findsNothing);
    expect(away.calls, contains('ask'));
    away.calls.clear();
    await openAndCloseAddSheet();
    expect(find.text('Your downloads go on when you leave'), findsNothing);
    expect(away.calls, ['ask']);
    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('links from the Share extension are added on opening', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    inbox.add('https://example.com/shared.iso');
    await pump(tester, FakeAway(), const [_done]);
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.text('Added from Share: shared.iso'), findsOne);
    final scope = ProviderScope.containerOf(
      tester.element(find.byType(Scaffold).first),
    );
    final list = await scope.read(downloadsRepositoryProvider).watch().first;
    expect(list.map((d) => d.fileName), contains('shared.iso'));
    debugDefaultTargetPlatformOverride = null;
  });
}
