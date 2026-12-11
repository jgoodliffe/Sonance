#!/usr/bin/env bash
# One-time setup for Sparkle software updates.
#
#   tools/setup-sparkle-key.sh
#
# 1. Makes an EdDSA signing key with Sparkle's generate_keys, or reuses the
#    one already in your login keychain. macOS may ask to allow keychain access.
# 2. Puts the public key in app/Resources/Info.plist (SUPublicEDKey).
# 3. Stores the private key as the SPARKLE_PRIVATE_KEY secret of the GitHub
#    repository (needs `gh auth login`), so the release workflow can sign updates.
#
# Commit Info.plist afterwards. Keep the key safe: lose it and existing
# installs can no longer verify updates; it lives in your keychain, and
# `generate_keys -x file` exports a backup.
set -euo pipefail
cd "$(dirname "$0")/.."
REPO="${1:-jgoodliffe/Sonance}"
BIN=app/.build/artifacts/sparkle/Sparkle/bin
[ -x "$BIN/generate_keys" ] || (cd app && swift package resolve >/dev/null)

"$BIN/generate_keys" >/dev/null
PUB=$("$BIN/generate_keys" -p)
/usr/libexec/PlistBuddy -c "Set :SUPublicEDKey $PUB" app/Resources/Info.plist
echo "Public key $PUB is now SUPublicEDKey in app/Resources/Info.plist."

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
"$BIN/generate_keys" -x "$TMP/key"
gh secret set SPARKLE_PRIVATE_KEY --repo "$REPO" < "$TMP/key"
echo "Saved the private key as the SPARKLE_PRIVATE_KEY secret of $REPO."
echo "Next: commit app/Resources/Info.plist, then tag a release."
