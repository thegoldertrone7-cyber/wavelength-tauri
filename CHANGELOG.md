# Changelog

## Unreleased

**Linux stability**
- The Arch package now installs a launcher that sets WebKitGTK's safe-render variables before the web process starts, so Hyprland/NVIDIA sessions get the same protection regardless of how the app is opened.
- The MPRIS/media-control thread no longer panics when the D-Bus name is already taken or the session bus is briefly unavailable; it falls back to a private bus name and keeps playing.
- WebKit's watchdog abort from GStreamer during video close is addressed without removing Theatre mode: on WebKitGTK the video clock seeks at most once every two seconds, skips continuous playback-rate changes, and tears the pipeline down early on page hide. Cover art and stream stall handling are also more resilient on the Linux webview.

## 3.0.1

**Sync alpha 2 — new engine groundwork**
- **A new encrypted sync engine is in the source tree.** `wl-sync/` is a standalone Rust crate that pairs two devices
  with a single-use 10-minute ticket and syncs likes, history and playlists over iroh QUIC, encrypted end to end with
  per-device keys.
- **Conflicts resolve per item.** Every item carries a version vector and a hybrid logical clock, so the newest edit
  wins without a conflict screen, and a batch either applies completely or can simply be retried.
- This engine is **experimental and not wired into the app yet**. The existing LAN host/join/merge flow in Settings is
  unchanged, and the phone still uses the same sync screen. There is no Android build, mDNS discovery or in-app UI for
  the new engine in this release.

## 3.0.0

**Sync alpha 1**
- **Merge works in both directions.** On a desktop guest, Merge now takes the host's new songs and playlists into this
  library and then sends the combined library back, instead of only pulling.
- **The merge preview lists what will be added.** Playlists, songs, liked songs and history are shown by name rather than
  as four counts, so you can see what a merge will do before accepting it.
- **A shared playlist keeps both sides.** When the same playlist exists on both devices, songs added on either side are
  kept instead of the host copy winning outright.
- **One merge implementation.** Host and guest use the same Rust code, with tests for duplicate items and merging twice.
- **Stopping closes the door.** Sync requests are refused unless this device is actively hosting with a code, so Stop
  no longer leaves the library readable.
- **Pairing codes are random.** The eight-character code now comes from the operating system's secure random source
  instead of the clock and process id.
- This is alpha 1 and still additive: there are no deletion tombstones yet, a merge can restore something removed on one
  device, and the LAN connection is plain HTTP. Keep a backup before the first merge.

**Arch Linux and Hyprland**
- **Hyprland windows fit their tile.** Under Hyprland the window opens without a title bar and with a small minimum size
  instead of being forced to a desktop-sized window. Drag it with SUPER and the left mouse button, or start it with
  `WL_DECORATIONS=1 wavelength` to bring the title bar back. See `HYPRLAND.md`.
- **Arch audio.** The package now recommends `pipewire-alsa` for output and keeps `pipewire-pulse` for PulseAudio apps.
  If PipeWire starts after Wavelength, the player retries the output device instead of staying silent; a missing device
  now reports "No audio output device" rather than spinning forever.
- **NVIDIA on Wayland.** Wavelength disables NVIDIA's explicit sync for its WebKitGTK window, a known cause of freezes
  and crashes on Wayland.
- **Cover art is cached by the core.** On Linux the webview asks the Rust core for YouTube and Spotify artwork, which
  downloads each picture once and caches it, instead of reaching the image hosts itself.

**Playback and reliability**
- **Downloads cannot hang the player.** `yt-dlp` runs with a timeout and both output pipes are drained, so a stalled
  download or a full pipe no longer leaves a song loading forever.
- **Stall recovery waits for the download.** A track that is still loading is no longer restarted by the stall timer.
- **Leaner native audio.** The spectrum is not polled while it is busy or nothing is playing, warmed stream addresses
  are skipped by the native engine, and system-media polling cannot overlap itself.
- **Linux lite mode** turns off the decorative playing animations on software-rendered webviews.

## 2.10.1

**Playback**
- **Gapless hand-offs are reliable.** Preparing the next song can no longer attach the wrong stream, or start it after you
  have skipped, paused or changed the queue while it was being fetched.
- **Android audio.** The player ignores player status that still describes the previous track and stops polling when a
  stream fails, so stale state no longer ends a new song or marks it broken.
- **A new song starts cleanly.** The desktop engine releases the previous song's player before the next file is prepared,
  so an empty queue is no longer read as the new song having finished.

**Theatre**
- The video notice is click-through and clears itself after a few seconds, so it cannot block the player on touch
  screens; the video toggle is hidden on platforms without video (Android).

**Editing**
- **Intro and ending.** Edit song now has "Intro: start the song at" and "Ending: stop the song at" fields, written as
  m:ss. Playback starts at the intro and stops when it reaches the ending; seeking past the ending still plays the rest.
- Use current time fills either field from the playhead, and Reset intro or Reset ending clears one on its own.
- Settings → Edited song details now lists and resets intros and endings together with titles, artists and covers,
  including a Reset one kind row.

## 2.10.0

**Theatre mode**
- The full-screen player is now a **Theatre**: the music video or blurred cover fills the window behind a 3D glass scene
  with a large clock, the upcoming queue on the left, synced lyrics on the right, and the cover plus transport controls
  in the centre. Everything tilts gently toward the mouse and the controls fade away while the music plays.
- The layout is built on a grid that scales with the window, so it stays on screen on small, short and unusually shaped
  displays; the least important panels drop away first.
- **Video is remembered and cached.** Theatre keeps the picture in sync with the audio, remembers whether you left video
  on, and downloads the picture once into the local cache instead of handing the webview a short-lived YouTube URL.
  Seeking works through HTTP Range requests, and the cache keeps the ten most recent videos.
- **3D tilt** and **lyrics in Theatre** can be turned off in Settings, and Reduce Motion turns the tilt off everywhere.
- The visualizer now sits along the bottom of Theatre mode, with Small, Medium and Large sizes; the old "full screen"
  visualizer size is retired.

**Windows**
- **Window fits the screen.** Wavelength now opens at a size that fits the usable area of the primary display, and starts
  maximised on smaller or scaled displays, so the player bar and page bottoms are no longer pushed off-screen.

**Linux**
- **Arch Linux support.** Arch, Manjaro, EndeavourOS, CachyOS and other pacman distributions can build and install the
  new `PKGBUILD` (or use the AUR). The updater recognises a pacman-managed install and explains how to update it instead
  of trying to replace a package-owned binary.
- Theatre's video error message now names the exact GStreamer packages for Arch and Debian/Ubuntu.

## 2.9.9

**Windows 11**
- **Full-screen player resolution.** The cover now loads YouTube's 1280x720 image instead of the 320x180 list thumbnail
  (falling back to the small one when none exists), the full-screen visualizer draws at the screen's real pixel density,
  and it redraws when the window moves to another monitor or Windows display scaling changes.
- **Thumbnail rendering.** Only the first screenful of rows and tiles animates, off-screen rows are skipped by layout and
  paint (`content-visibility`), covers are contained, and the closed full-screen player is hidden so its two large blur
  layers are no longer kept alive.

**Linux**
- **Device sync.** The host address now skips Docker/VM/container bridges (docker0, virbr0, veth, ...) and prefers a real
  Wi-Fi or Ethernet address, so phones are given a reachable URL. A failed bind of the sync or discovery port is logged to
  `wavelength.log` and no longer leaves hosting stuck "on" until the app restarts.
- **Video.** Software compositing is no longer forced (it prevents WebKitGTK from drawing `<video>`); set
  `WL_SAFE_RENDER=1` to bring it back. The AppImage now bundles the GStreamer media framework. The player asks for WebM
  first when H.264 is unavailable and logs the real decoder error.
- **Updater.** `.deb`/`.rpm` installs and AppImages in a read-only folder now say so up front and link the installer
  instead of downloading a bundle that cannot be installed. Update errors are written to `wavelength.log`.

**Quality of life**
- Settings → Playback → **Volume step** (1, 2, 5, 10 or 20%) for the arrow keys and mouse wheel.
- Import now lists **which songs could not be found** on YouTube.
- "Spotify import" is now just **Import**.
- **Custom CSS** moved into Appearance.
- **Playlists can be moved into other playlists** (Move button on a playlist). Nested playlists show indented in the
  sidebar and inside their parent; deleting a parent moves its playlists up a level.

## 2.9.8

- **Windows no longer needs winget installs.** The app downloads yt-dlp, ffmpeg and ffprobe itself on first start
  (into its data folder), keeps yt-dlp up to date, and shows setup progress and a retry button in the banner.
  Also fixed on Windows: tool lookup (PATH was split on `:` and `.exe` was never tried), the default Music folder
  (used `HOME`, which Windows does not set), and the console windows that flashed whenever a helper program ran.

## 2.9.7

- **Amazon Music import.** Import → Amazon Music playlist takes a CSV, TSV, TXT, JSON or M3U export (from a playlist
  converter) by file picker or drag and drop, reads header columns (Track name, Artist, Album, Duration), and has no
  100-song cap. Songs are matched on YouTube in the background. Pasting spreadsheet rows works too.
- **Song details menu.** Each field has its own reset (title, artist, image) plus Restore all, and a lyrics transcript
  box: plain text, or lines with [mm:ss.xx] stamps that scroll in time. Settings keeps one "Reset all edits".
- **Windows 11.** Media keys and the Windows media overlay now work (system media controls through souvlaki, MPRIS on
  Linux), the title bar follows the app's light/dark mode, no white flash on start, timers are no longer throttled
  when the window is minimised, and the Windows 11 style is lighter (no stacked blur), with a selection pill,
  focus ring and Fluent scrollbars. Windows opens in the Windows 11 style once; any other style stays if chosen.
- **Android.** Fixed songs skipping on the phone: the Android build now uses real HTML audio elements instead of the
  desktop-only native-audio element, and ships a newer NewPipeExtractor. Also adds a clearer error when YouTube playback
  fails and an opt-in "Backup playback servers" setting that asks a public Piped server for the audio.

- **Reset edited song details.** Settings → Edited song details resets edited titles, artists or cover art on their
  own, or everything at once. Resets restore the stored originals everywhere the song appears and can be undone.
- **Visualizer (desktop).** The spectrum is scaled like the browser analyser instead of pinning at full height, the
  bass end no longer collapses into a few identical bars, readings arrive about 22 times a second and are eased at
  the frame rate, the waveform styles use the real output samples, and a webview without Web Audio now falls back to
  the engine's data instead of showing a flat line.

- **Smarter recap artists.** Songs are split into their individual artists, so "Hazbin Hotel, Blake Roman" counts for
  Hazbin Hotel and for Blake Roman, and no combined row appears next to Blake Roman. Variants (Cast, Topic, VEVO,
  accents) fold together, so twenty Hazbin Hotel songs with twenty different singers are one Hazbin Hotel.
- **Recap sync.** Listening now merges per device on the client as well, devices that have not played still receive
  the others' listening, paired devices re-sync every few minutes and when the recap opens, and the recap shows which
  devices it includes with a Sync now button.
- **Themed video in the full-screen player.** A Video button shows the song's video in a frame that takes the theme's
  colours, dots and corner shape. Sound stays on the audio engine; the picture follows its clock.
- **Linux playlists.** Software compositing is now the default on Linux (`WL_GPU=1` restores acceleration), playlist
  highlighting no longer re-sorts the list once per row, and a crash guard turns on Safe playlist mode (text only) if
  the app ever closes while opening a playlist.
- **Updater.** Install and restart now report real errors instead of doing nothing, show download progress, offer
  "Update and restart", handle Flatpak (which cannot self-update), and the installer link points at the right repo.

## 2.9.4

- **Fixed a startup/page-open failure on macOS.** A missing `*/` in the router section of the page script commented out
  the route state declaration, so WebKit reported “This page could not be opened. Can't find variable:routeTok”.
  The header is closed again and a regression test guards it. Everything else in 2.9.3 is unchanged.

## 2.9.3

This release brings the features that were being prepared for 2.10.0 onto the hardened 2.9.2 base, so none of
the reliability fixes from 2.9.1 and 2.9.2 are lost. Better lyrics across four databases, in-game lyrics,
smoother Linux playlists, and an opt-in on-device lyric generator — with the durable saves, working updater
and Flatpak build from 2.9.2 intact.

- **A native lyrics service.** The Rust core asks LRCLIB, NetEase Music, KuGou and lyrics.ovh at once, scores each
  answer by title, artist and length (so a different cut of the song or a different song is rejected), and keeps
  the best. It stops early on a near-exact synced match, caches results on disk with a durable miss TTL, and
  keeps translations when NetEase has them. Android, which has no core, still asks LRCLIB directly.
- **One lookup for page and mod.** `lyrics::lookup` serves `/api/lyrics` and `/api/bridge/lyrics`, so the player
  and the Minecraft mod always show the same lines. "Try again" forgets the cached miss and asks every provider
  again.
- **Lyrics view.** The panel shows where the lyrics came from and what record matched, with translations under
  each line and a per-song timing control (±0.25 s, remembered for that song) that respects the file's own
  `[offset:]` tag. The next song's lyrics load while the current one plays; plain-lyrics and instrumental
  states are reported clearly.
- **Lyrics in Minecraft.** `/api/bridge/lyrics` gives the Wavelength Link mod 1.2.0 the synced lines for the
  playing track, found by the same service, for its in-game lyrics overlay.
- **Lyric generator (opt-in build).** When no lyric database has a song, the core can listen to it and write the
  lyrics down on the device with Whisper, with time stamps, and cache them like any other lyrics. It runs on its
  own thread; `/api/lyrics` reports `pending`, `stage`, `progress` so the page shows a progress bar and the mod
  shows "Writing the lyrics… NN%". Settings → Lyrics has the toggle, the model (tiny / base / small, downloaded
  once from Hugging Face) and a Download button; the song page has a **Generate lyrics** button. The speech
  engine needs cmake and a C++ compiler, so it is behind `cargo build --features whisper`; without it the rest
  still builds and Settings says so. Generated text is cleaned (bracketed sounds, "thanks for watching",
  looping repeats are dropped) and labelled "may contain mistakes".
- **Linux playlists, second pass.** Opening a playlist on the Linux webview now draws without entrance animation,
  deferred painting or promoted layers, loads 25 rows at a time, and does not resolve songs in the background.
  The router can no longer throw (a bad id used to leave the old page up), and if the playlist page has not
  appeared after 1.2 s a plain, image-free version of it is drawn. WebKitGTK's DMA-BUF renderer is disabled by
  default to avoid blank windows and web-process crashes.
- **Playlists no longer vanish on Linux.** Library changes still reach the disk immediately, the state is flushed
  again when the window closes, SQLite waits for the write to complete, and `state.json` is written atomically.
  A fresh install adopts the newest library left behind by another install layout (Flatpak, deb, AppImage), with
  an in-app restore from a local backup when the core comes back empty.
- **Device sync.** Hosting lists every real network address, answers the UDP discovery probe on port 38423,
  serves the legacy `/api/sync/*` paths and `X-Wavelength-Sync` header for older clients, uses letter-and-digit
  pairing codes, and resumes automatically when the app reopens.
- **Updates and Flatpak intact.** The signed in-app updater and the Flatpak release bundle from 2.9.2 are carried
  forward unchanged.

## 2.9.2

- **Playlists no longer vanish on Linux.** Library changes used to be batched for a fraction of a second
  before saving; closing the window in that gap lost the last change, and the Flatpak and deb/AppImage
  builds kept separate libraries, so switching between them looked like an empty account. Saves now
  reach the disk immediately, the state is flushed again when the window closes, SQLite waits for the
  write to complete, and `state.json` is written atomically. If a freshly started install finds no
  playlists, it adopts the newest library left behind by another install layout, covers included.
- **Better lyrics.** Lookups now run in the Rust core with a durable on-disk cache, so lyrics appear
  instantly on replay and still work offline. Matching handles upload titles such as
  "Artist - Song (Official Video) feat. …", prefers synced lyrics and rejects results whose length is
  far from the song. The panel says which record matched and offers a per-song timing control
  (±0.25 s, remembered for that song) that respects the file's own `[offset:]` tag. The next song's
  lyrics load while the current one plays.
- Plain-lyrics and instrumental states are reported clearly, and a failed lookup can be retried without
  reopening the app.

## 2.9.1

- **Device sync works again.** Hosting now lists every real network address (Wi-Fi, Ethernet, Tailscale)
  instead of falling back to `127.0.0.1`, so the Devices panel no longer says "No network address found"
  while the computer is online.
- **Find devices works.** The Rust core answers the same UDP discovery probe on port 38423 as the old
  server and advertises the sync port, so phones and other computers can find the host automatically.
- **Older clients can pair.** The LAN server also serves the `/api/sync/*` paths and the
  `X-Wavelength-Sync` header used by the Android app and earlier desktop builds, and returns the merged
  library from a join.
- **Pairing codes are letters and digits only.** The generator could emit punctuation, which the phone
  stripped, making a correct code look wrong.
- Hosting resumes automatically when the app reopens, and the desktop "Find devices" button probes the
  network instead of always returning nothing.

## 2.9.0

- **Minecraft, built in.** The Rust core now answers the Wavelength Link mod's `/api/bridge/*` link itself, so
  the mod works without `gamelink.patch`. Position, play state and duration come from the native audio engine,
  and the level meter is the engine's real FFT. Commands reach the app in milliseconds through a long poll.
  Requests are limited to this computer and this app's own page.
- **Updates from GitHub.** Settings → Updates now checks GitHub Releases, downloads a signed bundle and
  restarts into it. Releases are built, signed and published for macOS, Windows and Linux by GitHub Actions.
- **Flatpak for Linux.** Releases now include a `Wavelength-2.9.0-x86_64.flatpak` that bundles `yt-dlp`,
  `ffmpeg` and `ffprobe`, so a sandboxed install plays without extra setup. Flatpak updates come from the
  next bundle; the in-app updater is for the macOS, Windows and AppImage/deb builds.
- Page script `public/js/bridge.js` supplies track, theme and like state to the core.

## 2.8.0

- Tauri 2 shell with the Rust core and native audio.
