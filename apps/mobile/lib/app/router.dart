import 'package:go_router/go_router.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../features/about/presentation/about_page.dart';
import '../features/downloads/presentation/download_details_page.dart';
import '../features/downloads/presentation/downloads_page.dart';
import '../features/notices/presentation/notices_page.dart';
import '../features/settings/presentation/battery_guide_page.dart';
import '../features/settings/application/settings_controller.dart';
import '../features/settings/presentation/settings_page.dart';
import '../features/welcome/presentation/welcome_page.dart';

part 'router.g.dart';

@riverpod
GoRouter router(Ref ref) {
  return GoRouter(
    // First launch on iPhone: what works differently there.
    redirect: (context, state) =>
        ref.read(settingsControllerProvider).showWelcome &&
            state.matchedLocation != '/welcome'
        ? '/welcome'
        : null,
    routes: [
      GoRoute(
        path: '/welcome',
        builder: (context, state) => WelcomePage(
          onDone: () {
            ref.read(settingsControllerProvider.notifier).welcomeDone();
            context.go('/');
          },
        ),
      ),
      GoRoute(
        path: '/',
        builder: (context, state) => const DownloadsPage(),
        routes: [
          GoRoute(
            path: 'notices',
            builder: (context, state) => const NoticesPage(),
          ),
          GoRoute(
            path: 'download/:id',
            builder: (context, state) => DownloadDetailsPage(
              id: int.tryParse(state.pathParameters['id'] ?? '') ?? -1,
            ),
          ),
          GoRoute(
            path: 'settings',
            builder: (context, state) => const SettingsPage(),
            routes: [
              GoRoute(
                path: 'battery',
                builder: (context, state) => const BatteryGuidePage(),
              ),
              GoRoute(
                path: 'about',
                builder: (context, state) => const AboutPage(),
              ),
              GoRoute(
                path: 'iphone',
                builder: (context, state) => WelcomePage(
                  firstRun: false,
                  onDone: () => context.pop(),
                ),
              ),
            ],
          ),
        ],
      ),
    ],
  );
}
