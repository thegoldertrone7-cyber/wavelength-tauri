#!/usr/bin/env bash
# Wavelength launcher for Linux.
#
# WebKitGTK reads these variables before the first web process starts, so setting them inside the
# Rust process is sometimes too late. Hyprland plus NVIDIA is the case where that matters most.
set -eu

# If a stale launch wrapper set WAVELENGTH_BIN to itself, ignore it.
if [ "${WAVELENGTH_BIN:-}" = "/usr/bin/wavelength" ]; then
  unset WAVELENGTH_BIN
fi

if [ -z "${WEBKIT_DISABLE_DMABUF_RENDERER:-}" ]; then
  export WEBKIT_DISABLE_DMABUF_RENDERER=1
fi

if [ -z "${__NV_DISABLE_EXPLICIT_SYNC:-}" ] && [ -r /proc/driver/nvidia/version ]; then
  export __NV_DISABLE_EXPLICIT_SYNC=1
fi

# WL_SAFE_RENDER=1 disables WebKit compositing as a last resort. It fixes blank or crashing
# windows but stops the full-screen themed video from drawing, so it stays opt-in.
if [ -n "${WL_SAFE_RENDER:-}" ] && [ -z "${WL_GPU:-}" ] && [ -z "${WEBKIT_DISABLE_COMPOSITING_MODE:-}" ]; then
  export WEBKIT_DISABLE_COMPOSITING_MODE=1
fi

BIN="${WAVELENGTH_BIN:-/usr/lib/Wavelength/wavelength}"
if [ ! -x "$BIN" ] && [ -x /usr/bin/wavelength-real ]; then
  BIN=/usr/bin/wavelength-real
fi
exec "$BIN" "$@"
