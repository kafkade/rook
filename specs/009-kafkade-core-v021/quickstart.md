# Quickstart: validating spec 009

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Contract**: [contracts/interfaces.md](contracts/interfaces.md)

Synthetic data only.

## Prerequisites

As for spec 008: Apple Silicon Mac, pinned Xcode and Rust, network once (Cargo and SwiftPM fetch
kafkade-core `v0.2.1`), XcodeGen from `python3 scripts/install-tools.py xcodegen` on `PATH`
(`target/ci-tools/bin`), and a dedicated simulator if another project runs UI tests.

## 1. Rust and the shared checks

```bash
bash scripts/check-rust.sh
cargo +1.91 check --workspace --all-targets --all-features --locked
cargo deny check
cargo test -p rook-db shared_checks
```

Expected: everything passes; the `shared_checks` tests run C1–C4 (research R7) and fail if a marker
or key is planted in a library file on purpose.

## 2. App, bindings and native tests

```bash
SIMULATOR_UDID=<dedicated-iPhone-UUID> bash scripts/check-apple.sh
```

Expected: `KafkadeKit` resolves to `0.2.1` (see the committed `Package.resolved`), the app builds
with its entitlement, and every native test passes, including the recovery and interrupted-restore
tests.

## 3. By hand on the simulator

1. Fresh install, log and finish a workout, relaunch: the data is there.
2. The container's `Library/Application Support/Rook/` holds `active-store.json` and one
   `stores/<32 hex>/` folder with `rook.sqlite` and `rook.sqlite.kchk`; no root library.
3. The app's Keychain holds one item `database.<same hex>` in `com.kafkade.rook.database.v1`.
4. Restore a backup: a second `stores/<hex>/` folder and item appear, and after verification the
   old folder and its item are gone.
5. Background the app: the app switcher shows rook's cover.

## 4. Release contents

The Release build contains no `KafkadeTestSupport` or `kafkade_testkit` symbols, and no OpenSSL
(`check-apple.sh`'s scan).

## 5. Pilot report

Add research R9's special cases, and any new ones, to the comment on kafkade/kafkade-core#25.
