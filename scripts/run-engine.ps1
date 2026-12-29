$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$env:INSPECTRE_ROOT = $root
if (-not $env:INSPECTRE_PROFILE) { $env:INSPECTRE_PROFILE = "dev" }
cargo run --release --manifest-path engine/Cargo.toml
