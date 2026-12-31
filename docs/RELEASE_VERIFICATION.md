# Verifying a Vellum Release

Every tagged release publishes integrity metadata alongside the installers.
Use these steps to independently verify a download before installing it.

## 1. Verify the checksum with `SHA256SUMS`

Download `SHA256SUMS`, `SHA256SUMS.sig`, and your installer from the
[releases page](https://github.com/saadkhan2003/Vellum/releases), then:

```bash
grep "<your-installer-filename>" SHA256SUMS
sha256sum "<your-installer-filename>"        # Linux
shasum -a 256 "<your-installer-filename>"    # macOS
Get-FileHash -Algorithm SHA256 "<file>"      # Windows PowerShell
```

## 2. Verify the Ed25519 signature used by the in-app updater

The updater embeds this public key and verifies `SHA256SUMS.sig` /
`latest.json.sig` before offering an update.

- **Ed25519 public key (hex):**
  `a9f6046a531d49b17303c8c0a77a2f97f86f87d078f91f2bd7b084dd08553204`
- Signature files contain a raw 64-byte Ed25519 signature encoded as base64.

Verify with Python (`pip install cryptography`):

```python
import base64, sys
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

PUBKEY = bytes.fromhex("a9f6046a531d49b17303c8c0a77a2f97f86f87d078f91f2bd7b084dd08553204")
file = Path(sys.argv[1])          # e.g. SHA256SUMS or latest.json
sig = base64.b64decode(Path(sys.argv[2]).read_text().strip())  # e.g. SHA256SUMS.sig
Ed25519PublicKey.from_public_bytes(PUBKEY).verify(sig, file.read_bytes())
print("OK: signature valid")
```

Or with OpenSSL:

```bash
# Convert the hex public key into a PEM public key once:
python3 - <<'PY'
import base64
hexkey = "a9f6046a531d49b17303c8c0a77a2f97f86f87d078f91f2bd7b084dd08553204"
der = bytes.fromhex("302a300506032b6570032100" + hexkey)
pem = "-----BEGIN PUBLIC KEY-----\n" + base64.encodebytes(der).decode() + "-----END PUBLIC KEY-----\n"
open("vellum-update-pub.pem", "w").write(pem)
PY
base64 -d SHA256SUMS.sig > SHA256SUMS.sig.raw
openssl pkeyutl -verify -pubin -inkey vellum-update-pub.pem -rawin \
  -in SHA256SUMS -sigfile SHA256SUMS.sig.raw
```

## 3. Verify Linux GPG signatures

The Vellum release signing key is published at
[`docs/keys/vellum-release-key.asc`](keys/vellum-release-key.asc).

- **GPG fingerprint:** `B7E0 6AE6 8F9D B34D 6325 0E3E A8E7 3870 3286 63E7`

```bash
gpg --import docs/keys/vellum-release-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
gpg --verify vellum_<ver>_amd64.deb.asc vellum_<ver>_amd64.deb
```

## 4. Verify SLSA provenance (optional)

Each release attaches GitHub build-provenance attestations:

```bash
gh attestation verify <downloaded-file> --repo saadkhan2003/Vellum
```

## Signing coverage by platform

| Platform | Signature | How to verify |
| --- | --- | --- |
| All installers | SHA-256 + Ed25519 signed `SHA256SUMS` | Section 1–2 |
| Linux `.deb` / AppImage | GPG (configured in release workflow) | Section 3 |
| Windows `.exe` | Authenticode when `WINDOWS_CERT_BASE64` secret is configured | `Get-AuthenticodeSignature` |
| macOS `.dmg` | Developer ID + notarization when Apple secrets are configured | `spctl -a -vv` |
| Update manifest | Ed25519 signed `latest.json.sig` | Section 2 |

## Release candidate checks

Use **Run workflow** on the release workflow against the candidate commit to
build and check packages without publishing. The workflow runs the source CI
on that commit, checks the installers on their target operating systems, and
tests upgrading from the signed v2.1.0 packages. As part of publishing a version
tag, it verifies both signed metadata files using the public key embedded in
Vellum and compares the signed checksums with the packaged files.

Set the repository Actions variable `REQUIRE_NATIVE_SIGNING=true` for a release
that requires native trust on both platforms. That enables Authenticode
validation on Windows and Developer ID, notarization, and Gatekeeper checks on
macOS. The signing credentials are listed in [Signing](SIGNING.md). A workflow
run with optional native signing does not establish that the installers are
accepted by an enterprise deployment policy.

Before tagging, also smoke test the desktop UI and the in-app upgrade on a
fresh Linux, Windows, and macOS environment. Open a project, make and revert an
edit, switch files, recover a draft, and use Notifications to check, cancel,
and complete an update. The automated package checks exercise installation,
upgrade, executable launch, and signatures. They do not drive the native GUI.
