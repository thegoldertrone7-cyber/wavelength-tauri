#!/usr/bin/env bash
# Build a pacman package (.pkg.tar.zst) of Wavelength from this checkout.
#
#   bash scripts/build-arch.sh            # build only  -> dist/wavelength-<version>-<rel>-<arch>.pkg.tar.zst
#   bash scripts/build-arch.sh --install  # build, then install it with pacman (asks for sudo)
#
# Runs on Arch Linux and Arch-based systems (Manjaro, EndeavourOS, CachyOS, Garuda ...). makepkg refuses to run as root.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT/packaging/arch"

if ! command -v makepkg >/dev/null 2>&1; then
  echo "makepkg was not found. This script is for Arch Linux and Arch-based systems." >&2
  echo "On other Linux systems use: npm run build   or   bash scripts/build-flatpak.sh" >&2
  exit 1
fi
if [ "$(id -u)" = "0" ]; then
  echo "makepkg will not run as root. Run this script as a normal user." >&2
  exit 1
fi

# --syncdeps installs webkit2gtk-4.1, gtk3, alsa-lib, yt-dlp, ffmpeg ... and the Rust toolchain if they are missing.
ARGS=(-p PKGBUILD.local --syncdeps --needed --noconfirm --force)
if [ "${1:-}" = "--install" ]; then ARGS+=(--install); fi
PKGDEST="$ROOT/dist" makepkg "${ARGS[@]}"

echo
ls -1 "$ROOT"/dist/wavelength-*.pkg.tar.zst 2>/dev/null || true
