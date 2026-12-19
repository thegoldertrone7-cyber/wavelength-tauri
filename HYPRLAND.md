# Wavelength on Hyprland

## Install from this folder
    bash scripts/build-arch.sh --install
This builds the checkout you are in. `packaging/arch/PKGBUILD` builds the matching tagged release instead.

## Moving the window
* Tiled or floating: hold SUPER and drag with the left mouse button (Hyprland's default bind).
* Floating: you can also drag the top bar or the logo.

To always open Wavelength floating, add to `hyprland.lua` (Hyprland 0.55+):

    hl.window_rule({ match = { class = ".*[Ww]avelength.*" }, float = true })

Or, in `hyprland.conf` (0.53 / 0.54):

    windowrule = float on, match:class .*[Ww]avelength.*

The title bar is hidden under Hyprland. `WL_DECORATIONS=1 wavelength` brings it back.

The installed `/usr/bin/wavelength` is a small launcher that sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` and, on NVIDIA machines, `__NV_DISABLE_EXPLICIT_SYNC=1` before WebKit starts. The real binary lives in `/usr/lib/Wavelength/wavelength`. This matters on Hyprland because an inherited environment from a terminal cannot be relied on when the app is opened from a menu.

The Theatre-mode video still works. On WebKitGTK its clock is deliberately gentler (one seek at most every two seconds, no continuous playback-rate nudges), because a queue of GStreamer seek/rate events can keep the web process busy when the window closes and trip WebKit's watchdog. If your system still hangs with video enabled, `WL_SAFE_RENDER=1 wavelength` plus turning the video off in the player is the last resort.

## If something is still wrong
* No sound: `sudo pacman -S pipewire-alsa`
* Songs fail to load: `sudo pacman -Syu yt-dlp`
* Blank or closing window: `WL_SAFE_RENDER=1 wavelength`
* To force the old rendering mode for testing, `WL_GPU=1 wavelength` disables the software-compositing fallback.
* Run `wavelength` from a terminal and keep the output.
