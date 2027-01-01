# Vellum Release Signing and Notarization

The [Vellum release workflow](../.github/workflows/release.yml) reads the secrets below from **GitHub → Settings → Secrets and variables → Actions**.

**Tagged releases require Ed25519 update signatures, Windows Authenticode, and macOS Developer ID signing and notarization.** A manual candidate run also verifies signed update metadata. Enable **Require Authenticode and macOS Developer ID notarization for this candidate** to check native signing before tagging. Unchecked candidate runs may produce development packages without native signatures. Linux GPG signing is enabled when `GPG_PRIVATE_KEY` and `GPG_KEY_ID` are configured.

## 1. Ed25519 Update Signing (required)

The updater embeds the Ed25519 public key below and verifies `SHA256SUMS.sig` and `latest.json.sig` before offering an update:

- Public key (hex): `a9f6046a531d49b17303c8c0a77a2f97f86f87d078f91f2bd7b084dd08553204`

| GitHub Secret | Value |
|---|---|
| `UPDATE_SIGNING_KEY` | Base64-encoded PKCS#8 Ed25519 private key PEM (no line breaks) |

The release workflow signs `SHA256SUMS` and `latest.json` with OpenSSL and publishes the base64 `.sig` files next to the installers. Verify the public key against [docs/RELEASE_VERIFICATION.md](RELEASE_VERIFICATION.md) and keep the private key offline in a password manager or hardware-backed secret store.

## 2. Windows Authenticode Signing
Obtain a Windows Code Signing certificate (`.pfx` / `.p12`, EV or OV) and encode it with `base64 -w0 cert.pfx`:

| GitHub Secret | Value |
|---|---|
| `WINDOWS_CERT_BASE64` | Base64-encoded `.pfx` certificate |
| `WINDOWS_CERT_PASSWORD` | Certificate export password |

CI signs `vellum.exe`, `vellum-cli.exe`, and `Vellum-<ver>-windows-x86_64-setup.exe` with `signtool.exe` and DigiCert RFC 3161 timestamping.

## 3. macOS Developer ID Signing and Apple Notarization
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

## 4. Linux GPG Signatures (`*.deb.asc`, `SHA256SUMS.asc`)
Export an armored or binary GPG secret key (`gpg --export-secret-keys <KEY_ID> | base64 -w0`):

| GitHub Secret | Value |
|---|---|
| `GPG_PRIVATE_KEY` | Base64-encoded GPG private key |
| `GPG_KEY_ID` | GPG key fingerprint or key ID |

## Cutting a New Signed Release

Use a fresh version and record its notes under a matching heading in [CHANGELOG.md](../CHANGELOG.md), such as `## [2.1.1]`. The tag workflow extracts that section for GitHub Releases, checks that every platform package is present, and requires signed update metadata before publishing.

```bash
# After updating Cargo.toml, Cargo.lock, and CHANGELOG.md
git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -m "Release v2.1.0"
git push origin main

# Push the new tag to build and publish the packages
git tag -a v2.1.0 -m "Vellum v2.1.0"
git push origin v2.1.0
```

After the workflow completes, verify the published Linux, Windows, and macOS downloads and confirm that `latest.json`, `SHA256SUMS`, `SHA256SUMS.sig`, and `latest.json.sig` match the tag and uploaded packages using [RELEASE_VERIFICATION.md](RELEASE_VERIFICATION.md).
