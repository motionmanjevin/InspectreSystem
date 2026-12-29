#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$root/models"

fetch() {
  local dest="$1"
  local url="$2"
  if [[ -s "$dest" ]]; then
    echo "Already present: $dest"
    return
  fi
  curl -fsSL -L -o "$dest.partial" "$url"
  mv "$dest.partial" "$dest"
}

fetch "$root/models/yolox_tiny.onnx" \
  "https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_tiny.onnx"
fetch "$root/models/dfine_crowd.onnx" \
  "https://huggingface.co/obendidi/dfine-s-crowd-ONNX/resolve/main/onnx/model.onnx"
echo "Models saved in $root/models"
