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

## If something is still wrong
* No sound: `sudo pacman -S pipewire-alsa`
* Songs fail to load: `sudo pacman -Syu yt-dlp`
* Blank or closing window: `WL_SAFE_RENDER=1 wavelength`
* Run `wavelength` from a terminal and keep the output.
