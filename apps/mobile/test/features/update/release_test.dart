import 'package:flutter_test/flutter_test.dart';
import 'package:rafaga/features/update/domain/release.dart';

Map<String, Object?> _release(
  String tag, {
  bool draft = false,
  bool prerelease = false,
  String asset = 'rafaga-android.apk',
  String host = 'github.com',
}) => {
  'tag_name': tag,
  'draft': draft,
  'prerelease': prerelease,
  'html_url': 'https://github.com/davidmenendez9901/rafaga/releases/tag/$tag',
  'assets': [
    {
      'name': asset,
      'size': 1000,
      'browser_download_url': 'https://$host/x/$tag/$asset',
      'digest': 'sha256:ABCDEF',
    },
  ],
};

void main() {
  test('versions compare by number, not text', () {
    expect(Version.tryParse('0.10.0')! > Version.tryParse('0.9.9')!, isTrue);
    expect(Version.tryParse('1.0.0+7'), Version(1, 0, 0));
    expect(Version.tryParse('v1.0'), isNull);
  });

  test('the newest Android release with an APK on github.com wins', () {
    final r = AppRelease.newestIn([
      _release('v1.2.0'), // desktop
      _release('android-v0.3.0', draft: true),
      _release('android-v0.4.0', prerelease: true),
      _release('android-v0.5.0', host: 'evil.example'),
      _release('android-v0.2.0', asset: 'notes.txt'),
      _release('android-v0.2.1'),
      _release('android-v0.1.0'),
    ])!;
    expect(r.version, Version(0, 2, 1));
    expect(r.sha256, 'abcdef');
    expect(r.apkUrl.host, 'github.com');
  });

  test('nothing usable is null', () {
    expect(AppRelease.newestIn({'message': 'rate limited'}), isNull);
    expect(AppRelease.newestIn([_release('v1.0.0')]), isNull);
  });
}
