#!/usr/bin/env python3
"""Transcribe Vellum's isolated 16 kHz mono FLAC with Whisper Large-v3 (faster-whisper).

Designed for Kaggle GPUs (T4 / P100) and any local/cloud CUDA environment. Produces a
UTF-8 timestamped SRT ready to import back into Vellum Studio alongside the original media
for "Find Missing Speech -> Vocal Split".
"""

from __future__ import annotations

import argparse
from pathlib import Path
from typing import Iterable, List, Optional, Sequence, Tuple

AUDIO_EXTENSIONS = (".flac", ".wav", ".m4a", ".mp3", ".ogg", ".opus", ".aac")


def format_srt_timestamp(seconds: float) -> str:
    ms_total = max(0, int(round(seconds * 1000.0)))
    hours, rem = divmod(ms_total, 3_600_000)
    minutes, rem = divmod(rem, 60_000)
    secs, ms = divmod(rem, 1000)
    return f"{hours:02d}:{minutes:02d}:{secs:02d},{ms:03d}"


def discover_kaggle_inputs(root: Path = Path("/kaggle/input")) -> Tuple[Optional[Path], Optional[Path]]:
    if not root.is_dir():
        return None, None
    audio_files = sorted(
        path for path in root.rglob("*") if path.is_file() and path.suffix.lower() in AUDIO_EXTENSIONS
    )
    prompt_files = sorted(root.rglob("*.whisper-prompt.txt"))
    return (audio_files[0] if audio_files else None), (prompt_files[0] if prompt_files else None)


def load_prompt(prompt_text: Optional[str], prompt_file: Optional[Path]) -> Optional[str]:
    if prompt_text and prompt_text.strip():
        return prompt_text.strip()
    if prompt_file and prompt_file.is_file():
        content = prompt_file.read_text(encoding="utf-8").strip()
        if content:
            return content
    return None


def split_segment_by_words(
    start: float,
    end: float,
    text: str,
    words: Optional[Sequence],
    max_words: int,
) -> List[Tuple[float, float, str]]:
    cleaned = " ".join(text.strip().split())
    if not cleaned:
        return []
    if max_words <= 0 or not words or len(words) <= max_words:
        return [(start, max(end, start + 0.1), cleaned)]

    chunks: List[Tuple[float, float, str]] = []
    for i in range(0, len(words), max_words):
        group = words[i : i + max_words]
        chunk_text = " ".join(str(w.word).strip() for w in group).strip()
        if not chunk_text:
            continue
        c_start = float(group[0].start if group[0].start is not None else start)
        c_end = float(group[-1].end if group[-1].end is not None else end)
        chunks.append((c_start, max(c_end, c_start + 0.1), chunk_text))
    return chunks or [(start, max(end, start + 0.1), cleaned)]


def format_srt(cues: Iterable[Tuple[float, float, str]]) -> str:
    blocks: List[str] = []
    for idx, (start, end, text) in enumerate(cues, start=1):
        blocks.append(
            f"{idx}\n"
            f"{format_srt_timestamp(start)} --> {format_srt_timestamp(end)}\n"
            f"{text}\n"
        )
    return "\n".join(blocks)


def find_large_gaps(
    cues: Sequence[Tuple[float, float, str]],
    duration: float,
    min_gap_s: float = 3.0,
) -> List[Tuple[float, float, float]]:
    gaps: List[Tuple[float, float, float]] = []
    cursor = 0.0
    for start, end, _ in cues:
        if start - cursor >= min_gap_s:
            gaps.append((cursor, start, start - cursor))
        cursor = max(cursor, end)
    if duration > 0.0 and duration - cursor >= min_gap_s:
        gaps.append((cursor, duration, duration - cursor))
    gaps.sort(key=lambda item: item[2], reverse=True)
    return gaps


def detect_device() -> Tuple[str, str]:
    try:
        import torch  # type: ignore

        if torch.cuda.is_available():
            return "cuda", "float16"
    except Exception:
        pass
    try:
        import ctranslate2  # type: ignore

        if ctranslate2.get_cuda_device_count() > 0:
            return "cuda", "float16"
    except Exception:
        pass
    return "cpu", "int8"


def transcribe(
    audio_path: Path,
    output_srt: Path,
    model_name: str = "large-v3",
    language: Optional[str] = None,
    initial_prompt: Optional[str] = None,
    beam_size: int = 5,
    vad_filter: bool = True,
    vad_min_silence_ms: int = 400,
    max_words: int = 12,
    device: Optional[str] = None,
    compute_type: Optional[str] = None,
) -> List[Tuple[float, float, str]]:
    from faster_whisper import WhisperModel  # type: ignore

    auto_device, auto_compute = detect_device()
    chosen_device = device or auto_device
    chosen_compute = compute_type or (auto_compute if chosen_device == auto_device else ("float16" if chosen_device == "cuda" else "int8"))

    print(f"Loading Whisper '{model_name}' on {chosen_device} ({chosen_compute})...")
    model = WhisperModel(model_name, device=chosen_device, compute_type=chosen_compute)

    lang = None if not language or language.lower() == "auto" else language.lower()
    print(f"Transcribing: {audio_path}")
    print(f"Language:     {lang or 'auto-detect'}")
    print(f"Prompt chars: {len(initial_prompt) if initial_prompt else 0}")

    segments, info = model.transcribe(
        str(audio_path),
        language=lang,
        initial_prompt=initial_prompt,
        beam_size=beam_size,
        vad_filter=vad_filter,
        vad_parameters={
            "threshold": 0.35,
            "min_silence_duration_ms": vad_min_silence_ms,
            "speech_pad_ms": 200,
        }
        if vad_filter
        else None,
        condition_on_previous_text=False,
        word_timestamps=max_words > 0,
    )

    cues: List[Tuple[float, float, str]] = []
    for seg in segments:
        pieces = split_segment_by_words(
            float(seg.start),
            float(seg.end),
            seg.text,
            getattr(seg, "words", None),
            max_words,
        )
        for piece in pieces:
            cues.append(piece)
            print(
                f"[{format_srt_timestamp(piece[0])} --> {format_srt_timestamp(piece[1])}] {piece[2]}"
            )

    output_srt.parent.mkdir(parents=True, exist_ok=True)
    output_srt.write_text(format_srt(cues), encoding="utf-8")

    duration = float(getattr(info, "duration", 0.0) or 0.0)
    detected_lang = getattr(info, "language", lang or "unknown")
    gaps = find_large_gaps(cues, duration, min_gap_s=3.0)
    print(f"\nSaved {len(cues)} cues -> {output_srt}")
    print(f"Detected language: {detected_lang} | Audio duration: {duration:.1f}s")
    if gaps:
        print(f"Largest uncovered gaps ({len(gaps)} >= 3.0s) to review in Vellum Find Missing Speech:")
        for start, end, length in gaps[:10]:
            print(f"  - {format_srt_timestamp(start)} --> {format_srt_timestamp(end)} ({length:.1f}s)")
    else:
        print("No uncovered gaps >= 3.0s detected.")
    return cues


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Transcribe Vellum's isolated 16 kHz mono FLAC with Whisper Large-v3."
    )
    parser.add_argument("--audio", type=Path, help="Input FLAC/WAV/audio path (auto-detected on Kaggle)")
    parser.add_argument("--output", type=Path, help="Output .srt path")
    parser.add_argument("--model", default="large-v3", help="faster-whisper model name (default: large-v3)")
    parser.add_argument("--language", default="auto", help="ISO language code (e.g. tr, en, ar) or auto")
    parser.add_argument("--prompt", default="", help="Whisper initial_prompt text hints")
    parser.add_argument("--prompt-file", type=Path, help="Path to *.whisper-prompt.txt exported by Vellum")
    parser.add_argument("--beam-size", type=int, default=5, help="Beam size (default: 5)")
    parser.add_argument("--no-vad", action="store_true", help="Disable Silero VAD filtering")
    parser.add_argument("--vad-min-silence-ms", type=int, default=400, help="VAD min silence in ms (default: 400)")
    parser.add_argument("--max-words", type=int, default=12, help="Max words per cue using word timestamps (0 = off)")
    parser.add_argument("--device", choices=("cuda", "cpu"), help="Override device selection")
    parser.add_argument("--compute-type", help="Override faster-whisper compute_type (e.g. float16, int8)")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    auto_audio, auto_prompt = discover_kaggle_inputs()
    audio_path = args.audio or auto_audio
    if audio_path is None:
        raise SystemExit("No audio file specified and none found under /kaggle/input.")
    if not audio_path.is_file():
        raise SystemExit(f"Audio file not found: {audio_path}")

    prompt_file = args.prompt_file or auto_prompt
    initial_prompt = load_prompt(args.prompt, prompt_file)

    default_out_dir = Path("/kaggle/working") if Path("/kaggle/working").is_dir() else audio_path.parent
    stem = audio_path.stem.removesuffix(".transcription")
    output_srt = args.output or (default_out_dir / f"{stem}.srt")

    transcribe(
        audio_path=audio_path,
        output_srt=output_srt,
        model_name=args.model,
        language=args.language,
        initial_prompt=initial_prompt,
        beam_size=args.beam_size,
        vad_filter=not args.no_vad,
        vad_min_silence_ms=args.vad_min_silence_ms,
        max_words=args.max_words,
        device=args.device,
        compute_type=args.compute_type,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
