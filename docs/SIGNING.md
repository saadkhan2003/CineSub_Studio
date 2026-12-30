# Vellum Release Signing and Notarization

The [Vellum release workflow](../.github/workflows/release.yml) reads the secrets below from **GitHub → Settings → Secrets and variables → Actions**. Signing is optional. Without credentials, the workflow produces unsigned Windows and Linux packages, an ad hoc signed macOS app, and SHA-256 checksums.

## 1. Windows Authenticode Signing
Obtain a Windows Code Signing certificate (`.pfx` / `.p12`, EV or OV) and encode it with `base64 -w0 cert.pfx`:

| GitHub Secret | Value |
|---|---|
| `WINDOWS_CERT_BASE64` | Base64-encoded `.pfx` certificate |
| `WINDOWS_CERT_PASSWORD` | Certificate export password |

CI signs `vellum.exe`, `vellum-cli.exe`, and `Vellum-<ver>-windows-x86_64-setup.exe` with `signtool.exe` and DigiCert RFC 3161 timestamping.

## 2. macOS Developer ID Signing and Apple Notarization
From your Apple Developer account (`Developer ID Application` certificate exported as `.p12`):

| GitHub Secret | Value |
|---|---|
| `APPLE_CERTIFICATE_BASE64` | Base64-encoded `.p12` certificate |
| `APPLE_CERTIFICATE_PASSWORD` | `.p12` export password |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` | Apple ID email for `notarytool` |
| `APPLE_APP_PASSWORD` | App-specific password from `appleid.apple.com` |
| `APPLE_TEAM_ID` | 10-character Apple Team ID |

CI signs `Vellum.app` with the hardened runtime and builds a signed DMG. When all three notarization credentials are set, CI also submits the DMG with `notarytool` and staples the notarization ticket.

## 3. Linux GPG Signatures (`.deb.asc`, signed `.AppImage`, `SHA256SUMS.asc`)
Export an armored or binary GPG secret key (`gpg --export-secret-keys <KEY_ID> | base64 -w0`):

| GitHub Secret | Value |
|---|---|
| `GPG_PRIVATE_KEY` | Base64-encoded GPG private key |
| `GPG_KEY_ID` | GPG key fingerprint or key ID |

## Cutting a New Signed Release

Use a fresh version and move the notes from [Unreleased](../CHANGELOG.md#unreleased) into a heading such as `## [2.0.2]`. The tag workflow extracts that section for GitHub Releases and checks that every platform package is present before publishing.

```bash
# After updating Cargo.toml, Cargo.lock, and CHANGELOG.md
git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -m "Release v2.0.2"
git push origin main

# Push the new tag to build and publish the packages
git tag -a v2.0.2 -m "Vellum v2.0.2"
git push origin v2.0.2
```

After the workflow completes, verify the published Linux, Windows, and macOS downloads and confirm that `latest.json` and `SHA256SUMS` match the tag and uploaded packages.
