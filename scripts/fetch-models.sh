#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$root/models"
curl -fsSL -o "$root/models/yolox_tiny.onnx" \
  https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_tiny.onnx
curl -fsSL -L -o "$root/models/dfine_crowd.onnx" \
  https://huggingface.co/obendidi/dfine-s-crowd-ONNX/resolve/main/onnx/model.onnx
echo "Models saved in $root/models"
echo "YOLOX-s is optional: https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_s.onnx"
