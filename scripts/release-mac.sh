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

VERSION="$(sed -n 's/^  "version": "\(.*\)",/\1/p' apps/desktop/src-tauri/tauri.conf.json)"
APP="target/release/bundle/macos/Ráfaga.app"
OUT="target/release/bundle/dist"
DMG="$OUT/Rafaga_${VERSION}_aarch64.dmg"
mkdir -p "$OUT"

echo "==> build and sign the app (hardened runtime) with: ${IDENTITY%% (*} (…)"
APPLE_SIGNING_IDENTITY="$IDENTITY" pnpm --dir apps/desktop tauri build --bundles app

[[ -s "$APP/Contents/MacOS/rafaga-host" ]] || die "rafaga-host missing or placeholder in the bundle"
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
