#!/usr/bin/env bash
# Builds, signs, notarizes and staples the macOS app and .dmg (arm64).
#
# Nothing secret lives in the repo. Credentials come from:
#   SIGNING_IDENTITY  "Developer ID Application: Name (TEAMID)". Default: the
#                     first such identity in the keychain.
#   Notarization, one of:
#     NOTARY_PROFILE  keychain profile made once with
#                     `xcrun notarytool store-credentials rafaga-notary ...`
#                     (default: rafaga-notary)
#     NOTARY_KEY_PATH + NOTARY_KEY_ID + NOTARY_ISSUER  App Store Connect API
#                     key (.p8), used in CI from GitHub secrets.
#   SKIP_NOTARIZE=1   sign only (for a quick local check).
#   Updates (optional; skipped when unset):
#     TAURI_SIGNING_PRIVATE_KEY (+ _PASSWORD)  updater signing key (minisign,
#                     from `pnpm tauri signer generate`). Never in the repo.
#     RELEASE_BASE_URL  where the release assets will be downloadable, e.g.
#                     https://github.com/<owner>/rafaga/releases/download/v1.0.0
#   Safari extension (built from apps/safari and embedded in the app):
#     APP_PROFILE, SAFARI_PROFILE  Developer ID provisioning profiles for
#                     app.rafaga.desktop and app.rafaga.desktop.safari with
#                     the App Groups capability. Without them the extension
#                     is embedded but cannot reach the app (docs/safari.md).
#     SKIP_SAFARI=1   do not build or embed the Safari extension.
#
# Output in target/release/bundle/dist/:
#   Rafaga_<version>_aarch64.dmg            installer
#   Rafaga_<version>_aarch64.app.tar.gz     update archive (+ .sig)
#   latest.json                             update manifest for the app
#   SHA256SUMS
set -euo pipefail
cd "$(dirname "$0")/.."

die() { echo "error: $*" >&2; exit 1; }
[[ "$(uname -s)" == Darwin ]] || die "macOS only"
[[ "$(uname -m)" == arm64 ]] || die "Stage A ships arm64 only (plan.md §6a)"

IDENTITY="${SIGNING_IDENTITY:-$(security find-identity -v -p codesigning |
  sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | head -1)}"
[[ -n "$IDENTITY" ]] || die "no 'Developer ID Application' identity in the keychain (see docs/IMPLEMENTATION_LOG.md, Waiting on the user)"

notary_args=()
if [[ "${SKIP_NOTARIZE:-0}" != 1 ]]; then
  if [[ -n "${NOTARY_KEY_PATH:-}" ]]; then
    [[ -n "${NOTARY_KEY_ID:-}" && -n "${NOTARY_ISSUER:-}" ]] || die "NOTARY_KEY_ID and NOTARY_ISSUER are required with NOTARY_KEY_PATH"
    notary_args=(--key "$NOTARY_KEY_PATH" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER")
  else
    notary_args=(--keychain-profile "${NOTARY_PROFILE:-rafaga-notary}")
  fi
fi

# The one desktop version: [workspace.package] in Cargo.toml (Tauri reads it too).
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
[[ -n "$VERSION" ]] || die "no version in [workspace.package] of Cargo.toml"
APP="target/release/bundle/macos/Ráfaga.app"
OUT="target/release/bundle/dist"
DMG="$OUT/Rafaga_${VERSION}_aarch64.dmg"
mkdir -p "$OUT"

echo "==> build and sign the app (hardened runtime) with: ${IDENTITY%% (*} (…)"
APPLE_SIGNING_IDENTITY="$IDENTITY" pnpm --dir apps/desktop app:build --bundles app

[[ -s "$APP/Contents/MacOS/rafaga-host" ]] || die "rafaga-host missing or placeholder in the bundle"

if [[ "${SKIP_SAFARI:-0}" != 1 ]]; then
  echo "==> Safari extension"
  pnpm --dir extension build >/dev/null
  # The Xcode project lists dist/safari's top-level entries one by one.
  expected="$(ls extension/dist/safari | sort)"
  listed="$(sed -n 's|.*"\.\./\.\./\.\./extension/dist/safari/\([^"]*\)".*|\1|p' \
    apps/safari/RafagaSafari.xcodeproj/project.xcproj | sort)"
  [[ "$expected" == "$listed" ]] || die "apps/safari project resources differ from extension/dist/safari:
$(diff <(echo "$listed") <(echo "$expected"))"
  SAFARI_BUILD="$PWD/target/safari"
  xcodebuild -quiet -project apps/safari/RafagaSafari.xcodeproj -target "Rafaga Safari" \
    -configuration Release ARCHS=arm64 CODE_SIGNING_ALLOWED=NO \
    MARKETING_VERSION="$VERSION" SYMROOT="$SAFARI_BUILD" build
  APPEX="$APP/Contents/PlugIns/Rafaga Safari.appex"
  rm -rf "$APP/Contents/PlugIns"
  mkdir -p "$APP/Contents/PlugIns"
  ditto "$SAFARI_BUILD/Release/Rafaga Safari.appex" "$APPEX"
  if [[ -n "${APP_PROFILE:-}" && -n "${SAFARI_PROFILE:-}" ]]; then
    cp "$APP_PROFILE" "$APP/Contents/embedded.provisionprofile"
    cp "$SAFARI_PROFILE" "$APPEX/Contents/embedded.provisionprofile"
  else
    echo "warning: APP_PROFILE/SAFARI_PROFILE not set: the Safari extension will not reach the app (docs/safari.md)" >&2
  fi
  # Inside out: the extension, then the app around it.
  codesign --force --sign "$IDENTITY" --options runtime --timestamp \
    --entitlements apps/safari/Extension/Extension.entitlements "$APPEX"
  codesign --force --sign "$IDENTITY" --options runtime --timestamp \
    --entitlements apps/desktop/src-tauri/Entitlements.plist "$APP"
fi
codesign --verify --deep --strict --verbose=2 "$APP"
grep -q "flags=.*runtime" <<<"$(codesign -dv "$APP" 2>&1)" || die "hardened runtime missing"

notarize() {
  echo "==> notarize $(basename "$1")"
  xcrun notarytool submit "$1" "${notary_args[@]}" --wait --timeout 30m |
    tee "$OUT/notary.log"
  grep -q "status: Accepted" "$OUT/notary.log" || die "notarization rejected; run: xcrun notarytool log <id> ${notary_args[*]}"
}

if [[ ${#notary_args[@]} -gt 0 ]]; then
  ZIP="$OUT/app.zip"
  ditto -c -k --keepParent "$APP" "$ZIP"
  notarize "$ZIP"
  rm -f "$ZIP"
  xcrun stapler staple "$APP"
fi

echo "==> dmg"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "Ráfaga" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
codesign --sign "$IDENTITY" --timestamp "$DMG"

if [[ ${#notary_args[@]} -gt 0 ]]; then
  notarize "$DMG"
  xcrun stapler staple "$DMG"
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
  spctl --assess --type execute --verbose=2 "$APP"
fi

shasum -a 256 "$DMG" | tee "$DMG.sha256"

if [[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
  [[ -n "${RELEASE_BASE_URL:-}" ]] || die "RELEASE_BASE_URL is required to write latest.json"
  echo "==> update archive and manifest"
  UPD_NAME="Rafaga_${VERSION}_aarch64.app.tar.gz"
  UPD="$OUT/$UPD_NAME"
  # The notarized, stapled app, so updates pass Gatekeeper too.
  COPYFILE_DISABLE=1 tar -czf "$UPD" -C "$(dirname "$APP")" "$(basename "$APP")"
  rm -f "$UPD.sig"
  pnpm --dir apps/desktop tauri signer sign "$PWD/$UPD" >/dev/null
  [[ -s "$UPD.sig" ]] || die "update signature was not written"
  # shellcheck disable=SC2016 # JavaScript template literal, not shell.
  SIG="$(cat "$UPD.sig")" URL="${RELEASE_BASE_URL%/}/$UPD_NAME" VERSION="$VERSION" \
    node -e '
      const { SIG, URL, VERSION } = process.env;
      const manifest = {
        version: VERSION,
        notes: `Ráfaga ${VERSION}`,
        pub_date: new Date().toISOString(),
        platforms: { "darwin-aarch64": { signature: SIG, url: URL } },
      };
      require("fs").writeFileSync(process.argv[1], JSON.stringify(manifest, null, 2) + "\n");
    ' "$OUT/latest.json"
fi

# The update archive exists only when TAURI_SIGNING_PRIVATE_KEY was set.
(cd "$OUT" && shopt -s nullglob && shasum -a 256 ./*.dmg ./*.tar.gz | sed 's| \./| |' > SHA256SUMS)
cat "$OUT/SHA256SUMS"
echo "OK: $DMG"
