#!/usr/bin/env bash
set -euo pipefail
: "${ANDROID_HOME:?}" "${JAVA_HOME_21_X64:?}" "${GITHUB_ENV:?}"
export JAVA_HOME="$JAVA_HOME_21_X64"
printf 'JAVA_HOME=%s\n' "$JAVA_HOME" >> "$GITHUB_ENV"
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" \
  'platforms;android-36' 'build-tools;36.0.0' 'ndk;28.2.13676358' 'platform-tools'
rustup show active-toolchain
cargo install cargo-ndk --version 4.1.2 --locked
pwsh -NoProfile -File scripts/Doctor.ps1
