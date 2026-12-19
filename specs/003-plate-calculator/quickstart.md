# Quickstart: validate the plate calculator

Validation guide for [spec 003](spec.md); design in [plan.md](plan.md), shapes in [data-model.md](data-model.md) and [contracts/](contracts/).

## Prerequisites

- Toolchain from [docs/ci.md](../../docs/ci.md) (Rust 1.100.1 pinned; Xcode with the iPhone simulator).
- A dedicated simulator, so other projects' UI tests don't interrupt the run: `SIMULATOR_UDID=<udid>`.
- Project regenerated as `scripts/build-apple.sh` does (`ROOK_BUNDLE_ID=com.kafkade.rook xcodegen generate`).

## Automated checks

```sh
bash scripts/check-rust.sh                           # core plates table, store, archive, FFI
SIMULATOR_UDID=<udid> bash scripts/check-apple.sh    # bindings (EngineTests) and UI tests
bash scripts/check-accessibility.sh                  # sheet and inventory at default and largest text
bash scripts/check-repository.sh                     # policy, required test identities, Markdown
```

Expected: all pass without skips, and the new UI test identity is in `REQUIRED_NATIVE_TESTS`.

## Manual walk-through (simulator, `ROOK_FIXTURE=plates`)

1. Open the active workout. Barbell back squat rows show a drawn sleeve: 60 kg → 20; 140 kg → 25 · 25 · 10; completed sets in secondary colour, upcoming in the tint.
2. Set 3 (141 kg) shows "Can't make 141 · try 140 or 142.5". Tap it: the sheet flags 141 kg and offers 140 kg and 142.5 kg. Choose "Use this weight" on 142.5: the row reads 142.5, not completed.
3. Type 100 in set 2: its line changes to 25 · 15 while typing.
4. Open the calculator, choose a 15 kg bar added in Settings → Plates and bars; close; relaunch: back squat still uses 15 kg.
5. In Settings → Plates and bars, set 25 kg plates to 0: set 2's line no longer uses 25s. Switch to lb: the lb inventory is unchanged.
6. Make an encrypted backup, restore it into a fresh store (replacement device): inventories and the bar choice return.
7. Repeat 1–2 in dark mode and at accessibility XXXL: the line sits under the weight field and reads sensibly to VoiceOver.

Record results in the plan's Verification table, marking anything not run as blocked.
