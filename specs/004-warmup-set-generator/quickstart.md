# Quickstart: validate the warm-up set generator

Validation guide for [spec 004](spec.md). The design is in [plan.md](plan.md), and the record shapes are in [data-model.md](data-model.md) and [contracts/](contracts/).

## Prerequisites

- The toolchain in [docs/ci.md](../../docs/ci.md): Rust 1.100.1 (pinned) and Xcode with the iPhone simulator.
- A dedicated simulator, so other projects' UI tests don't interrupt the run: `SIMULATOR_UDID=<udid>`.
- The Xcode project regenerated the way `scripts/build-apple.sh` does it: `ROOK_BUNDLE_ID=com.kafkade.rook xcodegen generate`.

## Automated checks

```sh
bash scripts/check-rust.sh                           # core rules, store, archive, FFI
SIMULATOR_UDID=<udid> bash scripts/check-apple.sh    # bindings (EngineTests) and UI tests
bash scripts/check-accessibility.sh                  # generated rows and scheme editor at default and largest text
bash scripts/check-repository.sh                     # policy, required test identities, Markdown
```

Expected: everything passes without skips, and `testWarmUpsAreAddedFromTheExerciseMenu` is in `REQUIRED_NATIVE_TESTS`.

## Manual walk-through (simulator, `ROOK_FIXTURE=warmup-workout`)

1. Open the active workout. Open the ••• menu for Barbell back squat. It offers "Add warm-ups" with the subtitle "to 140 kg", between Rest timer and Move up.
2. Tap it. Four W rows appear before set 1: 20 × 10 ("Bar only"), 55 × 5 (15 · 2.5), 85 × 3 (25 · 5 · 2.5), and 112.5 × 2 (25 · 20 · 1.25). None is completed and none shows a Previous value. VoiceOver announces "Added 4 warm-up sets".
3. Open the menu again. It reads "Redo warm-ups · to 140 kg".
4. Type 100 in set 1 and choose Redo warm-ups. The incomplete warm-ups become 20 × 10, 40 × 5, 60 × 3, and 80 × 2.
5. Complete the 20 kg warm-up, change the target back to 140, and redo. The completed 20 × 10 stays; three new warm-ups replace the incomplete ones.
6. Change one warm-up's kind to Working in the set menu. It shows its set number and is no longer replaced by Redo.
7. Clear every working weight. The menu item is disabled with "Enter a working weight first".
8. Finish the workout and start the next one from the same routine (or add the exercise again). The working sets prefill 140 × 5 with Previous 140 × 5, and no warm-ups are carried forward (D2).
9. In Settings › Warm-ups, change 80% to 85%, then try to drag the empty-bar step below 40%. The first change saves; the second is refused with a message, and the list stays as stored. Choose Restore default.
10. Make an encrypted backup and restore it into a fresh store, as a replacement device would. The scheme and the generated marks return.
11. Repeat steps 1–2 and 9 in dark mode and at accessibility XXXL. The menu, rows, and editor stay usable and read sensibly to VoiceOver.

Record the results in the plan's Verification table, and mark anything not run as blocked.
