# Install or Upgrade Vellum

Vellum installers are available from [GitHub Releases](https://github.com/saadkhan2003/Vellum/releases/latest). Version 2.0.4 is the latest release. Version 2.0.1 was the first published release under the Vellum name; earlier installers are listed as CineSub Studio.

## Linux x86_64

- For Debian or Ubuntu, run `sudo apt install ./vellum_2.0.4_amd64.deb` from the download folder. Open Vellum from the app menu.
- For the AppImage, run `chmod +x Vellum-2.0.4-x86_64.AppImage`, then launch it with `./Vellum-2.0.4-x86_64.AppImage`.
- For the portable archive, extract it and run `./bin/vellum` from the extracted folder. Run `./scripts/install-desktop.sh` if you want an app menu entry.

## Windows x64

Open `Vellum-2.0.4-windows-x86_64-setup.exe` for the installed version. For the portable version, extract `Vellum-2.0.4-windows-x86_64-portable.zip` and open `vellum.exe` inside it. Keep the extracted `assets` folder alongside the executable.

## macOS Apple Silicon

Open `Vellum-2.0.4-macos-arm64.dmg` and drag Vellum into Applications. If macOS reports a signing issue, consult the [release signing guide](SIGNING.md) for the signing and notarization setup.

## First launch and upgrades

Open **Downloads & Setup** to install the Whisper model and other components required by your workflow. For AI localization, configure a local or hosted provider in **Settings → Translation**.

When upgrading from CineSub Studio, Vellum looks for settings, glossaries, saved projects, series memory, and models in the legacy storage folders. It skips files that already exist in the new location. You can also import a legacy `.cinesubprofile` or `.diziprofile` from Settings. Keep a backup of important projects before upgrading.

## Verify a download

Compare the file’s SHA-256 hash with the entry for its exact filename in the release’s `SHA256SUMS` asset. Use `sha256sum <file>` on Linux, `shasum -a 256 <file>` on macOS, or `Get-FileHash -Algorithm SHA256 <file>` in Windows PowerShell.
