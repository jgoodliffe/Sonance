#!/usr/bin/env bash
# Builds the Rust core and the SwiftUI app, and assembles build/Sonance.app.
#
#   ./build.sh               build for this Mac (ad-hoc signed, for local use)
#   ./build.sh --universal   one app for Apple silicon and Intel
#
# Set SONANCE_SIGN_IDENTITY to a "Developer ID Application: …" identity to
# sign for distribution (hardened runtime, secure timestamp). Releases then go
# through tools/release-mac.sh, which also notarizes and makes the DMG.
set -euo pipefail
cd "$(dirname "$0")"

UNIVERSAL=0
for arg in "$@"; do
  case "$arg" in
    --universal) UNIVERSAL=1 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done
IDENTITY="${SONANCE_SIGN_IDENTITY:--}"

echo "==> Rust core"
cp core/include/sonance.h app/Sources/CSonance/sonance.h
SWIFT_ARCHS=()
if [ "$UNIVERSAL" = 1 ]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
  (cd core && cargo build --release --target aarch64-apple-darwin && cargo build --release --target x86_64-apple-darwin)
  mkdir -p core/target/universal
  lipo -create core/target/aarch64-apple-darwin/release/libsonance_core.a \
               core/target/x86_64-apple-darwin/release/libsonance_core.a \
       -output core/target/universal/libsonance_core.a
  SWIFT_ARCHS=(--arch arm64 --arch x86_64)
else
  (cd core && cargo build --release)
  mkdir -p core/target/universal
  cp core/target/release/libsonance_core.a core/target/universal/libsonance_core.a
fi
# Link from a folder holding only the static library, so the app never
# picks up libsonance_core.dylib and stays self-contained.
export SONANCE_RUST_LIB="$PWD/core/target/universal"

echo "==> SwiftUI app"
# Set only for the Swift build: with Rust 1.96 + Xcode 27, proc-macro dylibs
# linked with a 14.0 deployment target fail to load in rustc (E0463).
export MACOSX_DEPLOYMENT_TARGET=14.0
(cd app && swift build -c release ${SWIFT_ARCHS[@]+"${SWIFT_ARCHS[@]}"})
BIN="$(cd app && swift build -c release ${SWIFT_ARCHS[@]+"${SWIFT_ARCHS[@]}"} --show-bin-path)/Sonance"

echo "==> Bundle"
APP=build/Sonance.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/Sonance"
cp app/Resources/Info.plist "$APP/Contents/Info.plist"
cp app/Resources/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cp docs/MANUAL.md "$APP/Contents/Resources/MANUAL.md"
# Sparkle (software updates). SwiftPM leaves the framework next to the binary.
mkdir -p "$APP/Contents/Frameworks"
ditto "$(dirname "$BIN")/Sparkle.framework" "$APP/Contents/Frameworks/Sparkle.framework"

if [ "$IDENTITY" = "-" ]; then
  codesign --force --sign - "$APP/Contents/Frameworks/Sparkle.framework" >/dev/null 2>&1 || true
  codesign --force --sign - --entitlements app/Resources/Sonance.entitlements "$APP" >/dev/null 2>&1 || true
else
  echo "==> Signing as $IDENTITY"
  # Sign Sparkle's helpers inside-out (no --deep), as Sparkle's docs describe.
  SP="$APP/Contents/Frameworks/Sparkle.framework/Versions/B"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$SP/XPCServices/Installer.xpc"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" --preserve-metadata=entitlements "$SP/XPCServices/Downloader.xpc"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$SP/Autoupdate"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$SP/Updater.app"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP/Contents/Frameworks/Sparkle.framework"
  codesign --force --options runtime --timestamp \
    --entitlements app/Resources/Sonance.entitlements --sign "$IDENTITY" "$APP"
  codesign --verify --strict --verbose=2 "$APP"
fi
echo "Built $APP ($(lipo -archs "$APP/Contents/MacOS/Sonance"))"
