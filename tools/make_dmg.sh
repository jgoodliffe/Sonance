#!/usr/bin/env bash
# Builds the styled "drag to Applications" disk image.
#
#   tools/make_dmg.sh <Sonance.app> <out.dmg> [volume name]
#
# Renders the window background (tools/make_dmg_background.swift) at 1x and
# 2x, combines them into a Retina TIFF and lays the window out with dmgbuild
# (installed into build/dmgbuild-venv the first time), which writes Finder's
# settings directly, so it works on CI without scripting Finder.
set -euo pipefail
cd "$(dirname "$0")/.."
APP="$1"; OUT="$2"; VOL="${3:-Sonance}"

VENV=build/dmgbuild-venv
if [ ! -x "$VENV/bin/dmgbuild" ]; then
  python3 -m venv "$VENV"
  "$VENV/bin/pip" install -q --disable-pip-version-check "dmgbuild==2.0.0"
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
swift tools/make_dmg_background.swift "$TMP/bg.png" 1
swift tools/make_dmg_background.swift "$TMP/bg@2x.png" 2
tiffutil -cathidpicheck "$TMP/bg.png" "$TMP/bg@2x.png" -out "$TMP/bg.tiff" >/dev/null

mkdir -p "$(dirname "$OUT")"
rm -f "$OUT"
"$VENV/bin/dmgbuild" -s tools/dmg_settings.py \
  -D app="$APP" -D background="$TMP/bg.tiff" -D icon="$APP/Contents/Resources/AppIcon.icns" \
  "$VOL" "$OUT"
