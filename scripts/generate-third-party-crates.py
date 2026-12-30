#!/usr/bin/env python3
"""Generates THIRD_PARTY_CRATES.md from Cargo.lock (offline, no network needed)."""
import os
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def find_license(name: str, version: str) -> str:
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    registry_src = cargo_home / "registry" / "src"
    candidates = []
    if registry_src.is_dir():
        for index_dir in registry_src.iterdir():
            candidates.append(index_dir / f"{name}-{version}" / "Cargo.toml")
    git_checkouts = cargo_home / "git" / "checkouts"
    if git_checkouts.is_dir():
        for repo in git_checkouts.iterdir():
            if not repo.is_dir():
                continue
            for rev in repo.iterdir():
                if not rev.is_dir():
                    continue
                candidates.append(rev / "Cargo.toml")
                candidates.extend(rev.glob(f"crates/*/Cargo.toml"))
    for path in candidates:
        try:
            data = tomllib.loads(path.read_text(encoding="utf-8"))
        except Exception:
            continue
        pkg = data.get("package", {})
        if pkg.get("name") == name and pkg.get("version") == version:
            lic = pkg.get("license")
            if lic:
                return str(lic)
    return "See upstream"


def main() -> None:
    out_path = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "THIRD_PARTY_CRATES.md"
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    rows = []
    for pkg in lock.get("package", []):
        name = pkg.get("name", "")
        ver = pkg.get("version", "")
        source = pkg.get("source", "workspace")
        if source == "workspace":
            continue
        lic = find_license(name, ver)
        rows.append((name, ver, lic, source))
    lines = [
        "# Third-Party Rust Crates",
        "",
        "Generated from `Cargo.lock` via `scripts/generate-third-party-crates.py`.",
        "Each crate remains under its own license. License values are read from local",
        "crate metadata where available; `See upstream` refers to the crate's Cargo.toml",
        "on crates.io or its Git repository.",
        "",
        "| Crate | Version | License | Source |",
        "| --- | --- | --- | --- |",
    ]
    for name, ver, lic, source in sorted(rows, key=lambda r: (r[0].lower(), r[1])):
        lic_md = lic.replace("|", "\\|")
        src_md = source if source == "workspace" else f"`{source}`"
        lines.append(f"| `{name}` | {ver} | {lic_md} | {src_md} |")
    lines.append("")
    out_path.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {out_path} ({len(rows)} crates)")


if __name__ == "__main__":
    main()
