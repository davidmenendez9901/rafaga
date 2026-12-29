#!/usr/bin/env bash
# Builds the Rust core (crate rafaga-mobile) as librafaga_mobile.so for the
# Android app, into apps/mobile/android/app/src/main/jniLibs (git-ignored).
#   scripts/build-android-rust.sh            release, all phone ABIs
#   scripts/build-android-rust.sh --debug    debug, arm64 only (emulator on Apple silicon)
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:=$HOME/Library/Android/sdk}"
# Same NDK as Flutter's Gradle plugin (flutter.ndkVersion).
: "${ANDROID_NDK_HOME:=$ANDROID_HOME/ndk/28.2.13676358}"
export ANDROID_HOME ANDROID_NDK_HOME
out=apps/mobile/android/app/src/main/jniLibs
rm -rf "$out"
if [[ "${1:-}" == "--debug" ]]; then
  cargo ndk -t arm64-v8a --platform 26 -o "$out" build -p rafaga-mobile
else
  cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --platform 26 -o "$out" build -p rafaga-mobile --release
fi
