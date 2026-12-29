#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
export INSPECTRE_ROOT="$root"
export INSPECTRE_PROFILE="${INSPECTRE_PROFILE:-dev}"
exec cargo run --release --manifest-path engine/Cargo.toml
