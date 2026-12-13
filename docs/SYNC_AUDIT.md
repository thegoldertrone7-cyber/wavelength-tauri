# Sync audit and proposed design (13 December 2026)

## Current state
Host/guest sync over plain HTTP on the LAN (port 47824, UDP discovery 38423). The library is one JSON blob in SQLite (`kv.state`), mirrored to `state.json`.

| Status | Items |
|---|---|
| Works (by reading the code) | Join, push, pull, UDP discovery, per-device listening stats merge |
| Partial | Merge (additive only), Android (client only, cannot host) |
| Broken, fixed now | Merge preview returned counts instead of lists; same-id playlists lost the other side's songs; desktop Merge only pulled; Stop left the server accepting the code; pairing code came from time and process id |
| Duplicated | Client logic in `api.rs` and `MainActivity.java` |
| Replace | Host/guest model, shared code, plain HTTP, whole-blob transfer |
| Preserve | Playback engine, UI, `kv.state` format, listening merge, data recovery |

## Still open
1. Traffic, including the code, is unencrypted on the LAN.
2. No rate limit on an 8-hex-digit code.
3. The local API (127.0.0.1) uses permissive CORS, so a website open in a browser may be able to read or change the library. Check this first; the game bridge may depend on CORS.
4. `PUT /api/state` replaces the whole blob, so a stale UI save can undo a merge. State read-modify-write is not locked.
5. Plain Push replaces the host's playlists, likes and history.
6. No tombstones: a merge can bring back removed songs, playlists or likes.
7. Merged history is cut to 400 entries with local entries first, so remote plays can be dropped.

## Proposed design
- **Keep `kv.state` as the UI's view.** Add tables `devices`, `ops`, `peer_ack`, `tombstones`. On each save, diff old and new state into ops in one transaction. The UI stays unchanged.
- **Merge rules, no CRDT library:** hybrid logical clock; last writer wins per field; add/remove entries with stable ids for likes and playlist items; fractional index for order; history as a deduplicated set; keep the per-device listening counters.
- **Transport:** evaluate `iroh` (QUIC, device public keys, hole punching, self-hostable relay, end-to-end encrypted) with mDNS on the LAN. It replaces custom STUN/ICE/TLS work. Its default relays and discovery are third-party services, so Wavelength must let users turn them off or self-host. Without a reachable rendezvous or relay, some different-network pairs will not connect.
- **Android:** run the same Rust core through JNI/Tauri, scheduled by WorkManager, instead of a second Java implementation.

## Compatibility risks
- iroh needs a recent Rust toolchain and adds build weight, including Android NDK builds. Prototype this before committing.
- Old clients cannot speak the new protocol. Keep the current endpoints for one release, off by default.
- Back up `wavelength.db` before the first migration.
- Existing tracks without ids match by title and artist, which can merge distinct versions.

## Order of work
1. Items 3 and 4 above, stable device ids, automatic backup.
2. Operation log and tombstones, tested with simulated peers.
3. Transport prototype (Mac on Wi-Fi, phone on mobile data).
4. Pairing, device screen, files and artwork.
