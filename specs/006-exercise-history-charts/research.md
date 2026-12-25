# Research: Per-exercise history and progress charts

Decisions for [plan.md](plan.md), from the accepted [spec](spec.md) (D1 = B, D2 = B, D3 = B, D4 = B, D5 = A) and the code on `main` at `d26fcbb`. Each entry gives the decision, the rationale, and the alternatives considered.

## R1: Where histories are computed

- **Decision**: A new platform-free module, `crates/rook-core/src/progress.rs`, computes every exercise's history from the archive's workouts. `rook-ffi` adds it to each snapshot as `Snapshot.histories`, next to `Snapshot.records`. Nothing is stored (FR-008).
- **Rationale**:
  - It removes chart rules from Swift (`ProgressMetric.value`), as N-05 and FR-007 require.
  - The snapshot is rebuilt from the archive after every change, so an edit, deletion, merge, or restore can't leave a stale chart.
  - The Progress list needs every exercise's workout count and latest date anyway.
  - The added data is small next to the history the snapshot already carries: one entry per exercise and workout, with at most four numbers.
- **Alternatives**:
  - An engine query per exercise: a second code path with its own loading, error, and restore-epoch handling for one screen. Reconsider only if R8's timing fails.
  - Keeping the calculation in Swift: duplicates the record rules and already disagrees with them on zero loads.

## R2: Sharing the record rules

- **Decision**: `progress.rs` reuses `counted()` (which sets count, and in what order) and `value()` (a set's value for a record kind) from `records.rs`, made visible inside the crate. It keeps finished workouts only. For metrics that match a record, a workout's value is the highest `value()` over its counted sets. Session volume is summed in the same set order as the record.
- **Rationale**: One definition of each rule makes a chart's peak equal its record exactly, including floating-point results (FR-007, SC-002). It also gives the zero-load behavior in the spec: no positive weight, no point.
- **Alternatives**:
  - Extending `RecordBook::build` to return both: it saves one linear pass but mixes two concerns in the crate's densest loop, and records include the active workout while charts don't.

## R3: Metrics per measure

- **Decision**: In menu order, with the first one shown by default:

  | Measure | Metrics |
  | --- | --- |
  | Weight × reps | Estimated 1RM, Heaviest weight, Best set volume, Session volume |
  | Bodyweight reps | Most reps, Heaviest added load |
  | Reps only | Most reps, Total reps |
  | Duration | Longest time |
  | Distance | Longest distance |
  | Distance × duration | Longest distance, Time of longest distance |

- Time of longest distance belongs to the earliest counted set that reached the workout's longest distance, the same tie rule as records. The series carries its own metric list, so Swift never maps measures to metrics.
- **Rationale**: D3 = B for weight × reps, and FR-006 keeps today's metrics for the rest. Names match spec 005's record names where a record exists.
- **Alternatives**: Reusing `RecordKind` for metrics: two metrics have no record, and "best session volume" is wrong for one workout's volume.

## R4: What the screen lists as sets

- **Decision**: `WorkoutSet` gains `counts: bool`, from `counts_as_work()`. The workouts list takes a workout's rows with the series' exercise and measure and shows the sets that count. Text comes from the existing `WorkoutSet.summary`, so loads read as entered. Consecutive identical sets are joined, for example "3 × 140 kg × 5".
- **Rationale**: Swift needs the sets but must not restate the counting rule. The workout is already in the snapshot, so a flag avoids sending sets twice.
- **Alternatives**: Set IDs per history entry (thousands of extra strings per snapshot); testing `completed && kind != .warmup` in Swift (the duplication this feature removes).

## R5: Units and rounding

- **Decision**: Rust returns canonical values. Swift shows loads and volumes in the unit setting with up to two decimals, and estimated 1RM with one, as spec 005 does. Distances use the exercise's distance unit and times use the existing duration text. The axis, points, list, and spoken text share one formatting function.
- **Rationale**: FR-010 and today's behavior. One function keeps the spoken figures equal to the visible ones (SC-006).
- **Alternatives**: Rounding all converted loads to one decimal: an exact 102.25 kg would no longer read as entered.

## R6: Screens and navigation (D1, D2, D4)

- **Decision**:
  - **Progress** keeps its totals and first-use message. An Exercises section lists each series by current name, with workout count and latest date. An exercise with several measures has one row per measure, named as today.
  - **Exercise page** (new, `apple/Rook/ExerciseProgress.swift`): a native Chart menu picker, the chart, a footer naming Epley and the counting rule, `RecordsSection`, then Workouts. A measure with one metric shows its name without a menu.
  - **History detail**: an exercise's section header becomes a link to its page when the exercise has a history for that measure. Otherwise it stays plain text. The link has a chevron, a 44 pt target, and the tint.
  - The Epley sentence moves from the Records footer to the chart footer, as in the approved mockup, so the page names it once.
- The page holds an exercise ID and measure, resolves the ID through `resolvedExerciseID`, and shows a plain empty state when nothing remains.
- **Rationale**: Follows `charts-layout.png` and `charts-b.png` with native controls.
- **Risk**: A link in a list section header hasn't been used in rook. Verify it first, by tap and with VoiceOver. The fallback is a "Progress" row at the end of the exercise's section, which needs the maintainer's agreement because it changes D2's wording.
- **Alternatives**: A toolbar button in History detail (doesn't say which exercise).

## R7: Chart accessibility

- **Decision**:
  - The chart's label is the summary in FR-011, built from the displayed values: "Estimated 1RM per workout, kilograms. 6 workouts, November 5 to December 23. Latest 169.2, highest 169.2."
  - Each mark has a date label and a value with its unit.
  - `accessibilityChartDescriptor` supplies the same title, summary, axes, and points to VoiceOver's chart details.
- **Rationale**: These are the system's chart accessibility APIs, available on the iOS 17 floor. The Workouts list below remains the full text equivalent.
- **Unverified**: How XCUITest exposes a chart's marks on both Xcode versions. The first UI task checks it. If marks aren't exposed there, the UI test asserts the summary and the marks are checked by hand with VoiceOver or Accessibility Inspector.
- **Alternatives**: Hiding the chart and relying on the list (fails the issue's criterion).

## R8: Performance (SC-004)

- **Decision**:
  - One linear pass grouped by exercise and measure. An ignored release-mode Rust test builds histories for 1,000 workouts of 20 sets in under 50 ms, the same budget as records.
  - The page finds workouts through a dictionary built once per snapshot, and the list stays lazy.
  - Opening time is measured once, locally, on a 1,000-workout store. An ignored Rust test writes a synthetic encrypted backup, and a Debug-only fixture restores it. Seeding that many workouts through the engine would rebuild the snapshot thousands of times.
- **Rationale**: The Rust budget protects set completion; the local measurement covers drawing the chart, which Rust can't.
- **Baseline**: The existing records timing test passes in release today (run 2026-12-24).
- **Alternatives**: A 1,000-workout UI test in CI (too slow for the budget in #130).

## R9: Tests and fixtures

- **Decision**:
  - **`rook-core`**: a table of at least 12 workouts from two routines and one started empty, covering every measure and SC-001's edge cases. A property check that each matching metric's peak equals its record.
  - **`rook-db`**: extend the existing edit, delete, merge, and restore records test to compare histories.
  - **Swift**: one transport test.
  - **UI**: one new test without a relaunch, `testExerciseHistoryCombinesRoutinesAndDescribesItsCharts`, on a new Debug-only fixture `exercise-history`. The three existing tests that read Progress or a History section header are updated.
  - **Accessibility audit**: the Progress list and exercise page at both text sizes, extending the records audit.
- The fixture places its workouts on different days through saved history edits, as `history-long-session` does.
- **Rationale**: Rust carries the rules. One UI test keeps the added hosted time near a minute (#126, #130).
- **Alternatives**: A UI test per metric (slow, and repeats the Rust table).
