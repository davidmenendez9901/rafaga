#!/bin/sh
# Runs locally the same checks as .github/workflows/ci.yml (minus the Windows job).
set -eu
cd "$(dirname "$0")/.."

echo "==> fmt";           cargo fmt --all --check
echo "==> clippy";        cargo clippy --workspace --all-targets -- -D warnings
echo "==> clippy (all)";  cargo clippy --workspace --all-targets --all-features -- -D warnings
echo "==> test";          cargo test --workspace
echo "==> test (all)";    cargo test --workspace --all-features
if rustup target list --installed | grep -q x86_64-pc-windows-msvc; then
  echo "==> windows check"; cargo check --workspace --all-targets --all-features --target x86_64-pc-windows-msvc
fi
echo "==> cargo-deny";    cargo deny check
echo "==> gitleaks";      gitleaks git --redact --no-banner --config .gitleaks.toml
if command -v actionlint >/dev/null 2>&1; then echo "==> actionlint"; actionlint; fi
echo "==> pnpm";          pnpm install --frozen-lockfile >/dev/null && pnpm -r run build >/dev/null && pnpm -r run test >/dev/null
echo "All checks passed."
