$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$models = Join-Path $root "models"
New-Item -ItemType Directory -Force -Path $models | Out-Null

function Fetch($dest, $url) {
  if ((Test-Path $dest) -and ((Get-Item $dest).Length -gt 0)) {
    Write-Host "Already present: $dest"
    return
  }
  $partial = "$dest.partial"
  Invoke-WebRequest -Uri $url -OutFile $partial
  Move-Item -Force $partial $dest
}

Fetch (Join-Path $models "yolox_tiny.onnx") "https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_tiny.onnx"
Fetch (Join-Path $models "dfine_crowd.onnx") "https://huggingface.co/obendidi/dfine-s-crowd-ONNX/resolve/main/onnx/model.onnx"
Write-Host "Models saved in $models"
