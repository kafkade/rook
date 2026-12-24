# Quickstart: validate estimated 1RM and personal records

Validation guide for [spec 005](spec.md). The design is in [plan.md](plan.md), and the record shapes are in [data-model.md](data-model.md) and [contracts/](contracts/).

## Prerequisites

- The toolchain in [docs/ci.md](../../docs/ci.md): Rust 1.100.1 (pinned) and Xcode with the iPhone simulator.
- A dedicated simulator: `SIMULATOR_UDID=<udid>`.
- The Xcode project regenerated the way `scripts/build-apple.sh` does it: `ROOK_BUNDLE_ID=com.kafkade.rook xcodegen generate`.

## Automated checks

```sh
bash scripts/check-rust.sh                                       # record rules, recompute, FFI
cargo test --release -p rook-core records -- --ignored           # SC-004 timing over 1,000 workouts
SIMULATOR_UDID=<udid> bash scripts/check-apple.sh                # bindings and UI tests
bash scripts/check-accessibility.sh                              # record line, History, Progress at both sizes
bash scripts/check-repository.sh                                 # policy, required identities, Markdown
```

Expected: everything passes without skips, and `testRecordIsMarkedWhenSetAndListedInProgress` is in `REQUIRED_NATIVE_TESTS`.

## Manual walk-through (simulator, `ROOK_FIXTURE=records-history`)

1. Resume the workout. Neither set of Barbell back squat shows a record line yet.
2. Complete set 1 (140 × 5). There's no record line: it ties the baseline.
3. Complete set 2 (145 × 5). The line "Record · Heaviest weight · Estimated 1RM" appears under its plate line, and VoiceOver reads "Record: heaviest weight, estimated 1RM".
4. Un-complete set 2: the line disappears. Complete it again: the line returns.
5. Finish. In History, the workout's 145 × 5 row shows the same line, and the baseline workout shows none (D3).
6. In Progress, choose Barbell back squat. Below the chart, Records shows:
   - heaviest weight 145 kg (145 × 5, today);
   - estimated 1RM 169.2 kg (145 × 5, today);
   - best set volume 1,200 kg (100 × 12, the baseline workout);
   - best session volume 1,900 kg (the baseline workout);
   - under "Most reps at a weight", 145 kg × 5 and 100 kg × 12. 140 × 5 isn't listed, because 145 × 5 matches its reps at a heavier weight.

   Tapping heaviest weight opens today's workout.
7. Edit today's workout in History: change 145 to 140 and save. Its record line disappears, because it now ties the baseline, and Records falls back to 140 kg from the baseline workout.
8. Make an encrypted backup and restore it into a fresh store, as a replacement device would. Records and markers match.
9. Repeat steps 3, 5, and 6 in dark mode and at accessibility XXXL.

Record the results in the plan's Verification table, and mark anything not run as blocked.
