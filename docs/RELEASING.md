# Releasing Sonance

Releases are built, signed and published by GitHub Actions
([`.github/workflows/release.yml`](../.github/workflows/release.yml)) when a
version tag is pushed.

## Making a release

1. Update the version in all four places:
   - `core/Cargo.toml` (`version`)
   - `app/Resources/Info.plist` (`CFBundleShortVersionString`, and bump `CFBundleVersion`)
   - `win/Sonance/Sonance.csproj` (`<Version>`)
   - `win/Sonance/app.manifest` (`assemblyIdentity version`)
2. Add a `## [x.y.z] — date` section to [CHANGELOG.md](../CHANGELOG.md). Its text becomes the release notes.
3. Commit, then tag and push:
   ```
   git tag v0.3.0
   git push origin main v0.3.0
   ```
4. The workflow builds everything (about 15 minutes) and publishes the release with:

| File | What it is |
|---|---|
| `Sonance-<v>-mac.dmg` | Universal macOS app (Apple silicon + Intel), Developer ID–signed, notarized and stapled |
| `Sonance-<v>-win-x64-setup.exe` | Windows installer (per-user, no admin needed), x64 |
| `Sonance-<v>-win-arm64-setup.exe` | Windows installer, ARM64 |
| `Sonance-<v>-win-<arch>-portable.zip` | Windows app to unzip and run anywhere |
| `SHA256SUMS.txt` | Checksums of all of the above |

Every file also gets a [build provenance attestation](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations)
(Sigstore), so anyone can check it was built by this repository's workflow from the tagged commit:

```
gh attestation verify Sonance-0.3.0-mac.dmg -R jgoodliffe/Sonance
```

To test the pipeline without publishing, run the **Release** workflow by hand
(Actions ▸ Release ▸ Run workflow) and leave the tag empty. The files appear as
workflow artifacts. Notarization is then optional.

## Secrets

Set these in **Settings ▸ Secrets and variables ▸ Actions**.

### macOS (required for a release)

| Secret | Value |
|---|---|
| `MACOS_CERTIFICATE_P12` | Your *Developer ID Application* certificate and private key, exported from Keychain Access as .p12, base64-encoded |
| `MACOS_CERTIFICATE_PASSWORD` | The password you gave the .p12 |
| `NOTARY_APPLE_ID` | Apple ID email of a member of the team |
| `NOTARY_PASSWORD` | An [app-specific password](https://support.apple.com/102654) for that Apple ID |
| `NOTARY_TEAM_ID` | Your 10-character Team ID |

[`tools/setup-signing-secrets.sh`](../tools/setup-signing-secrets.sh) sets all five from an exported .p12:

```
tools/setup-signing-secrets.sh ~/Desktop/DeveloperID.p12
```

Instead of an Apple ID you can use an App Store Connect API key: set `NOTARY_KEY_P8`
(the .p8 file, base64), `NOTARY_KEY_ID` and `NOTARY_ISSUER`.

The disk image opens on a styled window: the app on the left, Applications on the right and a waveform arrow between them. `tools/make_dmg.sh` builds it with [dmgbuild](https://dmgbuild.readthedocs.io), which writes the Finder layout directly, so it works on CI. The background comes from `tools/make_dmg_background.swift` (rendered at 1x and 2x), and the icon positions are in `tools/dmg_settings.py`.

To build a signed and notarized DMG on your own Mac instead, run
`tools/release-mac.sh` with `NOTARY_PROFILE` set to a
[notarytool keychain profile](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).

### Sparkle updates (optional, recommended)

The Mac app updates itself with [Sparkle](https://sparkle-project.org). Each release's macOS job signs the DMG with an EdDSA key and attaches `appcast.xml` to the release. The app reads that feed from `releases/latest/download/appcast.xml`, so publishing a release is enough. There's no separate server or Pages site.

One-time setup, on your Mac, with `gh` logged in:

```
tools/setup-sparkle-key.sh
git commit -m "Sparkle public key" app/Resources/Info.plist && git push
```

The script makes a signing key in your login keychain, or reuses the one already there. It writes the public half to `SUPublicEDKey` in `app/Resources/Info.plist` and saves the private half as the `SPARKLE_PRIVATE_KEY` secret. Back the key up with `app/.build/artifacts/sparkle/Sparkle/bin/generate_keys -x sparkle-key.txt` and keep that file somewhere safe. If the key is lost, installed copies can't verify updates, and users will have to download the next version by hand.

Without the key, releases still build. They just have no update feed, and the app hides **Check for Updates…**.

For every release, **raise `CFBundleVersion`** in `Info.plist` as well as the version. Sparkle compares build numbers to decide what's newer. To build the feed by hand: `SPARKLE_PRIVATE_KEY=… tools/make-appcast.sh dist/Sonance-X-mac.dmg`.

### Windows (optional, recommended)

Without these, the Windows files are published unsigned, and SmartScreen warns
the first time people run them. Pick one:

**Azure Trusted Signing** (cheapest way to get a trusted certificate):

| Secret | Value |
|---|---|
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | An Entra app registration with the *Trusted Signing Certificate Profile Signer* role |
| `AZURE_SIGNING_ENDPOINT` | e.g. `https://eus.codesigning.azure.net/` |
| `AZURE_SIGNING_ACCOUNT` | Trusted Signing account name |
| `AZURE_SIGNING_PROFILE` | Certificate profile name |

**A code-signing certificate file**:

| Secret | Value |
|---|---|
| `WINDOWS_CERTIFICATE_PFX` | The .pfx, base64-encoded |
| `WINDOWS_CERTIFICATE_PASSWORD` | Its password |

The workflow signs `Sonance.exe`, `Sonance.dll`, `sonance_core.dll` and the installer, with an RFC 3161 timestamp.
