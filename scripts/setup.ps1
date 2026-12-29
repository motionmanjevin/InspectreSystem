$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Refresh-Path {
  $machine = [System.Environment]::GetEnvironmentVariable("Path", "Machine")
  $user = [System.Environment]::GetEnvironmentVariable("Path", "User")
  $extra = @(
    "$env:USERPROFILE\.cargo\bin",
    "$env:ProgramFiles\nodejs",
    "$env:LOCALAPPDATA\Programs\ffmpeg\bin",
    "$env:ProgramFiles\ffmpeg\bin"
  ) -join ";"
  $env:Path = "$extra;$machine;$user"
}

function Have($name) {
  return [bool](Get-Command $name -ErrorAction SilentlyContinue)
}

function Have-Linker {
  if (Have "link.exe") { return $true }
  $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
  if (-not (Test-Path $vswhere)) { return $false }
  $found = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  return [bool]$found
}

function Install-Winget($id) {
  if (-not (Have "winget")) {
    throw "Missing $id and winget is not available. Install App Installer from the Microsoft Store, then run this script again."
  }
  winget install --id $id -e --accept-package-agreements --accept-source-agreements
  Refresh-Path
}

Refresh-Path

if (-not (Have "ffmpeg")) {
  Write-Host "Installing ffmpeg"
  Install-Winget "Gyan.FFmpeg"
}
if (-not (Have "cargo") -or -not (Have "rustc")) {
  Write-Host "Installing Rust"
  Install-Winget "Rustlang.Rustup"
  rustup default stable
  Refresh-Path
}
if (-not (Have-Linker)) {
  Write-Host "Installing Visual Studio Build Tools so Rust can link"
  if (-not (Have "winget")) {
    throw "Rust needs the Microsoft C++ build tools. Install Visual Studio Build Tools with the Desktop development with C++ workload."
  }
  winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  Refresh-Path
}

$nodeOk = $false
if (Have "node") {
  $nodeMajor = [int]((node --version).TrimStart("v").Split(".")[0])
  if ($nodeMajor -ge 20) { $nodeOk = $true }
}
if (-not $nodeOk) {
  Write-Host "Installing Node.js"
  Install-Winget "OpenJS.NodeJS.LTS"
}

if (Have "rustup") {
  $rustVersion = (rustc --version).Split(" ")[1]
  $parts = $rustVersion.Split(".")
  if ([int]$parts[0] -lt 1 -or ([int]$parts[0] -eq 1 -and [int]$parts[1] -lt 92)) {
    Write-Host "Updating Rust. InSpectre needs 1.92 or newer; found $rustVersion"
    rustup update stable
  }
}

if (-not (Have "ffmpeg") -or -not (Have "cargo") -or -not (Have "node") -or -not (Have "npm")) {
  throw "A required tool is still missing. Close this terminal, open a new one, and run scripts\setup.ps1 again so PATH can refresh."
}

Write-Host "Using $(rustc --version), node $(node --version)"
& (Join-Path $PSScriptRoot "fetch-models.ps1")
Push-Location (Join-Path $root "web")
npm install
Pop-Location
cargo build --release --manifest-path (Join-Path $root "engine\Cargo.toml")

New-Item -ItemType Directory -Force -Path (Join-Path $root "media") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $root "data\clips") | Out-Null

$clip = Join-Path $root "media\entrance.mp4"
if (-not (Test-Path $clip)) {
  $candidates = @(
    (Join-Path $env:USERPROFILE "Desktop\nn.mp4"),
    (Join-Path $env:USERPROFILE "Desktop\entrance.mp4"),
    (Join-Path $env:USERPROFILE "OneDrive\Desktop\nn.mp4"),
    (Join-Path $env:USERPROFILE "OneDrive\Desktop\entrance.mp4"),
    (Join-Path $env:USERPROFILE "Downloads\nn.mp4"),
    (Join-Path $env:USERPROFILE "Downloads\entrance.mp4"),
    (Join-Path $root "nn.mp4")
  )
  foreach ($candidate in $candidates) {
    if (Test-Path $candidate) {
      Copy-Item $candidate $clip
      Write-Host "Copied sample clip from $candidate"
      break
    }
  }
}

$envFile = Join-Path $root ".env"
if (-not (Test-Path $envFile)) {
  Copy-Item (Join-Path $root ".env.example") $envFile
  Write-Host "Created .env from .env.example. Add QWEN_API_KEY there if you want incident review."
}

Write-Host ""
if (Test-Path $clip) {
  Write-Host "Sample clip is ready at media\entrance.mp4"
} else {
  Write-Host "Copy the sample entrance clip to media\entrance.mp4 before starting the engine."
  Write-Host "A live camera can be used later with INSPECTRE_SOURCE=rtsp://..."
}
Write-Host ""
Write-Host "Setup finished. Start the engine and console with:"
Write-Host "  powershell -ExecutionPolicy Bypass -File scripts\run-engine.ps1"
Write-Host "  powershell -ExecutionPolicy Bypass -File scripts\run-console.ps1"
