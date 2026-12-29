/// An Android release on GitHub that this app can update to.
///
/// Android releases are tagged `android-v<version>` and carry one `.apk`
/// asset; they are published as "not latest" so the desktop updater keeps
/// reading `releases/latest`.
class AppRelease {
  const AppRelease({
    required this.version,
    required this.apkUrl,
    required this.size,
    required this.pageUrl,
    this.sha256,
  });

  static const tagPrefix = 'android-v';

  static bool fromGithub(Uri url) =>
      url.scheme == 'https' && url.host == 'github.com';

  final Version version;
  final Uri apkUrl;
  final int size;

  /// The release page, for the notes.
  final Uri pageUrl;

  /// From GitHub's asset digest when it gives one; Android also refuses an
  /// update not signed with the installed app's key.
  final String? sha256;

  /// The newest Android release in a GitHub `releases` API response, or
  /// null. Drafts and pre-releases are skipped, and so is anything whose
  /// APK is not served from github.com over HTTPS ([trusted] replaces that
  /// rule only for a debug build's local test server).
  static AppRelease? newestIn(
    Object? json, {
    bool Function(Uri) trusted = fromGithub,
  }) {
    if (json is! List) return null;
    AppRelease? best;
    for (final r in json) {
      if (r is! Map || r['draft'] == true || r['prerelease'] == true) continue;
      final tag = r['tag_name'];
      if (tag is! String || !tag.startsWith(tagPrefix)) continue;
      final version = Version.tryParse(tag.substring(tagPrefix.length));
      if (version == null) continue;
      final assets = r['assets'];
      if (assets is! List) continue;
      for (final a in assets) {
        if (a is! Map) continue;
        final name = a['name'];
        final url = Uri.tryParse('${a['browser_download_url']}');
        final size = a['size'];
        if (name is! String || !name.endsWith('.apk') || size is! int) {
          continue;
        }
        if (url == null || !trusted(url)) continue;
        final digest = a['digest'];
        final release = AppRelease(
          version: version,
          apkUrl: url,
          size: size,
          pageUrl: Uri.tryParse('${r['html_url']}') ?? url,
          sha256: digest is String && digest.startsWith('sha256:')
              ? digest.substring(7).toLowerCase()
              : null,
        );
        if (best == null || release.version > best.version) best = release;
        break;
      }
    }
    return best;
  }
}

/// `major.minor.patch`, as in pubspec's `version:` (a `+build` is ignored).
class Version implements Comparable<Version> {
  const Version(this.major, this.minor, this.patch);

  final int major;
  final int minor;
  final int patch;

  static Version? tryParse(String text) {
    final m = RegExp(r'^(\d+)\.(\d+)\.(\d+)(?:\+\d+)?$').firstMatch(text);
    if (m == null) return null;
    return Version(int.parse(m[1]!), int.parse(m[2]!), int.parse(m[3]!));
  }

  @override
  int compareTo(Version o) => major != o.major
      ? major.compareTo(o.major)
      : minor != o.minor
      ? minor.compareTo(o.minor)
      : patch.compareTo(o.patch);

  bool operator >(Version o) => compareTo(o) > 0;

  @override
  bool operator ==(Object other) => other is Version && compareTo(other) == 0;

  @override
  int get hashCode => Object.hash(major, minor, patch);

  @override
  String toString() => '$major.$minor.$patch';
}
