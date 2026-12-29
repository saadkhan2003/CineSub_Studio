#!/usr/bin/env bash
set -euo pipefail

MODELS_DIR="${1:-models}"
mkdir -p "$MODELS_DIR"

TURBO_MODEL="$MODELS_DIR/ggml-large-v3-turbo-q5_0.bin"
VAD_MODEL="$MODELS_DIR/ggml-silero-v5.1.2.bin"
VOCAL_MODEL="$MODELS_DIR/Kim_Vocal_2.onnx"

if [ ! -f "$TURBO_MODEL" ]; then
  echo "Downloading Whisper Large-v3-Turbo Q5_0 (~548 MB)..."
  curl -L --fail --progress-bar \
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin" \
    -o "$TURBO_MODEL.part"
  mv "$TURBO_MODEL.part" "$TURBO_MODEL"
fi

if [ ! -f "$VAD_MODEL" ]; then
  echo "Downloading Silero VAD v5.1.2 GGML (~865 KB)..."
  curl -L --fail --progress-bar \
    "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v5.1.2.bin" \
    -o "$VAD_MODEL.part"
  mv "$VAD_MODEL.part" "$VAD_MODEL"
fi

if [ ! -f "$VOCAL_MODEL" ]; then
  echo "Downloading Kim_Vocal_2.onnx (~64 MB)..."
  curl -L --fail --progress-bar \
    "https://huggingface.co/seanghay/uvr_models/resolve/main/Kim_Vocal_2.onnx" \
    -o "$VOCAL_MODEL.part"
  mv "$VOCAL_MODEL.part" "$VOCAL_MODEL"
fi

ls -lh "$TURBO_MODEL" "$VAD_MODEL" "$VOCAL_MODEL"
