// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'downloads_providers.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning
/// The engine behind the UI (the Rust core; tests override it with
/// `MemoryDownloadsRepository`). Kept alive: downloads go on while no screen
/// watches them.

@ProviderFor(downloadsRepository)
final downloadsRepositoryProvider = DownloadsRepositoryProvider._();

/// The engine behind the UI (the Rust core; tests override it with
/// `MemoryDownloadsRepository`). Kept alive: downloads go on while no screen
/// watches them.

final class DownloadsRepositoryProvider
    extends
        $FunctionalProvider<
          DownloadsRepository,
          DownloadsRepository,
          DownloadsRepository
        >
    with $Provider<DownloadsRepository> {
  /// The engine behind the UI (the Rust core; tests override it with
  /// `MemoryDownloadsRepository`). Kept alive: downloads go on while no screen
  /// watches them.
  DownloadsRepositoryProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'downloadsRepositoryProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$downloadsRepositoryHash();

  @$internal
  @override
  $ProviderElement<DownloadsRepository> $createElement(
    $ProviderPointer pointer,
  ) => $ProviderElement(pointer);

  @override
  DownloadsRepository create(Ref ref) {
    return downloadsRepository(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(DownloadsRepository value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<DownloadsRepository>(value),
    );
  }
}

String _$downloadsRepositoryHash() =>
    r'8339f97ac86d5fd74d91065fe958b8dd580ac4a8';

@ProviderFor(downloads)
final downloadsProvider = DownloadsProvider._();

final class DownloadsProvider
    extends
        $FunctionalProvider<
          AsyncValue<List<Download>>,
          List<Download>,
          Stream<List<Download>>
        >
    with $FutureModifier<List<Download>>, $StreamProvider<List<Download>> {
  DownloadsProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'downloadsProvider',
        isAutoDispose: true,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$downloadsHash();

  @$internal
  @override
  $StreamProviderElement<List<Download>> $createElement(
    $ProviderPointer pointer,
  ) => $StreamProviderElement(pointer);

  @override
  Stream<List<Download>> create(Ref ref) {
    return downloads(ref);
  }
}

String _$downloadsHash() => r'a10d6977a5aaf149e6fae65b1d1b66a187033d08';

/// Files and the share sheet for this platform (tests override it).

@ProviderFor(fileActions)
final fileActionsProvider = FileActionsProvider._();

/// Files and the share sheet for this platform (tests override it).

final class FileActionsProvider
    extends
        $FunctionalProvider<
          FileActions? Function(TargetPlatform),
          FileActions? Function(TargetPlatform),
          FileActions? Function(TargetPlatform)
        >
    with $Provider<FileActions? Function(TargetPlatform)> {
  /// Files and the share sheet for this platform (tests override it).
  FileActionsProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'fileActionsProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$fileActionsHash();

  @$internal
  @override
  $ProviderElement<FileActions? Function(TargetPlatform)> $createElement(
    $ProviderPointer pointer,
  ) => $ProviderElement(pointer);

  @override
  FileActions? Function(TargetPlatform) create(Ref ref) {
    return fileActions(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(FileActions? Function(TargetPlatform) value) {
    return $ProviderOverride(
      origin: this,
      providerOverride:
          $SyncValueProvider<FileActions? Function(TargetPlatform)>(value),
    );
  }
}

String _$fileActionsHash() => r'04789398935e8c604f7a07cd601ab9b36c476918';

/// The notice for leaving with downloads running (tests override it).

@ProviderFor(awayNotices)
final awayNoticesProvider = AwayNoticesProvider._();

/// The notice for leaving with downloads running (tests override it).

final class AwayNoticesProvider
    extends
        $FunctionalProvider<
          AwayNotices? Function(TargetPlatform),
          AwayNotices? Function(TargetPlatform),
          AwayNotices? Function(TargetPlatform)
        >
    with $Provider<AwayNotices? Function(TargetPlatform)> {
  /// The notice for leaving with downloads running (tests override it).
  AwayNoticesProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'awayNoticesProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$awayNoticesHash();

  @$internal
  @override
  $ProviderElement<AwayNotices? Function(TargetPlatform)> $createElement(
    $ProviderPointer pointer,
  ) => $ProviderElement(pointer);

  @override
  AwayNotices? Function(TargetPlatform) create(Ref ref) {
    return awayNotices(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(AwayNotices? Function(TargetPlatform) value) {
    return $ProviderOverride(
      origin: this,
      providerOverride:
          $SyncValueProvider<AwayNotices? Function(TargetPlatform)>(value),
    );
  }
}

String _$awayNoticesHash() => r'b585d2aa4e975725bfaab1027dba3714dc4dad83';

/// Text shared from other apps, for the add sheet (tests override it).

@ProviderFor(sharedTextSource)
final sharedTextSourceProvider = SharedTextSourceProvider._();

/// Text shared from other apps, for the add sheet (tests override it).

final class SharedTextSourceProvider
    extends
        $FunctionalProvider<
          Stream<String> Function(),
          Stream<String> Function(),
          Stream<String> Function()
        >
    with $Provider<Stream<String> Function()> {
  /// Text shared from other apps, for the add sheet (tests override it).
  SharedTextSourceProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'sharedTextSourceProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$sharedTextSourceHash();

  @$internal
  @override
  $ProviderElement<Stream<String> Function()> $createElement(
    $ProviderPointer pointer,
  ) => $ProviderElement(pointer);

  @override
  Stream<String> Function() create(Ref ref) {
    return sharedTextSource(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(Stream<String> Function() value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<Stream<String> Function()>(value),
    );
  }
}

String _$sharedTextSourceHash() => r'ebc8d62986816e3da3dae8396fc5919f676b5a01';

/// iOS: links from the Share extension (tests override it).

@ProviderFor(sharedInbox)
final sharedInboxProvider = SharedInboxProvider._();

/// iOS: links from the Share extension (tests override it).

final class SharedInboxProvider
    extends
        $FunctionalProvider<
          Future<List<String>> Function()? Function(TargetPlatform),
          Future<List<String>> Function()? Function(TargetPlatform),
          Future<List<String>> Function()? Function(TargetPlatform)
        >
    with $Provider<Future<List<String>> Function()? Function(TargetPlatform)> {
  /// iOS: links from the Share extension (tests override it).
  SharedInboxProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'sharedInboxProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$sharedInboxHash();

  @$internal
  @override
  $ProviderElement<Future<List<String>> Function()? Function(TargetPlatform)>
  $createElement($ProviderPointer pointer) => $ProviderElement(pointer);

  @override
  Future<List<String>> Function()? Function(TargetPlatform) create(Ref ref) {
    return sharedInbox(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(
    Future<List<String>> Function()? Function(TargetPlatform) value,
  ) {
    return $ProviderOverride(
      origin: this,
      providerOverride:
          $SyncValueProvider<
            Future<List<String>> Function()? Function(TargetPlatform)
          >(value),
    );
  }
}

String _$sharedInboxHash() => r'68a92f1658527ecb20b14c5f5dc62dd50081a039';

/// The notification center's history and whether any of it is new since
/// the user last looked. Refreshed whenever the list changes, which is when
/// the engine records a notice.

@ProviderFor(notices)
final noticesProvider = NoticesProvider._();

/// The notification center's history and whether any of it is new since
/// the user last looked. Refreshed whenever the list changes, which is when
/// the engine records a notice.

final class NoticesProvider
    extends
        $FunctionalProvider<
          AsyncValue<({List<Notice> notices, bool unread})>,
          ({List<Notice> notices, bool unread}),
          FutureOr<({List<Notice> notices, bool unread})>
        >
    with
        $FutureModifier<({List<Notice> notices, bool unread})>,
        $FutureProvider<({List<Notice> notices, bool unread})> {
  /// The notification center's history and whether any of it is new since
  /// the user last looked. Refreshed whenever the list changes, which is when
  /// the engine records a notice.
  NoticesProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'noticesProvider',
        isAutoDispose: true,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$noticesHash();

  @$internal
  @override
  $FutureProviderElement<({List<Notice> notices, bool unread})> $createElement(
    $ProviderPointer pointer,
  ) => $FutureProviderElement(pointer);

  @override
  FutureOr<({List<Notice> notices, bool unread})> create(Ref ref) {
    return notices(ref);
  }
}

String _$noticesHash() => r'83d8744824ecc0ae9cfaba37d1d62f2b232eb20e';
