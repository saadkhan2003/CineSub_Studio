# Third-Party Notices

Vellum includes or downloads the third-party components listed below. Each
component remains under its own license. This file is provided for attribution
and compliance; it does not alter those licenses.

For the complete list of Rust crates, versions, and declared licenses, see
[THIRD_PARTY_CRATES.md](THIRD_PARTY_CRATES.md) (generated from `Cargo.lock`).

## Bundled or linked components

| Component | License | Project / source |
| --- | --- | --- |
| **Rune** (desktop UI framework) | MIT | https://github.com/anomalyco/rune |
| **whisper-rs / whisper-rs-sys** | Unlicense | https://github.com/tazz4843/whisper-rs |
| **whisper.cpp / ggml** | MIT | https://github.com/ggml-org/whisper.cpp |
| **ONNX Runtime** (`ort` bindings: MIT OR Apache-2.0) | MIT | https://github.com/microsoft/onnxruntime |
| **libass** (subtitle rendering, ISC; via system or FFmpeg) | ISC | https://github.com/libass/libass |
| **Noto Naskh Arabic** font (`assets/fonts/`) | SIL Open Font License 1.1 | https://fonts.google.com/noto/specimen/Noto+Naskh+Arabic |
| **Noto Nastaliq Urdu** font (optional download) | SIL Open Font License 1.1 | https://github.com/google/fonts/tree/main/ofl/notonastaliqurdu |
| **Rust standard library and crates** | MIT / Apache-2.0 / Unicode-3.0 and others | See [THIRD_PARTY_CRATES.md](THIRD_PARTY_CRATES.md) |

## Components downloaded at the user's request (not bundled in installers)

Vellum does not ship the following large binaries/models inside its
installers; it downloads them from their upstream sources when the user
chooses to install them in **Downloads & Setup**.

| Component | License / status | Upstream source |
| --- | --- | --- |
| **FFmpeg + FFprobe** (`BtbN/FFmpeg-Builds` GPL builds on Windows/Linux; macOS build from martin-riedl.de) | **GPLv3** for the BtbN `gpl` builds (includes x264/x265); the macOS build follows its upstream license. FFmpeg is invoked as a separate executable process, not linked into Vellum. | https://github.com/BtbN/FFmpeg-Builds · https://ffmpeg.martin-riedl.de |
| **Whisper GGML models** (`ggml-large-v3-turbo-q5_0`, `ggml-large-v3-q5_0`, `ggml-distil-large-v3`, `ggml-medium-q5_0`, `ggml-small-q5_1`) | MIT (OpenAI Whisper model weights; GGML conversion by whisper.cpp) | https://huggingface.co/ggerganov/whisper.cpp · https://huggingface.co/distil-whisper/distil-large-v3-ggml |
| **Silero VAD GGML** (`ggml-silero-v5.1.2.bin`) | MIT (Silero VAD) | https://github.com/snakers4/silero-vad |
| **Kim_Vocal_2 ONNX** vocal separation model | **Upstream license not verified by this repository.** Downloaded from a third-party mirror (`seanghay/uvr_models`). Users/companies should confirm the model's license and commercial-use terms with the upstream author before commercial use, or use their own compatible ONNX model. | https://huggingface.co/seanghay/uvr_models |
| **Jameel Noori Nastaleeq** font | **Third-party freeware/font redistribution terms vary.** Downloaded on demand from a third-party GitHub repository; verify terms before redistributing. | https://github.com/tarikrahman/jameel-noori-nastaleeq |
| **yt-dlp** (optional URL importer) | Unlicense | https://github.com/yt-dlp/yt-dlp |
| **Ollama** (optional local AI backend) | MIT | https://github.com/ollama/ollama |

## FFmpeg / GPL compliance note

The Windows and Linux FFmpeg builds downloaded by Vellum are the `gpl`
variants from `BtbN/FFmpeg-Builds`, which include GPL-only components such as
`libx264` and `libx265`. GPLv3 permits commercial use, but redistributing
FFmpeg binaries (including bundling them into your own product image or
offline installer) requires complying with GPLv3 — in particular providing the
corresponding source and license notices. Vellum downloads these builds
directly from the upstream project at the user's request and provides this
notice and upstream links. Organizations with stricter licensing policies
can install a system FFmpeg build that matches their policy, or contact the
maintainers to discuss an LGPL-only configuration.

## Optional AI and automation services

Vellum can connect to services you configure (Google Gemini, OpenAI, Groq,
OpenRouter, Ollama, OpenCode, Codex, Antigravity, or a custom endpoint). Those
services are not part of Vellum and are governed solely by your agreements
with their providers. Their names and marks belong to their respective owners.

## Trademarks

"Vellum" and the Vellum logo identify this project. Third-party product names
and logos are trademarks of their respective owners.
