#!/usr/bin/env bash
# Builds the Rust core (crate rafaga-mobile) as a static library for the iOS
# app, into apps/mobile/ios/rust/ (git-ignored). The Runner links it with
# -force_load (ios/Flutter/*.xcconfig) and Dart opens it from the process.
#   scripts/build-ios-rust.sh          device + simulators
#   scripts/build-ios-rust.sh --sim    Apple-silicon simulator only
# Always optimised: unoptimised TLS and hashing downloaded at well under
# 1 MB/s in the simulator.
set -euo pipefail
cd "$(dirname "$0")/.."
out=apps/mobile/ios/rust
lib=librafaga_mobile.a
build() {
  # Only iOS needs a static library: build it here instead of adding
  # "staticlib" to every platform's crate-type.
  cargo rustc -p rafaga-mobile --lib --crate-type staticlib --release --target "$1"
}
mkdir -p "$out/sim" "$out/device"
build aarch64-apple-ios-sim
if [[ "${1:-}" == "--sim" ]]; then
  cp "target/aarch64-apple-ios-sim/release/$lib" "$out/sim/$lib"
else
  build x86_64-apple-ios
  build aarch64-apple-ios
  lipo -create -output "$out/sim/$lib" \
    "target/aarch64-apple-ios-sim/release/$lib" "target/x86_64-apple-ios/release/$lib"
  cp "target/aarch64-apple-ios/release/$lib" "$out/device/$lib"
fi
echo "Built into $out"
