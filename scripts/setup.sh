#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

have() { command -v "$1" >/dev/null 2>&1; }

install_with_pkg() {
  local packages=("$@")
  if have apt-get; then
    if have sudo; then
      sudo apt-get update
      sudo DEBIAN_FRONTEND=noninteractive apt-get install -y "${packages[@]}"
    else
      apt-get update
      DEBIAN_FRONTEND=noninteractive apt-get install -y "${packages[@]}"
    fi
    return
  fi
  if have dnf; then
    if have sudo; then sudo dnf install -y "${packages[@]}"; else dnf install -y "${packages[@]}"; fi
    return
  fi
  if have brew; then
    brew install "${packages[@]}"
    return
  fi
  echo "Could not install: ${packages[*]}. Install them, then run this script again." >&2
  exit 1
}

if ! have curl; then
  install_with_pkg curl
fi
if ! have ffmpeg; then
  if have brew; then
    brew install ffmpeg
  else
    install_with_pkg ffmpeg
  fi
fi
if ! have cc && ! have gcc && ! have clang; then
  if have brew; then
    echo "Install the Xcode Command Line Tools with: xcode-select --install" >&2
  elif have apt-get || have dnf; then
    if have apt-get; then install_with_pkg build-essential pkg-config; else install_with_pkg gcc gcc-c++; fi
  fi
fi

if ! have cargo || ! have rustc; then
  echo "Installing Rust"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
  export PATH="$HOME/.cargo/bin:$PATH"
fi
if [[ -f "$HOME/.cargo/env" ]]; then
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi

rustc_version="$(rustc --version | awk '{print $2}')"
rustc_major="${rustc_version%%.*}"
rustc_rest="${rustc_version#*.}"
rustc_minor="${rustc_rest%%.*}"
if (( rustc_major < 1 || (rustc_major == 1 && rustc_minor < 92) )); then
  echo "Updating Rust. InSpectre needs 1.92 or newer; found $rustc_version"
  rustup update stable
fi

node_ok=0
if have node; then
  node_major="$(node --version | sed 's/^v//' | cut -d. -f1)"
  if (( node_major >= 20 )); then
    node_ok=1
  fi
fi
if (( node_ok == 0 )); then
  echo "Installing Node.js 22"
  if have brew; then
    brew install node
  elif have apt-get; then
    if have sudo; then
      curl -fsSL https://deb.nodesource.com/setup_22.x | sudo -E bash -
      sudo DEBIAN_FRONTEND=noninteractive apt-get install -y nodejs
    else
      curl -fsSL https://deb.nodesource.com/setup_22.x | bash -
      apt-get install -y nodejs
    fi
  elif have dnf; then
    install_with_pkg nodejs npm
  else
    echo "Install Node.js 20 or newer, then run this script again." >&2
    exit 1
  fi
fi

if ! have cargo || ! have rustc || ! have node || ! have npm || ! have ffmpeg || ! have curl; then
  echo "A required tool is still missing after setup." >&2
  exit 1
fi

echo "Using rustc $(rustc --version | awk '{print $2}'), node $(node --version), $(ffmpeg -version | head -n 1)"

"$root/scripts/fetch-models.sh"
(cd "$root/web" && npm install)
cargo build --release --manifest-path "$root/engine/Cargo.toml"

mkdir -p "$root/media" "$root/data/clips"
if [[ ! -f "$root/media/entrance.mp4" ]]; then
  for candidate in \
    "$HOME/Desktop/nn.mp4" \
    "$HOME/Desktop/entrance.mp4" \
    "$HOME/Downloads/nn.mp4" \
    "$HOME/Downloads/entrance.mp4" \
    "$root/nn.mp4"; do
    if [[ -f "$candidate" ]]; then
      cp "$candidate" "$root/media/entrance.mp4"
      echo "Copied sample clip from $candidate"
      break
    fi
  done
fi

if [[ ! -f "$root/.env" ]]; then
  cp "$root/.env.example" "$root/.env"
  echo "Created .env from .env.example. Add QWEN_API_KEY there if you want incident review."
fi

echo
if [[ -f "$root/media/entrance.mp4" ]]; then
  echo "Sample clip is ready at media/entrance.mp4"
else
  echo "Copy the sample entrance clip to media/entrance.mp4 before starting the engine."
  echo "A live camera can be used later with INSPECTRE_SOURCE=rtsp://..."
fi
echo
echo "Setup finished. Start the engine and console with:"
echo "  scripts/run-engine.sh"
echo "  scripts/run-console.sh"
