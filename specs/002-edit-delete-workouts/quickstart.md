# Quickstart: validate edit and delete of completed workouts

Validation guide for the implementation. Commands are the repository's existing checks (`docs/ci.md`); test names are those this plan adds.

## Prerequisites

- Rust toolchain from `rust-toolchain.toml`; Xcode per `scripts/tool-versions.json` (CI pins 26.6).
- A dedicated simulator if other projects run UI tests: `SIMULATOR_UDID=<udid>`.
- Synthetic data only.

## Rust

```bash
cargo test -p rook-core history_edit      # draft operations, timing, edited mark
cargo test -p rook-db --test workout_store # save, conflict, delete, schema 9, archive 8
bash scripts/check-rust.sh                 # fmt, clippy, all tests
```

Expected: draft operations reject the same invalid input as logging; a save after delete or restore returns a conflict and leaves the store byte-for-byte equal; a terminated save reopens as before or after, never between; schema 8 stores and version 5–7 backups open unchanged.

## Bindings and native

```bash
SIMULATOR_UDID=<udid> bash scripts/check-apple.sh
```

Expected: Swift transport tests edit and save through the real bindings; the required native identities, including the three new UI tests, pass without skips.

## Manual walk-through (simulator)

Launch rook with a finished synthetic workout that has a mistyped 1000 kg × 5 set:

```bash
bash scripts/run-fixture.sh history-correction   # SIMULATOR_UDID=<udid> to choose a simulator
```

1. **SC-001 timing.** Start a stopwatch when the Routines screen appears. Tap History, open "Synthetic correction", choose Edit, change 1000 to 100 in the first weight field, and tap Save. Stop when the detail shows 100 kg × 5 and "Edited" with today's date. Record the time and tap count (target: under 30 s, at most 5 taps plus typing) in the plan's Verification table. Progress for "Synthetic squat" then uses 100 kg.
2. Edit again, change a value, and cancel. Confirm discarding; nothing changes.
3. Edit the finish time earlier and add a 10-minute pause; duration updates.
4. With a workout in progress, edit a past workout. The active workout's entered values are unchanged.
5. Swipe to delete a workout; cancel, then confirm. It disappears and stays gone after relaunch; the confirmation mentions earlier backups.
6. Export a backup, restore it, and confirm the edited workout and its "Edited" date survive.
