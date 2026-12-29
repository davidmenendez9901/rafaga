#!/usr/bin/env bash
# Builds the signed Android APK for GitHub Releases (flavor "github",
# dev.davidmenendez.rafaga.github, which updates itself from those releases).
#
# Nothing secret lives in the repo. The release key comes from a
# key.properties file outside git (apps/mobile/android/key.properties is
# git-ignored), or the one named by RAFAGA_ANDROID_KEY_PROPERTIES:
#   storeFile=/absolute/path/to/rafaga-release.jks   (keep it outside the repo)
#   storePassword=...
#   keyAlias=rafaga
#   keyPassword=...
# Every update must be signed with this same key: Android refuses an update
# signed with another one, so back the .jks and its passwords up.
#
# The version comes from `version:` in apps/mobile/pubspec.yaml; raise it
# (name and +build number) before each release.
#
# Output in apps/mobile/build/dist/:
#   rafaga-android-<version>.apk
#   SHA256SUMS
# It does not publish anything: it prints the `gh release` command to run.
set -euo pipefail
cd "$(dirname "$0")/.."

die() { echo "error: $*" >&2; exit 1; }
: "${ANDROID_HOME:=$HOME/Library/Android/sdk}"

KEYS="${RAFAGA_ANDROID_KEY_PROPERTIES:-apps/mobile/android/key.properties}"
[[ -f "$KEYS" ]] || die "no release key: create $KEYS (see the top of this script)"
export RAFAGA_ANDROID_KEY_PROPERTIES="$(cd "$(dirname "$KEYS")" && pwd)/$(basename "$KEYS")"
store="$(sed -n 's/^storeFile=//p' "$KEYS")"
[[ -f "$store" ]] || die "storeFile in $KEYS does not exist: $store"
case "$(cd "$(dirname "$store")" && pwd)/" in
  "$(pwd)"/*) git check-ignore -q "$store" || die "$store is inside the repo and not git-ignored" ;;
esac

VERSION="$(sed -n 's/^version: *\([0-9.]*\).*/\1/p' apps/mobile/pubspec.yaml)"
[[ -n "$VERSION" ]] || die "no version in apps/mobile/pubspec.yaml"
TAG="android-v$VERSION"
OUT=apps/mobile/build/dist
APK="$OUT/rafaga-android-$VERSION.apk"

echo "==> Rust core, release, all ABIs"
scripts/build-android-rust.sh

echo "==> APK $VERSION (github flavor, release)"
(cd apps/mobile && flutter build apk --release --flavor github)
BUILT=apps/mobile/build/app/outputs/flutter-apk/app-github-release.apk

BT="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
certs="$("$BT/apksigner" verify --print-certs "$BUILT")" || die "the APK signature does not verify"
grep -q "CN=Android Debug" <<<"$certs" && die "signed with the debug key; check $KEYS"
"$BT/aapt2" dump permissions "$BUILT" | grep -q REQUEST_INSTALL_PACKAGES ||
  die "the github APK lacks REQUEST_INSTALL_PACKAGES (self-update)"

rm -rf "$OUT" && mkdir -p "$OUT"
cp "$BUILT" "$APK"
(cd "$OUT" && shasum -a 256 "$(basename "$APK")" > SHA256SUMS)

echo
echo "Signed with:"
grep -E "certificate (DN|SHA-256)" <<<"$certs" | head -2
echo
echo "Built $APK"
cat "$OUT/SHA256SUMS"
echo
echo "To publish (not \"latest\", so the desktop updater keeps reading its own release):"
echo "  gh release create $TAG --latest=false --title \"Ráfaga for Android $VERSION\" \\"
echo "    --notes-file <notes.md> $APK $OUT/SHA256SUMS"
