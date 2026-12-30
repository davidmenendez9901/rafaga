#!/bin/sh
# Runs locally the same checks as .github/workflows/ci.yml (minus the Windows and Linux runs).
set -eu
cd "$(dirname "$0")/.."

echo "==> fmt";           cargo fmt --all --check
echo "==> clippy";        cargo clippy --workspace --all-targets -- -D warnings
echo "==> clippy (all)";  cargo clippy --workspace --all-targets --all-features -- -D warnings
echo "==> clippy (desktop without self-update)"; cargo clippy -p rafaga-desktop --all-targets --no-default-features -- -D warnings
echo "==> test";          cargo test --workspace
echo "==> test (all)";    cargo test --workspace --all-features
# Windows is only checked in CI: SQLite and aws-lc (C code) cannot be cross-built for MSVC from macOS.
echo "==> cargo-deny";    cargo deny check
echo "==> gitleaks";      gitleaks git --redact --no-banner --config .gitleaks.toml
if command -v actionlint >/dev/null 2>&1; then echo "==> actionlint"; actionlint; fi
echo "==> site";          node scripts/build-privacy.mjs --check
echo "==> pnpm";          pnpm install --frozen-lockfile >/dev/null && pnpm -r run build >/dev/null && pnpm -r run test >/dev/null
if command -v flutter >/dev/null 2>&1; then
  echo "==> flutter (apps/mobile)"
  (cd apps/mobile && flutter pub get >/dev/null && flutter analyze --fatal-infos && flutter test >/dev/null)
fi
echo "All checks passed."
