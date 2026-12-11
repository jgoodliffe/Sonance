#!/usr/bin/env bash
# One-time setup: stores the macOS signing and notarization secrets that the
# Release workflow needs in the GitHub repository, using the gh CLI.
#
#   1. In Keychain Access, find "Developer ID Application: …" under My
#      Certificates, right-click it, choose Export, save as .p12 and set a password.
#   2. Create an app-specific password for your Apple ID at account.apple.com
#      (Sign-In and Security ▸ App-Specific Passwords).
#   3. Run:  tools/setup-signing-secrets.sh ~/Desktop/DeveloperID.p12
#
# Secrets are sent straight from this script to GitHub; nothing is written to disk.
set -euo pipefail
REPO="${REPO:-jgoodliffe/Sonance}"
P12="${1:?usage: $0 path/to/DeveloperID.p12}"
[ -f "$P12" ] || { echo "No such file: $P12" >&2; exit 1; }

read -rsp "Password you set when exporting the .p12: " P12_PASSWORD; echo
# Check the password and that this really is a Developer ID Application identity.
SUBJECT=$(openssl pkcs12 -in "$P12" -passin "pass:$P12_PASSWORD" -nokeys -clcerts -legacy 2>/dev/null \
  || openssl pkcs12 -in "$P12" -passin "pass:$P12_PASSWORD" -nokeys -clcerts)
echo "$SUBJECT" | grep -q "Developer ID Application" \
  || { echo "That .p12 does not contain a 'Developer ID Application' certificate." >&2; exit 1; }
TEAM_ID=$(echo "$SUBJECT" | sed -n 's/.*OU *= *\([A-Z0-9]\{10\}\).*/\1/p' | head -1)

read -rp "Apple ID email (for notarization): " APPLE_ID
read -rsp "App-specific password for that Apple ID: " APP_PW; echo
read -rp "Team ID [$TEAM_ID]: " T; TEAM_ID="${T:-$TEAM_ID}"

base64 < "$P12" | gh secret set MACOS_CERTIFICATE_P12 -R "$REPO"
printf %s "$P12_PASSWORD" | gh secret set MACOS_CERTIFICATE_PASSWORD -R "$REPO"
printf %s "$APPLE_ID" | gh secret set NOTARY_APPLE_ID -R "$REPO"
printf %s "$APP_PW" | gh secret set NOTARY_PASSWORD -R "$REPO"
printf %s "$TEAM_ID" | gh secret set NOTARY_TEAM_ID -R "$REPO"
echo "Done. Secrets in $REPO:"
gh secret list -R "$REPO"
