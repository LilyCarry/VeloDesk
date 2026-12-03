#!/usr/bin/env bash
set -euo pipefail

# VeloDesk Ubuntu 22.04 / 24.04 installer & build helper
echo "[VeloDesk] Installing system dependencies for Ubuntu 22.04 / 24.04..."

sudo apt-get update
if apt-cache show libwebkit2gtk-4.1-dev >/dev/null 2>&1; then
  WEBKIT_PKG="libwebkit2gtk-4.1-dev"
else
  WEBKIT_PKG="libwebkit2gtk-4.0-dev"
fi

sudo apt-get install -y \
  build-essential \
  curl \
  pkg-config \
  libssl-dev \
  libgtk-3-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  "$WEBKIT_PKG" \
  ffmpeg \
  xinput \
  xclip \
  x11-xserver-utils

# Grant non-root access to /dev/uinput for virtual keyboard & mouse injection
echo 'KERNEL=="uinput", MODE="0660", GROUP="input", OPTIONS+="static_node=uinput"' | \
  sudo tee /etc/udev/rules.d/99-velodesk-uinput.rules >/dev/null
sudo modprobe uinput || true
sudo udevadm control --reload-rules
sudo udevadm trigger /dev/uinput || true
sudo usermod -aG input "$USER" || true

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[VeloDesk] Building frontend bundle..."
pnpm --dir apps/desktop install
pnpm --dir apps/desktop build

echo "[VeloDesk] Building Rust workspace (release)..."
cargo build --workspace --release

echo "[VeloDesk] Installing binaries to /usr/local/bin..."
sudo install -m 0755 target/release/velodesk-host /usr/local/bin/velodesk-host
sudo install -m 0755 target/release/velodesk-relay /usr/local/bin/velodesk-relay
sudo install -m 0755 target/release/velodesk-desktop /usr/local/bin/velodesk-desktop

echo "[VeloDesk] Done! Re-login if group 'input' was newly added for /dev/uinput."
