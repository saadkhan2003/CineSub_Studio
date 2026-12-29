# Commercial Code Signing & Notarization Guide

CineSub Studio's release workflow (`.github/workflows/release.yml`) automatically activates full commercial code signing and Apple notarization as soon as you add the repository secrets below under **GitHub → Settings → Secrets and variables → Actions**. Without secrets, releases still build and publish cleanly with ad-hoc macOS signing and SHA-256 verification.

## 1. Windows Authenticode Signing (Removes SmartScreen Warnings)
Obtain a Windows Code Signing certificate (`.pfx` / `.p12`, EV or OV) and encode it with `base64 -w0 cert.pfx`:

| GitHub Secret | Value |
|---|---|
| `WINDOWS_CERT_BASE64` | Base64-encoded `.pfx` certificate |
| `WINDOWS_CERT_PASSWORD` | Certificate export password |

CI automatically signs `cinesub-studio.exe`, `cinesub-cli.exe`, and `CineSub_Studio-<ver>-windows-x86_64-setup.exe` using `signtool.exe` + DigiCert RFC 3161 timestamping.

## 2. macOS Developer ID Signing & Apple Notarization (Removes Gatekeeper Prompt)
From your Apple Developer account (`Developer ID Application` certificate exported as `.p12`):

| GitHub Secret | Value |
|---|---|
| `APPLE_CERTIFICATE_BASE64` | Base64-encoded `.p12` certificate |
| `APPLE_CERTIFICATE_PASSWORD` | `.p12` export password |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` | Apple ID email for `notarytool` |
| `APPLE_APP_PASSWORD` | App-specific password from `appleid.apple.com` |
| `APPLE_TEAM_ID` | 10-character Apple Team ID |

CI signs `CineSub Studio.app` with hardened runtime + timestamp, builds and signs the `.dmg`, submits it to `xcrun notarytool --wait`, and staples the notarization ticket with `xcrun stapler staple`.

## 3. Linux GPG Signatures (`.deb.asc`, signed `.AppImage`, `SHA256SUMS.asc`)
Export an armored or binary GPG secret key (`gpg --export-secret-keys <KEY_ID> | base64 -w0`):

| GitHub Secret | Value |
|---|---|
| `GPG_PRIVATE_KEY` | Base64-encoded GPG private key |
| `GPG_KEY_ID` | GPG key fingerprint or key ID |

## Cutting a New Signed Release
```bash
# 1. Bump version in Cargo.toml, commit, and push main
git add Cargo.toml && git commit -m "Release v1.0.2" && git push origin main
# 2. Tag and push — GitHub Actions builds, signs, and publishes all 3 OSes automatically
git tag -a v1.0.2 -m "CineSub Studio v1.0.2" && git push origin v1.0.2
```
