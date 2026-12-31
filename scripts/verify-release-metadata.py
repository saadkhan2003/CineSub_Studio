#!/usr/bin/env python3
"""Verify release metadata with the same pinned public key as Vellum's updater."""

import argparse
import base64
import hashlib
import json
import re
import shutil
import os
import subprocess
import tempfile
from pathlib import Path


def verify_signature(path, key_path):
    signature = base64.b64decode(path.with_name(path.name + ".sig").read_bytes().strip(), validate=True)
    signature_path = key_path.parent / "signature.bin"
    signature_path.write_bytes(signature)
    openssl = shutil.which("openssl")
    if openssl is None and os.name == "nt":
        bundled = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Git/usr/bin/openssl.exe"
        if bundled.is_file():
            openssl = str(bundled)
    if openssl is None:
        raise SystemExit("OpenSSL is required to verify release metadata")
    subprocess.run(
        [openssl, "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER",
         "-inkey", str(key_path), "-in", str(path), "-sigfile", str(signature_path)],
        check=True,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("artifacts", nargs="*")
    parser.add_argument("--manifest", action="store_true", help="Verify latest.json and its asset digests")
    args = parser.parse_args()

    source = Path(__file__).resolve().parent.parent / "crates/vellum-core/src/updater.rs"
    public_key = re.search(r'UPDATE_SIGNING_PUBKEY_HEX: &str =\s*"([0-9a-f]{64})"', source.read_text(encoding="utf-8"))
    if not public_key:
        raise SystemExit("Cannot locate the updater public key")
    sums = args.directory / "SHA256SUMS"
    with tempfile.TemporaryDirectory() as temporary:
        key_path = Path(temporary) / "public-key.der"
        key_path.write_bytes(bytes.fromhex("302a300506032b6570032100" + public_key[1]))
        verify_signature(sums, key_path)
        if args.manifest:
            verify_signature(args.directory / "latest.json", key_path)

    digests = {}
    for line in sums.read_text(encoding="utf-8").splitlines():
        digest, name = line.split(maxsplit=1)
        name = name.lstrip("*")
        if not re.fullmatch(r"[0-9a-f]{64}", digest) or Path(name).name != name or "/" in name or chr(92) in name or name in digests:
            raise SystemExit(f"Invalid checksum entry: {name}")
        digests[name] = digest
    if not digests:
        raise SystemExit("The signed checksum manifest is empty")
    if args.manifest:
        manifest = json.loads((args.directory / "latest.json").read_text())
        if manifest.get("checksums") != digests:
            raise SystemExit("latest.json and SHA256SUMS disagree about the release assets")
    for name in args.artifacts or digests:
        path = args.directory / name
        with path.open("rb") as file:
            actual = hashlib.file_digest(file, "sha256").hexdigest()
        if actual != digests.get(name):
            raise SystemExit(f"Checksum mismatch: {name}")
        print(f"Verified {name}")


if __name__ == "__main__":
    main()
