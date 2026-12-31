#!/usr/bin/env bash
set -euo pipefail

MODELS_DIR="${1:-models}"
mkdir -p "$MODELS_DIR"

# Keep these source revisions and digests aligned with the managed download catalog.
function download_model {
  local name="$1" url="$2" digest="$3" staged
  if [ -f "$MODELS_DIR/$name" ]; then
    return
  fi
  staged="$(mktemp "$MODELS_DIR/.vellum-model.XXXXXX")"
  if ! (
    curl --location --fail --progress-bar "$url" -o "$staged" &&
    python3 -c '
import hashlib
import sys

with open(sys.argv[1], "rb") as model:
    if hashlib.file_digest(model, "sha256").hexdigest() != sys.argv[2]:
        raise SystemExit("Model checksum mismatch")
' "$staged" "$digest" &&
    mv -f "$staged" "$MODELS_DIR/$name"
  ); then
    rm -f "$staged"
    return 1
  fi
}

download_model ggml-large-v3-turbo-q5_0.bin \
  'https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin' \
  '394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2'
download_model ggml-silero-v5.1.2.bin \
  'https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/ggml-silero-v5.1.2.bin' \
  '29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf'
download_model Kim_Vocal_2.onnx \
  'https://huggingface.co/seanghay/uvr_models/resolve/6f4fc0cfb0717c9033ffed12471a53008f145b20/Kim_Vocal_2.onnx' \
  'ce74ef3b6a6024ce44211a07be9cf8bc6d87728cc852a68ab34eb8e58cde9c8b'

ls -lh "$MODELS_DIR/ggml-large-v3-turbo-q5_0.bin" "$MODELS_DIR/ggml-silero-v5.1.2.bin" "$MODELS_DIR/Kim_Vocal_2.onnx"
