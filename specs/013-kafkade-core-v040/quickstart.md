# Quickstart: validate adopting kafkade-core v0.4.0

Commands are the repository's own (`docs/ci.md`); test names are placeholders until the tasks name
them. All data is synthetic.

## 1. Versions

```sh
cargo tree -i kafkade-store
cargo tree -e dev -i kafkade-testkit
grep -A3 '"kafkade-core"' apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved
cargo deny check
```

Expect `v0.4.0` from the tag everywhere, `kafkade-testkit` in dev dependencies only.

## 2. Rust

```sh
bash scripts/check-rust.sh
cargo +1.91 check --workspace --all-targets --all-features --locked
```

Expect, in `rook-db` tests: a library behind a hot rollback journal at each of five standings opens or
is refused with only the rollback changed (research R4); busy, read-only, out-of-space and damaged
failures map to their refusals (R5); two processes through `kafkade_testkit::child` never hold the
lease exclusively at once, and a killed holder frees it (R2); the folder sort reports the lease's file
(R8); the shared checks C1–C4 pass.

## 3. Bindings and the app

```sh
export PATH="$PWD/target/ci-tools/bin:$PATH"
SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-apple.sh
```

Expect every recovery and UI test to pass, including an unreadable protection report refused, the
cleanup of an obsolete library removing its lease's file and folder, test fixtures listing Keychain
items through `list`, and the Release scan clean.

## 4. By hand, on the simulator

1. Open each sheet (workout, restore, routine editor, save routine, exercise picker, notes, plates,
   import), and also an alert and a confirmation dialog, then swipe up to the app switcher: only the
   cover shows (SC-005). With the share sheet or the file picker up, rook's content behind them is
   covered; those two are drawn by the system.
2. Launch to the start screen and compare with spec 010's timing on the same simulator (SC-007).

## 5. Pilot report

Add rook's `v0.4.0` adoption to kafkade/kafkade-core#25: what rook removed, and the special cases
(research R2's gap, R3's removal of an obsolete library's lease file).
