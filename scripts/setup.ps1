$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Need($name, $hint) {
  if (-not (Get-Command $name -ErrorAction SilentlyContinue)) {
    throw "Missing $name. $hint"
  }
}

Need ffmpeg "Install ffmpeg and make sure it is on PATH."
Need cargo "Install Rust from https://rustup.rs. InSpectre needs Rust 1.92 or newer."
Need node "Install Node.js 20 or newer."
Need npm "Install npm with Node.js."

Write-Host "Using $(rustc --version), node $(node --version)"
& (Join-Path $PSScriptRoot "fetch-models.ps1")
Push-Location (Join-Path $root "web")
npm install
Pop-Location

New-Item -ItemType Directory -Force -Path (Join-Path $root "media") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $root "data\clips") | Out-Null

if (-not (Test-Path (Join-Path $root "media\entrance.mp4"))) {
  Write-Host ""
  Write-Host "Copy the sample entrance clip to media\entrance.mp4 before starting the engine."
  Write-Host "A live camera can be used later with INSPECTRE_SOURCE=rtsp://..."
}

$envFile = Join-Path $root ".env"
if (-not (Test-Path $envFile)) {
  Copy-Item (Join-Path $root ".env.example") $envFile
  Write-Host "Created .env from .env.example. Add QWEN_API_KEY there if you want incident review."
}

Write-Host ""
Write-Host "Setup finished. Start the engine and console with:"
Write-Host "  powershell -File scripts\run-engine.ps1"
Write-Host "  powershell -File scripts\run-console.ps1"
