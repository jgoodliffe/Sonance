#!/usr/bin/env bash
# Builds a signed, notarized Sonance-<version>-mac.dmg in dist/.
#
# Needs a "Developer ID Application" certificate in the keychain and, for
# notarization, ONE of:
#   - an App Store Connect API key:  NOTARY_KEY_PATH, NOTARY_KEY_ID, NOTARY_ISSUER
#   - an Apple ID:                   NOTARY_APPLE_ID, NOTARY_PASSWORD (app-specific), NOTARY_TEAM_ID
#   - a notarytool keychain profile: NOTARY_PROFILE
# With none of them set, the DMG is signed but not notarized (fine for testing).
set -euo pipefail
cd "$(dirname "$0")/.."

IDENTITY="${SONANCE_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | head -1)}"
if [ -z "$IDENTITY" ]; then
  echo "No 'Developer ID Application' identity found. Set SONANCE_SIGN_IDENTITY." >&2
  exit 1
fi
VERSION=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" app/Resources/Info.plist)

SONANCE_SIGN_IDENTITY="$IDENTITY" ./build.sh --universal

mkdir -p dist
DMG="dist/Sonance-$VERSION-mac.dmg"
STAGE=$(mktemp -d)
cp -R build/Sonance.app "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "Sonance $VERSION" -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null
rm -rf "$STAGE"
codesign --force --timestamp --sign "$IDENTITY" "$DMG"

notarize() {
  if [ -n "${NOTARY_KEY_PATH:-}" ]; then
    xcrun notarytool submit "$DMG" --key "$NOTARY_KEY_PATH" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER" --wait
  elif [ -n "${NOTARY_APPLE_ID:-}" ]; then
    xcrun notarytool submit "$DMG" --apple-id "$NOTARY_APPLE_ID" --password "$NOTARY_PASSWORD" --team-id "$NOTARY_TEAM_ID" --wait
  elif [ -n "${NOTARY_PROFILE:-}" ]; then
    xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
  else
    return 1
  fi
}

if notarize; then
  xcrun stapler staple "$DMG"
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG" || true
  echo "Notarized $DMG"
else
  echo "warning: no notarization credentials; $DMG is signed but NOT notarized." >&2
  [ "${REQUIRE_NOTARIZATION:-0}" = 1 ] && exit 1
fi
shasum -a 256 "$DMG"
