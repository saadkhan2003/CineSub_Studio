# Enterprise Deployment Guide

This guide covers unattended and managed deployments of Vellum.

## Windows (NSIS installer)

Silent install (current user, default `%LOCALAPPDATA%\Programs\Vellum`):

```powershell
Vellum-<ver>-windows-x86_64-setup.exe /S
```

Silent install to a custom location (note `/D=` must be last and unquoted):

```powershell
Vellum-<ver>-windows-x86_64-setup.exe /S /D=C:\Program Files\Vellum
```

Uninstall silently:

```powershell
& "$env:LOCALAPPDATA\Programs\Vellum\Uninstall.exe" /S
```

Detection keys: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Vellum`
(`DisplayName`, `DisplayVersion`, `InstallLocation`).

- **Intune:** upload the setup `.exe` as a Win32 app (or wrap the installer
  script in `IntuneWinAppUtil.exe`), install command
  `Vellum-<ver>-windows-x86_64-setup.exe /S`, uninstall command
  `"%LOCALAPPDATA%\Programs\Vellum\Uninstall.exe" /S`.
- **Group Policy / SCCM:** run the setup with `/S` in SYSTEM context using a
  machine-wide deployment wrapper, or deploy the portable ZIP to a managed
  folder. The installer is per-user by default and installs no services or
  drivers.
- **AppLocker/WDAC:** sign your allow-list policy against the Authenticode
  thumbprint once Windows signing is configured (see `docs/SIGNING.md`).

## Linux

- **Debian/Ubuntu `.deb`:** `sudo apt install ./vellum_<ver>_amd64.deb` (or
  `sudo dpkg -i` then `sudo apt-get -f install`). Unattended fleet deployment
  with `apt`/`dpkg` works normally; the package adds `/usr/bin/vellum`,
  `/usr/bin/vellum-cli`, icons, desktop entry, and AppStream metadata.
- **AppImage:** distribute with executable permissions and deploy to a
  read-only path; users launch `Vellum-<ver>-x86_64.AppImage`. Verify with
  `docs/RELEASE_VERIFICATION.md`.
- **Portable tar.gz:** extract to `/opt/vellum` and run `/opt/vellum/bin/vellum`.
- **Settings management:** pre-seed `~/.config/vellum/settings.json` or use
  `.vellumprofile` import. Model files can be pre-seeded under
  `~/.local/share/vellum/models/` to avoid large first-run downloads.

## macOS

- Distribute the `.dmg` via MDM (Jamf, Kandji, Intune, Mosyle). Copy
  `Vellum.app` to `/Applications` with a post-install script.
- Managed configuration: pre-seed `~/Library/Application Support/Vellum/`.
- Verify notarization and signing with `spctl -a -vv /Applications/Vellum.app`
  and `codesign --verify --deep --strict /Applications/Vellum.app` once Apple
  Developer ID credentials are configured in the release workflow.

## Network and offline considerations

- Vellum is local-first and works offline after models are installed.
- Firewall allow-list for update checks: `api.github.com`,
  `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`.
- Model downloads use Hugging Face (`huggingface.co`) and GitHub
  (`raw.githubusercontent.com`); AI translation uses your configured provider
  endpoint. An internal model mirror can be pre-seeded into the models folder.
- Proxy environment variables (`HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`) are
  honored by the HTTP stack of the underlying OS/TLS library where configured.

## Data locations

| OS | Config | Data | Cache |
| --- | --- | --- | --- |
| Linux | `~/.config/vellum/` | `~/.local/share/vellum/` | `~/.cache/vellum/` |
| Windows | `%APPDATA%\Vellum\` | `%LOCALAPPDATA%\Vellum\` | `%LOCALAPPDATA%\Vellum\cache\` |
| macOS | `~/Library/Application Support/Vellum/` | `~/Library/Application Support/Vellum/` | `~/Library/Caches/Vellum/` |

API keys are stored in the OS secret store (Keychain, Secret Service, or a
DPAPI-protected file) and are excluded from settings and profile exports.

## Support and diagnostics

Users can open **Settings → Paths & Shortcuts → Copy Diagnostics** and share
the privacy-safe report. Crash logs are local at `logs/crash.log` under the
cache directory. Security reports should follow [SECURITY.md](../SECURITY.md).
