# wl-sync (experimental, not yet wired into the app)

## Try it on two computers on different networks
Needs a current Rust toolchain. Use a COPY of `state.json`.

    cargo run --release -- a.db import state-copy.json     # computer A
    cargo run --release -- a.db invite                     # prints a ticket; leave running
    cargo run --release -- b.db join <ticket>              # computer B
    cargo run --release -- b.db export merged.json
    cargo run --release -- b.db run                        # keeps syncing

Set `WL_RELAY` to your own relay URL, or `off` for direct connections only.
By default iroh's public relays and address lookup are used. These are third-party
services; `off` disables the relay but not the address lookup.

## Protocol (`wavelength/sync/1`, over iroh QUIC)
Length-prefixed JSON: `Hello{token?, vv}` → `Batch{vv, ops}` → `Batch{vv, ops}` → ack.
`vv` is the highest sequence number held per origin device. Each batch applies in one
transaction, so an interrupted sync is simply repeated. Newest hybrid clock wins per item.

## Security
Devices are identified by public keys; traffic is end-to-end encrypted. Pairing uses a
random, single-use, 10-minute ticket. The private key is in the database file (mode 0600),
not the system keychain.

## Limits
- Syncs likes, history and playlists. Not settings, stats, lyrics, artwork or music files.
- Concurrent edits to one item keep the newer one, with no conflict screen.
- A song added to a playlist that another device deleted is hidden.
- A batch is capped at 32 MB and is not resumable partway.
- Do not restore an old copy of the database: it can reuse sequence numbers.
- No LAN mDNS discovery, Android build or backups yet.
