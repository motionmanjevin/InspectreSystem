$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$models = Join-Path $root "models"
New-Item -ItemType Directory -Force -Path $models | Out-Null

Invoke-WebRequest -Uri "https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_tiny.onnx" -OutFile (Join-Path $models "yolox_tiny.onnx")
Invoke-WebRequest -Uri "https://huggingface.co/obendidi/dfine-s-crowd-ONNX/resolve/main/onnx/model.onnx" -OutFile (Join-Path $models "dfine_crowd.onnx")

Write-Host "Models saved in $models"
