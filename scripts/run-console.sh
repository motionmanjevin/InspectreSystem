#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/web"
exec npm run dev -- --hostname 127.0.0.1 --port 18766
