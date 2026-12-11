#!/bin/sh
# Regenerates app/Resources/AppIcon.icns and the docs logos from tools/make_icon.swift.
set -e
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
set_dir="$tmp/AppIcon.iconset"
mkdir -p "$set_dir"
for s in 16 32 128 256 512; do
  swift tools/make_icon.swift "$set_dir/icon_${s}x${s}.png" $s
  swift tools/make_icon.swift "$set_dir/icon_${s}x${s}@2x.png" $((s * 2))
done
iconutil -c icns "$set_dir" -o app/Resources/AppIcon.icns
swift tools/make_icon.swift docs/images/icon.png 512
swift tools/make_icon.swift docs/images/logo-mark.png 256 --flat
rm -rf "$tmp"
echo "Icons written."
