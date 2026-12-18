# Ráfaga for Android

Flutter app (Riverpod 3 with codegen, go_router, Freezed), feature-first:
`lib/features/<feature>/{domain,data,application,presentation}`.

Flavors: `github` (`dev.davidmenendez.rafaga.github`, APK on GitHub
Releases) and `play` (`dev.davidmenendez.rafaga`, Google Play).

```sh
flutter pub get
dart run build_runner build      # after changing @riverpod / @freezed code
flutter analyze && flutter test
flutter run --flavor github
```

The download engine is the Rust core (`crates/rafaga-core`), reached through
flutter_rust_bridge. Until the bridge is built for Android the app uses an
in-memory repository (`MemoryDownloadsRepository`) that transfers nothing.
