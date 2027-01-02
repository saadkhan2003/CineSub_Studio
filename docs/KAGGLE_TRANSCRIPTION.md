# Kaggle / External Whisper Large-v3 Workflow

Use this workflow when you want to run **Whisper Large-v3** on a cloud GPU (such as Kaggle T4/P100) while keeping Vellum's vocal isolation, glossary accuracy, and gap-rescue review.

## 1. Export isolated audio & glossary prompt

From **Vellum Studio**:
1. Open the original video or audio file in **Studio** and select your series preset (or custom Series Bible).
2. Click **Export Audio** beside **Transcribe**.
3. Vellum writes two files into a new sibling folder (`<stem>-transcription-audio-XXXX/`):
   - `<stem>.transcription.flac` — full-timeline 16 kHz mono FLAC (Kim Vocal 2 isolated, low rumble removed, loudness-leveled)
   - `<stem>.whisper-prompt.txt` — deduplicated glossary, custom terms, and Living Series Memory names (when configured)
4. Click **Show Folder** (or **Copy Prompt** to paste into Kaggle directly). You can also copy the prompt anytime from **Glossaries → Copy Prompt**.

From **`vellum-cli`**:
```bash
vellum-cli export-audio episode.mp4 --series kurulus-osman --write-prompt
# Export only the prompt text (stdout or file):
vellum-cli export-prompt --series kurulus-osman -o episode.whisper-prompt.txt
# Run full-clip Kim_Vocal_2 locally via CLI (matches Studio's Full Vocals mode):
vellum-cli run episode.mp4 --vocal-mode full-vocals --source-language tr
```

## 2. Transcribe on Kaggle (or any CUDA machine)

- **Notebook:** upload [`scripts/kaggle/vellum_whisper_large_v3.ipynb`](../scripts/kaggle/vellum_whisper_large_v3.ipynb) to Kaggle, enable a GPU accelerator (**T4 x2** or **P100**), attach a private dataset containing `*.transcription.flac` (and optional `*.whisper-prompt.txt`), and **Run All**.
- **Script:** run [`scripts/kaggle/transcribe_large_v3.py`](../scripts/kaggle/transcribe_large_v3.py) directly:
  ```bash
  pip install faster-whisper
  python3 scripts/kaggle/transcribe_large_v3.py \
    --audio ep01.transcription.flac \
    --prompt-file ep01.whisper-prompt.txt \
    --language tr \
    --output ep01.srt
  ```

Both the notebook and script use `condition_on_previous_text=False` to reduce hallucination loops, auto-split long cues with word timestamps, and print the largest uncovered gaps (`>= 3s`).

## 3. Re-import into Vellum Studio & rescue missing speech

1. Download the generated `.srt` from Kaggle (`/kaggle/working/<stem>.srt`).
2. Open it in **Vellum Studio** alongside the **original media** (keep your video/audio loaded or use **Add Video** on a subtitle-only project).
3. Run **Find Missing Speech** with **Vocal Split** enabled to catch any remaining quiet dialogue, whispers, or singing gaps before translating, proofreading, and exporting.
