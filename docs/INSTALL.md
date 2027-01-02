# Install or Upgrade Vellum

Vellum installers are available from [GitHub Releases](https://github.com/saadkhan2003/Vellum/releases/latest). Version 2.1.0 is the latest release. Version 2.0.1 was the first published release under the Vellum name; earlier installers are listed as CineSub Studio.

## Linux x86_64

- For Debian or Ubuntu, run `sudo apt install ./vellum_2.1.0_amd64.deb` from the download folder. Open Vellum from the app menu.
- For the AppImage, run `chmod +x Vellum-2.1.0-x86_64.AppImage`, then launch it with `./Vellum-2.1.0-x86_64.AppImage`.
- For the portable archive, extract it and run `./bin/vellum` from the extracted folder. Run `./scripts/install-desktop.sh` if you want an app menu entry.

## Windows x64

Open `Vellum-2.1.0-windows-x86_64-setup.exe` for the installed version. For the portable version, extract `Vellum-2.1.0-windows-x86_64-portable.zip` and open `vellum.exe` inside it. Keep the extracted `assets` folder alongside the executable.

## macOS Apple Silicon

Open `Vellum-2.1.0-macos-arm64.dmg` and drag Vellum into Applications. New tagged releases require Windows Authenticode and Apple Developer ID signatures and notarization. For development packages, see the [release signing guide](SIGNING.md).

## First launch and upgrades

Open **Downloads & Setup** to install the Whisper model and other components required by your workflow. For AI localization, configure a local or hosted provider in **Settings → Translation**.

When upgrading from CineSub Studio, Vellum looks for settings, glossaries, saved projects, series memory, and models in the legacy storage folders. It skips files that already exist in the new location. You can also import a legacy `.cinesubprofile` or `.diziprofile` from Settings. Keep a backup of important projects before upgrading.

## Open or create a project

Vellum starts in a compact **Projects** window. Search or filter the library, sort by name or last update, and double-click a project to open it. Use **Recover draft** for newer work, **Open Project** to find a saved project by its source file, or **Locate file** to reconnect an existing project after moving its source.

Choose **New Project** to give it an optional name and select a local video, audio, or subtitle file, choose a folder, or import from a link. The same window expands into Studio when the project opens. **Downloads & Setup** is available from the startup window.

With a subtitle-only project open in Studio, click **Add Video** and choose
the video. Vellum saves a video-backed copy with your current cue edits,
translations, timing, and project settings. A previously saved subtitle-only
project stays in Projects. Choose a video that has no Vellum project or
recovery draft.

Use **Open Folder** in the Studio header, or drop a folder onto the window.
Vellum scans subfolders and skips hidden entries, `Processed`, and Vellum output
folders. A folder with one episode loads matching subtitles into a new project
after you confirm the media. For example, `Video/Episode 01.mp4` pairs with
`Subs/Episode 01.srt` or a single match like `Subs/Episode 01.ur.srt`. If several
subtitles are equally good matches, use **Subs** to pick the track you want.
Saved projects and recovery drafts retain their own cues.

Folders with multiple episodes go to Batch Queue. A subtitle-only folder
opens its first file when no media project is active. With media open in
Studio, a folder with several subtitles must have a single best match for the
current media. Use **+ Folder** or drop a folder into Batch Queue to add its
media files directly.

For a new local video, the startup window first asks whether to **Use Original Video** or **Extract Audio Only**. Extraction creates a separate FLAC file in Vellum’s app data folder and keeps the original video intact. Local audio files and saved projects open directly in Studio.

To import a link you have permission to use, choose **Import from Link** in Projects and paste it there. Select **Audio only** or a **Video with audio** quality before choosing **Download & Open**. Use **Install verified yt-dlp** in the import screen if the downloader is missing, or **Update verified yt-dlp** if YouTube changes and imports start failing. The update fetches the latest official release and verifies its published SHA-256 checksum before replacing the installed build. Public YouTube links use a signed-out session by default with Node.js 22+ or Deno 2.3+ and the upstream EJS solver. If a link requires sign-in, choose an installed browser under **YouTube cookies** where you already use YouTube. The picker defaults to **Off**. Audio extraction and merging use FFmpeg. Completed downloads go to your Downloads folder.

## Transcription speed

Use **Smart Auto** for dialogue mixed with music or noise. It runs Whisper
first and rescues uncovered audio gaps with vocal isolation when needed.
**Full Vocals** runs isolation across the clip. Isolation uses the CPU, while
Whisper can run on the GPU.

To prepare audio for an external transcriber, open the original media in
**Studio** and choose **Export Audio** beside **Transcribe**. Vellum isolates
vocals with Kim Vocal 2, removes low rumble, levels the vocals, and saves a
16 kHz mono FLAC (plus a `*.whisper-prompt.txt` glossary hint file when terms
are configured) in a new folder beside the source. Use **Show Folder** to find
the files or **Copy Prompt** to copy the character and glossary hints. The
export retains the original timeline, including quiet gaps, and finishes before
local transcription. To run Whisper Large-v3 on a Kaggle GPU, follow the
[Kaggle transcription guide](KAGGLE_TRANSCRIPTION.md). When you have the
resulting SRT, open it in Studio with the original media still loaded. Use
**Find Missing Speech** to review and rescue gaps before translating or
publishing.

The CLI provides matching commands:
- `vellum-cli run <media> --vocal-mode full-vocals` (or `smart-auto` / `fast-gpu`)
- `vellum-cli export-audio <media> --series <preset> --write-prompt`
- `vellum-cli export-prompt --series <preset>` (copy or write Whisper `initial_prompt` hints)

When the whole clip is spoken in one language, use **Settings → Whisper →
Source Audio Language** to skip automatic language detection. Keep **Auto** for clips
with dialogue or recitation in more than one language. In the CLI, the equivalent
setting is `--source-language tr` for Turkish or `--source-language auto` for
automatic detection. The CLI reports main Whisper time and Smart Auto gap rescue
time separately.

## Verify a download

Compare the file’s SHA-256 hash with the entry for its exact filename in the release’s `SHA256SUMS` asset. Use `sha256sum <file>` on Linux, `shasum -a 256 <file>` on macOS, or `Get-FileHash -Algorithm SHA256 <file>` in Windows PowerShell.

For stronger verification, check the Ed25519 signature on `SHA256SUMS` (`SHA256SUMS.sig`), the Linux GPG signatures (`SHA256SUMS.asc`, `*.deb.asc`), and the GitHub SLSA provenance attestations. The exact commands and the release public key are in the [release verification guide](RELEASE_VERIFICATION.md). The in-app updater verifies the signed metadata and the SHA-256 digest automatically and refuses updates without them.

## Managed deployment

For silent Windows installs, Intune/SCCM, Linux fleet package deployment, pre-seeded settings, and proxy/offline guidance, see the [deployment guide](DEPLOYMENT.md).

### Recover an unsaved edit

After a crash, open **Projects** and choose **Restore Session** when a newer
draft is available. Vellum keeps the permanent save separate from the draft.
Choose **Save** to keep the recovered work, or **Discard Draft** if you prefer
the last permanent save. Drafts are temporary and follow the configured
retention period.

**Save** stores the Vellum project and settings. Use **Export & Burn** to write
subtitle files. Exporting creates an output file while any remaining project
edits stay available to save.


### Edit subtitle styles and export

**ASSA Designer** shares a preview across five tabs. Use **Typography** for
fonts and text styling, **Layout** for line lengths, margins and alignment,
**Effects** for color, background boxes, shadows and motion, **Styles** for
presets and templates, and **Logo** for watermark controls and backing plates.
Press Tab or Shift+Tab to cycle through tabs when the canvas has focus.
**Export Styled .ASS** exports subtitle events with their current style.
Use **Export .ASS** in Styles to export a reusable style template.

Single-project transcription loads cues into Studio without writing subtitle
sidecars beside the media. Save the project to keep the transcription, and
export subtitle files when you need them.

Automatic outputs go into their own new folder beside the source, named with
the source stem and purpose (`translated`, `proofread`, `multilang`, `split`,
`export`, `batch`, or `auto`). AI translation and proofreading, subtitle
splitting, track export, Multi-Language Localization, Batch Queue items, and
Full Auto renders each use a new folder, so existing files such as
`{stem}.srt`, `{stem}.{lang}.srt`, and `{stem}.tr-{lang}.srt` are never
overwritten. Failed or cancelled automatic renders remove the empty output
folder. Select **Files** in a completed queue row to open its folder. Watch
Folder scans subfolders while skipping hidden folders, `Processed`, and Vellum
output folders. Explicit **Save As** subtitle exports and video exports remain
user-directed and use the filename and folder you choose.

Choose the subtitle track before exporting video. **Soft-Sub MP4** embeds one
selectable track. **Bilingual** places both languages in that track, and
**Translated Only** skips untranslated cues. **Render MP4** burns text into
the video. A player may still open a matching subtitle file next to a render.
