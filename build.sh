#!/usr/bin/env bash
# Builds the Rust core, the SwiftUI app, and assembles build/Sonance.app.
set -euo pipefail
cd "$(dirname "$0")"
CONFIG="${1:-release}"

echo "==> Rust core"
(cd core && cargo build --release)
cp core/include/sonance.h app/Sources/CSonance/sonance.h

echo "==> SwiftUI app"
(cd app && swift build -c "$CONFIG")
BIN="$(cd app && swift build -c "$CONFIG" --show-bin-path)/Sonance"

echo "==> Bundle"
APP=build/Sonance.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/Sonance"
cp app/Resources/Info.plist "$APP/Contents/Info.plist"
cp app/Resources/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cp docs/MANUAL.md "$APP/Contents/Resources/MANUAL.md"
codesign --force --sign - "$APP" >/dev/null 2>&1 || true
echo "Built $APP"
