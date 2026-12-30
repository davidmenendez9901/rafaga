#!/usr/bin/env bash
# Builds the iOS app for TestFlight and the App Store (an .ipa signed for
# App Store Connect), and with --upload sends it to App Store Connect.
#
# Nothing about your Apple account lives in the repo:
# - The team ID goes in apps/mobile/ios/Flutter/Team.xcconfig (git-ignored;
#   copy Team.xcconfig.example). Never set the team in Xcode's Signing tab:
#   Xcode writes it into project.pbxproj, which is public.
# - Signing is automatic: Xcode (Settings › Accounts, signed in with your
#   Apple ID) creates the certificate and the App IDs dev.davidmenendez.rafaga
#   and dev.davidmenendez.rafaga.share, the App Group
#   group.dev.davidmenendez.rafaga and their profiles the first time.
# - --upload also needs the app created once in App Store Connect
#   (My Apps › + › New App, bundle ID dev.davidmenendez.rafaga).
#
# The version comes from `version:` in apps/mobile/pubspec.yaml (name+build);
# App Store Connect refuses a build number it has seen, so raise +N each time.
#
# Output: apps/mobile/build/ios/ipa/*.ipa
set -euo pipefail
cd "$(dirname "$0")/.."

die() { echo "error: $*" >&2; exit 1; }
upload=0
[[ "${1:-}" == "--upload" ]] && upload=1

TEAM_FILE=apps/mobile/ios/Flutter/Team.xcconfig
[[ -f "$TEAM_FILE" ]] || die "no team: copy ${TEAM_FILE}.example to $TEAM_FILE and set your team ID"
git check-ignore -q "$TEAM_FILE" || die "$TEAM_FILE is not git-ignored"
TEAM="$(sed -n 's/^ *DEVELOPMENT_TEAM *= *\([A-Z0-9]*\).*/\1/p' "$TEAM_FILE")"
[[ "$TEAM" =~ ^[A-Z0-9]{10}$ && "$TEAM" != ABCDE12345 ]] || die "set a real team ID in $TEAM_FILE"
if grep -q "DEVELOPMENT_TEAM" apps/mobile/ios/Runner.xcodeproj/project.pbxproj; then
  die "project.pbxproj names a team (set in Xcode's Signing tab?): remove it, keep it in $TEAM_FILE"
fi

VERSION="$(sed -n 's/^version: *\(.*\)$/\1/p' apps/mobile/pubspec.yaml)"
[[ -n "$VERSION" ]] || die "no version in apps/mobile/pubspec.yaml"
echo "==> Ráfaga for iOS $VERSION (team $TEAM)"

echo "==> Rust engine for iPhone"
./scripts/build-ios-rust.sh

OPTIONS="$(mktemp -t rafaga-export).plist"
trap 'rm -f "$OPTIONS"' EXIT
cat > "$OPTIONS" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>$([[ $upload == 1 ]] && echo upload || echo export)</string>
  <key>teamID</key><string>$TEAM</string>
  <key>signingStyle</key><string>automatic</string>
  <key>uploadSymbols</key><true/>
  <key>manageAppVersionAndBuildNumber</key><false/>
</dict>
</plist>
EOF

echo "==> Archive and export"
(cd apps/mobile && flutter build ipa --release --export-options-plist="$OPTIONS")

if [[ $upload == 1 ]]; then
  echo "Uploaded. In App Store Connect › TestFlight the build appears after processing (minutes);"
  echo "add it to the external group and submit it for Beta App Review (docs/store/app-store.md)."
else
  ls -1 apps/mobile/build/ios/ipa/*.ipa
  echo "Not uploaded. Run again with --upload, or drag the .ipa into Transporter."
fi
