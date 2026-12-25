# Quickstart: validate per-exercise history and progress charts

Validation guide for [spec 006](spec.md). The design is in [plan.md](plan.md); shapes are in [data-model.md](data-model.md) and [contracts/](contracts/history-bindings.md).

## Prerequisites

- The toolchain in [docs/ci.md](../../docs/ci.md) and a dedicated simulator: `SIMULATOR_UDID=<udid>`.
- No other project's UI tests running, and a quiet machine before the accessibility audit.

## Automated checks

```sh
bash scripts/check-rust.sh                                       # rules, recompute, FFI
cargo test --release -p rook-core progress -- --ignored          # SC-004 timing, 1,000 workouts
SIMULATOR_UDID=<udid> bash scripts/check-apple.sh                # bindings and UI tests
SIMULATOR_UDID=<udid> bash scripts/check-accessibility.sh        # Progress list and exercise page
bash scripts/check-repository.sh                                 # policy, required identities, Markdown
```

Expected: everything passes without skips, and the new UI test is in `REQUIRED_NATIVE_TESTS`.

## Manual walk-through

```sh
SIMULATOR_UDID=<udid> bash scripts/run-fixture.sh exercise-history
```

The fixture holds these finished back squat workouts, in kg unless noted:

| Workout | Counted sets | e1RM | Heaviest | Best set volume | Session volume |
| --- | --- | --- | --- | --- | --- |
| Leg day (oldest) | 100 × 8, 100 × 8 | 126.7 | 100 | 800 | 1,600 |
| Full body | 285 lb × 6 | 155.1 | 129.27 | 775.64 | 775.64 |
| Started empty | 80 × 15 | none | 80 | 1,200 | 1,200 |
| Leg day (newest) | 140 × 5, 145 × 5, 140 × 5 | 169.2 | 145 | 725 | 2,125 |

The newest workout also has a completed 60 kg × 5 warm-up.

1. In Progress, Barbell back squat reads 4 workouts and the newest date. Open it: Estimated 1RM is charted first, with three points.
2. Workouts lists all four, newest first. The 80 × 15 workout says "No estimate", the lb set reads "285 lb × 6", and no warm-up is listed.
3. Choose each other chart. Values match the table, and each peak matches its record.
4. Tap a workout, then go back: the same exercise and chart are shown.
5. With VoiceOver, focus the chart. The summary matches the screen, and each point reads its date and value.
6. In Settings, choose lb. The page's charted values, axis, and summary use lb; "285 lb × 6" is unchanged.
7. From History, open the newest workout and tap the exercise's name: the same page opens. Going back returns to the workout.
8. Edit that workout's 145 to 150 and save. The chart, list, and records update.
9. Delete workouts until none has the exercise. It leaves Progress without an error.
10. Repeat steps 1–3 in dark mode and at accessibility XXXL.

## Opening time (SC-004, local only)

Write the 1,000-workout synthetic backup with the ignored Rust test, launch the `long-history` fixture on it, and time from tapping an exercise to the chart appearing. Expected: under 1 second, with no visible delay when switching charts. Delete the generated backup afterwards.

Record results in the plan's Verification table, and mark anything not run as blocked.
