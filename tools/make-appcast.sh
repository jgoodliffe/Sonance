#!/usr/bin/env bash
# Writes dist/appcast.xml, the Sparkle update feed for this version's DMG.
#
#   SPARKLE_PRIVATE_KEY=<base64 key> tools/make-appcast.sh [dist/Sonance-X-mac.dmg]
#
# The key is the EdDSA private key that tools/setup-sparkle-key.sh made; its
# public half is SUPublicEDKey in app/Resources/Info.plist. The release
# workflow runs this after notarizing and attaches appcast.xml to the release,
# so the app's feed URL (releases/latest/download/appcast.xml) always points
# at the newest release. Set TAG and GITHUB_REPOSITORY to override the
# defaults (v<version>, jgoodliffe/Sonance).
set -euo pipefail
cd "$(dirname "$0")/.."

: "${SPARKLE_PRIVATE_KEY:?set SPARKLE_PRIVATE_KEY (see docs/RELEASING.md)}"
PLIST=app/Resources/Info.plist
VERSION=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$PLIST")
BUILD=$(/usr/libexec/PlistBuddy -c "Print CFBundleVersion" "$PLIST")
MIN_OS=$(/usr/libexec/PlistBuddy -c "Print LSMinimumSystemVersion" "$PLIST")
REPO="${GITHUB_REPOSITORY:-jgoodliffe/Sonance}"
TAG="${TAG:-v$VERSION}"
DMG="${1:-dist/Sonance-$VERSION-mac.dmg}"
[ -f "$DMG" ] || { echo "No $DMG" >&2; exit 1; }
URL="${APPCAST_DOWNLOAD_URL:-https://github.com/$REPO/releases/download/$TAG/$(basename "$DMG")}"

SIGN=app/.build/artifacts/sparkle/Sparkle/bin/sign_update
[ -x "$SIGN" ] || (cd app && swift package resolve >/dev/null)

KEYFILE=$(mktemp)
trap 'rm -f "$KEYFILE"' EXIT
printf '%s' "$SPARKLE_PRIVATE_KEY" > "$KEYFILE"
ATTRS=$("$SIGN" --ed-key-file "$KEYFILE" "$DMG")
case "$ATTRS" in *edSignature=*length=*) ;; *) echo "sign_update failed: $ATTRS" >&2; exit 1 ;; esac

# This version's CHANGELOG section as simple HTML for Sparkle's update window.
NOTES=$(python3 - "$VERSION" <<'PY'
import html, re, sys
v = sys.argv[1]
out, on, in_list = [], False, False
for line in open("CHANGELOG.md", encoding="utf-8"):
    line = line.rstrip("\n")
    if line.startswith("## "):
        on = (" " + v + " ") in (line + " ") or ("[" + v + "]") in line
        continue
    if not on:
        continue
    def inline(t):
        t = html.escape(t)
        t = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", t)
        t = re.sub(r"\*(.+?)\*", r"<i>\1</i>", t)
        return re.sub(r"`(.+?)`", r"<code>\1</code>", t)
    if line.startswith("- "):
        if not in_list:
            out.append("<ul>"); in_list = True
        out.append("<li>" + inline(line[2:]) + "</li>")
        continue
    if in_list:
        out.append("</ul>"); in_list = False
    if line.startswith("### "):
        out.append("<h3>" + inline(line[4:]) + "</h3>")
    elif line.strip():
        out.append("<p>" + inline(line) + "</p>")
if in_list:
    out.append("</ul>")
print("\n".join(out).replace("]]>", "]]&gt;"))
PY
)

mkdir -p dist
cat > dist/appcast.xml <<XML
<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>Sonance</title>
    <link>https://github.com/$REPO</link>
    <description>Sonance updates</description>
    <language>en</language>
    <item>
      <title>Sonance $VERSION</title>
      <pubDate>$(LC_ALL=C date -u +"%a, %d %b %Y %H:%M:%S +0000")</pubDate>
      <sparkle:version>$BUILD</sparkle:version>
      <sparkle:shortVersionString>$VERSION</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>$MIN_OS</sparkle:minimumSystemVersion>
      <sparkle:fullReleaseNotesLink>https://github.com/$REPO/releases/tag/$TAG</sparkle:fullReleaseNotesLink>
      <description><![CDATA[
$NOTES
      ]]></description>
      <enclosure url="$URL" type="application/octet-stream" $ATTRS />
    </item>
  </channel>
</rss>
XML
xmllint --noout dist/appcast.xml
echo "Wrote dist/appcast.xml for Sonance $VERSION (build $BUILD)"
