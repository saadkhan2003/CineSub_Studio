#!/usr/bin/env python3
"""Generates unified SHA256SUMS and multi-platform latest.json for CineSub Studio releases."""
import hashlib
import json
import os
import sys
from datetime import datetime, timezone
from pathlib import Path


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> None:
    artifacts_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("artifacts")
    version = (sys.argv[2] if len(sys.argv) > 2 else os.environ.get("RELEASE_VERSION", "1.0.0")).lstrip("vV")
    repo = os.environ.get("GITHUB_REPOSITORY", "saadkhan2003/CineSub_Studio")
    tag = f"v{version}"
    base_url = f"https://github.com/{repo}/releases/download/{tag}"

    exts = (".deb", ".AppImage", ".tar.gz", ".exe", ".zip", ".dmg")
    files = sorted(
        p for p in artifacts_dir.iterdir()
        if p.is_file()
        and not p.name.startswith("SHA256SUMS")
        and any(p.name.endswith(e) for e in exts)
    )

    sums_lines = []
    manifest = {
        "version": version,
        "published_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "html_url": f"https://github.com/{repo}/releases/tag/{tag}",
        "notes": f"CineSub Studio {tag} — Multi-Platform Commercial Release (Linux .deb/.AppImage, Windows .exe/.zip, macOS .dmg)",
        "checksums": {},
    }

    for p in files:
        digest = sha256_file(p)
        sums_lines.append(f"{digest}  {p.name}")
        manifest["checksums"][p.name] = digest
        url = f"{base_url}/{p.name}"
        if p.name.endswith(".AppImage"):
            manifest["linux_appimage_url"] = url
        elif p.name.endswith(".deb"):
            manifest["linux_deb_url"] = url
        elif p.name.endswith(".tar.gz") and "AppDir" not in p.name:
            manifest["linux_tar_url"] = url
        elif p.name.endswith(".exe"):
            manifest["windows_installer_url"] = url
        elif p.name.endswith(".zip") and "windows_installer_url" not in manifest:
            manifest["windows_installer_url"] = url
        elif p.name.endswith(".dmg"):
            manifest["macos_dmg_url"] = url

    (artifacts_dir / "SHA256SUMS").write_text("\n".join(sums_lines) + ("\n" if sums_lines else ""), encoding="utf-8")
    (artifacts_dir / "latest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"Generated SHA256SUMS ({len(files)} installers) and latest.json for {tag}")


if __name__ == "__main__":
    main()
