# Security Policy

## Reporting a vulnerability

Please **do not** open a public issue for security vulnerabilities.
Use GitHub's private vulnerability reporting:
**[Report a security issue](https://github.com/saadkhan2003/Vellum/security/advisories/new)**
or email **releases@vellum.studio**.

Include affected version, OS, a description of the impact, and reproduction
steps or a proof of concept. We aim to acknowledge reports within 3 business
days and provide a remediation plan within 10 business days. Please allow us
reasonable time to ship a fix before public disclosure.

## Supported versions

Only the latest published release receives security fixes. Users are strongly
encouraged to keep automatic update checks enabled.

## Security model and built-in controls

- **Authenticated updates:** releases publish `SHA256SUMS`,
  `SHA256SUMS.sig` (Ed25519), `latest.json`, and `latest.json.sig`. Vellum
  verifies the Ed25519 signature with an embedded public key and requires a
  SHA-256 digest match before offering or installing an update.
- **Without verification data, updates fail closed.** The downloader refuses
  to install an update that lacks a valid SHA-256 digest.
- **Credential storage:** API keys are stored in the OS secret store when
  available and never serialized into `settings.json` or exported profiles.
- **No telemetry:** Vellum has no analytics or phone-home code. Crash logs are
  local-only.
- **HTTPS:** network requests use TLS via the platform trust store.

## Release verification

Public keys, fingerprints, and verification commands are in
[docs/RELEASE_VERIFICATION.md](docs/RELEASE_VERIFICATION.md). Signing
credentials are documented in [docs/SIGNING.md](docs/SIGNING.md).

## Scope

In scope: the Vellum desktop app, CLI, updater, release pipeline, and
published installers. Out of scope: vulnerabilities in third-party AI
providers, upstream models, FFmpeg builds not produced by this project, or
social-engineering attacks.
