# Swarm e2e DB isolation (closed)

ARCHIVED 2027-01-01 — closed by commit `42c7443d`
(`test(swarm): isolate per-test DBs in spawn-handler e2e lane`).

## What the item was

Backlog P2: "Swarm e2e flake under full-suite parallel load" —
`test_spawn_handler_dm_store_and_forward_on_reconnect` (and later
`test_spawn_handler_direct_message`) timed out on their delivery waits when
all swarm tests ran in parallel, passing in isolation.

## Root cause

The spawn-handler tests never set a DB URL, so every one resolved the
*default* database — a shared `sqlite_1.db` in the repo root (plus 67 more
`sqlite_N.db` siblings auto-created by the cwd scanner). 21 parallel tests
hammering one SQLite file starved the DM retry/outbox bookkeeping
(`Failed to record DM retry attempt: failed to read DM attempt count`),
and the backoff retries pushed delivery past the waits.

## Fix

An `IsolatedSwarmDb` RAII guard gives each spawn-handler test its own temp
DB. The current-thread `#[tokio::test]` runtime keeps the handler task on
the test thread, so the thread-local URL reaches it; the guard resets the
URL on drop because the harness reuses threads. Result: all 22 swarm tests
pass in ~5s locally (was 30–60s+ with flaky timeouts), and the stray
`sqlite_N.db` litter in the repo root no longer grows. The earlier
120s-wait bump (`ee5c4a28`) stays as a failure-latency margin only; the
contention it papered over is gone.
