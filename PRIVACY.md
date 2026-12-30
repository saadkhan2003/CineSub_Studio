# Vellum Privacy Policy

**Last updated: 31 December 2026**

Vellum is a local-first desktop application. We do **not** operate analytics,
telemetry, advertising, or tracking services, and Vellum does not send your
media, subtitles, projects, or API keys to the Vellum project.

## Data processed on your device

| Data | Location | Purpose |
| --- | --- | --- |
| Settings and preferences | `~/.config/vellum/` (Linux), `%APPDATA%\Vellum\` (Windows), `~/Library/Application Support/Vellum/` (macOS) | Remember your configuration |
| API keys for AI providers | OS secret store (macOS Keychain, Linux Secret Service via `secret-tool`, Windows DPAPI-protected file) or a `0600` credentials file when no secret store is available | Authenticate your chosen AI provider |
| Saved projects, series memory, TM cache, models | `~/.local/share/vellum/` (Linux and equivalents on other OSes) | Preserve your work and models |
| Crash diagnostics | `~/.cache/vellum/logs/crash.log` (local only) | Help you diagnose failures; never uploaded automatically |
| Update metadata | In memory while checking/downloading | Verify and install official releases |

API keys are excluded from `settings.json` and from exported `.vellumprofile`
files.

## Network connections

Vellum contacts the network only for actions you initiate or enable:

- **Update checks and downloads:** GitHub Releases (`api.github.com`,
  `github.com`) or a custom manifest URL you configure. Signature and
  checksum metadata (`SHA256SUMS`, `SHA256SUMS.sig`, `latest.json.sig`) are
  verified before an update is offered.
- **Model, font, and FFmpeg downloads:** Hugging Face, GitHub, or other
  upstream URLs shown in **Downloads & Setup**, only when you download them.
- **AI translation/localization:** the Gemini, OpenAI, Groq, OpenRouter,
  Ollama, or custom endpoint you configure, using the text you send for
  translation.
- **URL / video import:** the URL you provide and yt-dlp's upstream service.
- **AI provider model discovery:** the endpoint you configure, when you open
  the translator or refresh models.
- **Optional live ACP providers:** local OpenCode/Codex/Antigravity processes
  if you enable them.

## Crash logs and diagnostics

Panic/crash details (timestamp, OS, app version, file/line, message) are
written locally to `crash.log`. **Copy Diagnostics** copies a privacy-safe
summary to your clipboard for support purposes. Nothing leaves your machine
unless you paste it into a support report.

## Third-party services

When you use a third-party provider or download service, that provider's
privacy policy governs its processing. You control what text/media you send.

## Children

Vellum is a professional media tool and is not directed to children under 13.

## Changes and contact

We may update this policy; material changes will be noted in the changelog.
Privacy questions: **releases@vellum.studio** or open an issue on the Vellum
GitHub repository.
