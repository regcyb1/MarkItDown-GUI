#!/usr/bin/env bash
# Fetch the ocrs OCR models into models/ (one time, at development/build time).
# DocDrop never downloads anything at runtime; these files are bundled with the app.
set -euo pipefail
cd "$(dirname "$0")/.."
BASE="https://ocrs-models.s3-accelerate.amazonaws.com"
mkdir -p models
fetch() { # name sha256
  local f="models/$1"
  if [ -f "$f" ] && echo "$2  $f" | shasum -a 256 -c --status; then echo "ok   $f"; return; fi
  curl -sSfL "$BASE/$1" -o "$f.part"
  echo "$2  $f.part" | shasum -a 256 -c --status || { rm -f "$f.part"; echo "checksum mismatch for $1" >&2; exit 1; }
  mv "$f.part" "$f"; echo "got  $f"
}
fetch text-detection.onnx   a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe
fetch text-recognition.onnx 86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5
