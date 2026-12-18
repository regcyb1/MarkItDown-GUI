#!/usr/bin/env bash
# Regenerate fixtures/golden/<format>/<name>.md with Python MarkItDown (the reference).
# Needs: pip install 'markitdown[all]'  (or: uv tool install 'markitdown[all]')
set -euo pipefail
cd "$(dirname "$0")/.."
command -v markitdown >/dev/null || { echo "markitdown not found on PATH" >&2; exit 1; }
echo "Using $(markitdown --version)"
for f in fixtures/*/*.*; do
  fmt=$(basename "$(dirname "$f")")
  [ "$fmt" = golden ] && continue
  out="fixtures/golden/$fmt/$(basename "${f%.*}").md"
  mkdir -p "$(dirname "$out")"
  markitdown "$f" > "$out"
  echo "$f -> $out"
done
