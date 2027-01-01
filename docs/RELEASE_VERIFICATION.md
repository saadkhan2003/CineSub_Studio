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
tests upgrading from the signed v2.1.0 packages. Both candidate runs and tagged
releases verify signed metadata against the updater public key and package bytes.
Candidate runs upload the signed metadata beside the platform package artifacts.

Tagged releases require Authenticode on Windows and Developer ID signing,
notarization, and Gatekeeper checks on macOS. To check that same requirement
without publishing, enable native signing in the workflow’s candidate options.
The signing credentials are listed in [Signing](SIGNING.md).

Before tagging, also smoke test the desktop UI and the in-app upgrade on a
fresh Linux, Windows, and macOS environment. Open a project, make and revert an
edit, switch files, recover a draft, and use Notifications to check, cancel,
and complete an update. The automated package checks exercise installation,
upgrade, executable launch, and signatures. They do not drive the native GUI.


### Commercial acceptance

Record the candidate commit, installer hashes, platform and hardware, exact
Whisper model and settings, and the observed results.

- Use a clean user profile on Windows x64, macOS Apple Silicon and supported
  Linux sessions. Check install, first-run models and fonts, media import,
  re-open and relink, save and crash recovery, export, native signatures and
  in-app upgrade from the public release. Exercise a read-only destination,
  cancelled render, and retry. Verify CPU fallback where GPU is unavailable.
- Verify folder sourcing and automatic outputs on each platform. Drop and
  choose folders from Launcher, Studio, and Batch Queue, including nested
  folders, hidden entries, `Processed`, and Vellum output folders. A folder with
  one episode and matching subtitles in separate subfolders should import both
  together into a new project. Try both Original Video and Audio Only. Edit a
  cue, save and reopen the project, then confirm it restores the edited cue
  and leaves the original subtitle file intact. Try more than one language
  sidecar and confirm equally ranked alternatives require a manual pick.
  Confirm a multi-episode folder goes to Batch Queue and a subtitle-only folder
  opens the matching file for the active media. Confirm that AI
  translation/proofreading, splitting, track export,
  Multi-Language Localization, Batch Queue, Full Auto, and audio stems each
  create a new folder and leave existing `{stem}.srt`, `{stem}.{lang}.srt`, and
  `{stem}.tr-{lang}.srt` sidecars untouched. Cancel a render and confirm the
  empty output folder is removed. Watch Folder should process nested inputs and
  move completed files into `Processed`.
- Compare the early and candidate Whisper builds on the same consented or
  licensed fixtures. Record word error rate, dropped speech, start and end
  timestamp error, processing time and peak memory by language. Include
  Turkish, Urdu and Arabic if those languages are part of the offer. Have
  qualified reviewers assess translation, RTL rendering and any suggested
  Qur’an references.
- Run clip, burn and remux checks with VFR input, multiple audio streams, 4K,
  vertical video, and the color formats promised to customers. Verify the
  selected subtitle streams with FFprobe and check rendered frames. Use your
  own authorized uploads for live YouTube import tests with cookies off and
  with each advertised browser that applies.
- Verify direct support and private security reporting. For a paid launch,
  obtain approval for the final licensor identity, address, business terms,
  support, refund policy and third-party distribution scope before taking
  payments. The draft EULA remains a template until that review.
