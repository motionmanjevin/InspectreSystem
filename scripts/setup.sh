#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

need() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "Missing $1. $2" >&2
    exit 1
  fi
}

need ffmpeg "Install ffmpeg and make sure it is on PATH."
need cargo "Install Rust from https://rustup.rs. InSpectre needs Rust 1.92 or newer."
need node "Install Node.js 20 or newer."
need npm "Install npm with Node.js."
need curl "Install curl so the detector models can be downloaded."

rustc_version="$(rustc --version | awk '{print $2}')"
echo "Using rustc $rustc_version, node $(node --version), $(ffmpeg -version | head -n 1)"

"$root/scripts/fetch-models.sh"
(cd "$root/web" && npm install)

mkdir -p "$root/media" "$root/data/clips"
if [[ ! -f "$root/media/entrance.mp4" ]]; then
  echo
  echo "Copy the sample entrance clip to media/entrance.mp4 before starting the engine."
  echo "A live camera can be used later with INSPECTRE_SOURCE=rtsp://..."
fi

if [[ ! -f "$root/.env" ]]; then
  cp "$root/.env.example" "$root/.env"
  echo "Created .env from .env.example. Add QWEN_API_KEY there if you want incident review."
fi

echo
echo "Setup finished. Start the engine and console with:"
echo "  scripts/run-engine.sh"
echo "  scripts/run-console.sh"
