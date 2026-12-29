import 'package:go_router/go_router.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../features/about/presentation/about_page.dart';
import '../features/downloads/presentation/download_details_page.dart';
import '../features/downloads/presentation/downloads_page.dart';
import '../features/notices/presentation/notices_page.dart';
import '../features/settings/presentation/battery_guide_page.dart';
import '../features/settings/presentation/settings_page.dart';

part 'router.g.dart';

@riverpod
GoRouter router(Ref ref) {
  return GoRouter(
    routes: [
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
            ],
          ),
        ],
      ),
    ],
  );
}
