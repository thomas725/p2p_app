# DHT routing cache (public DHT)

Status: shipped (foundation).

## What shipped
- Added a separate `dht_routing_cache` SQLite table/migration for public-DHT
  routing hints (`peer_id`, `addresses_json`, `last_seen`, `last_success`,
  `source`). Rows are routing hints only and are never surfaced as
  contacts/peers.
- Added `src/dht_routing_cache.rs` with validated load/upsert/prune/clear
  helpers (`load_startup_hints` filters expired rows and parseable addresses;
  `upsert_peer` prunes/caps the table).
- Swarm startup (public DHT enabled, LAN-only off) loads cached hints and
  dials/adds them to Kademlia before/alongside normal bootstrap.
- `GetClosestPeers` results cache discovered peer addresses as `public_dht`
  hints (blocked peers skipped).
- Successful connections mark a cached hint's `last_success`.

## Notes
- This warms routing across restarts/cold starts without saving random IPFS
  nodes as contacts.
- End-to-end DHT discovery behavior still depends on live network/bootstrap
  conditions; tests cover the DB/cache behavior.

## Follow-up (2026-12-12)

- Both frontends now show the cached public-DHT routing-hint count in the
  network details (TUI Settings/Info network pane, Flutter Network Details),
  backed by the shared Rust `net_diag` snapshot / `getDhtRoutingCacheCount` API.
