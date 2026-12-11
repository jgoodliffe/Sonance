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
# Windows: multi-size .ico and a PNG for the About box / empty state.
for s in 16 20 24 32 40 48 64 256; do swift tools/make_icon.swift "$tmp/win_$s.png" $s; done
swift tools/make_icon.swift win/Sonance/Assets/Sonance.png 256
python3 - "$tmp" <<'PY'
import sys
from PIL import Image
tmp = sys.argv[1]
sizes = [16, 20, 24, 32, 40, 48, 64, 256]
big = Image.open(f"{tmp}/win_256.png").convert("RGBA")
imgs = [Image.open(f"{tmp}/win_{s}.png").convert("RGBA") for s in sizes]
big.save("win/Sonance/Assets/Sonance.ico", sizes=[(s, s) for s in sizes], append_images=imgs)
PY
rm -rf "$tmp"
echo "Icons written."
