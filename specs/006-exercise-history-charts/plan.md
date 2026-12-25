# Implementation Plan: Per-exercise history and progress charts

**Branch**: chosen by the maintainer (Spec Kit's Git extension is not installed) | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/006-exercise-history-charts/spec.md` (accepted 2026-12-24; D1 = B, D2 = B, D3 = B, D4 = B, D5 = A)

**Status**: Implemented 2026-12-24 (merged in #141). Accepted and implementation authorized 2026-12-24. All local and hosted checks pass.

## Summary

Give each exercise its own page with charts, records, and the workouts behind them, combined across routines.

- **Rust:** a new module, `rook-core/src/progress.rs`, computes each exercise's value per finished workout, reusing the record rules from spec 005. Every snapshot carries the result.
- **Swift:** Progress becomes a list of exercises. A new page shows one chart with a Chart menu, a spoken summary, the existing records, and a tappable workouts list. The exercise's name in History detail opens the same page.
- **Removed:** the chart calculations in `HistoryProgress.swift`.

There is no schema, archive, or settings change. See [research.md](research.md) for each decision.

## Technical Context

**Language/Version**: Rust (workspace minimum 1.91, pinned 1.100.1); Swift/SwiftUI (CI Xcode 26.6).

**Primary Dependencies**: UniFFI 0.33 and Swift Charts, both already in use. No new dependencies.

**Storage**: Unchanged. Store schema 11 and archive version 10 stay as they are.

**Testing**: `rook-core` tables and an ignored release timing test; an extended `rook-db` recompute test; a Swift transport test; one new UI test; the local accessibility audit.

**Target Platform**: iPhone on iOS 17+. The macOS review app (#109) can reuse the module.

**Project Type**: A mobile app with a Rust core and UniFFI bindings.

**Performance Goals**: Histories for 1,000 workouts of 20 sets build in under 50 ms in release; the page opens within 1 second on that history (SC-004).

**Constraints**:

- Rules live in Rust (N-05); nothing is stored (ADR 0007).
- Descriptions state facts only, with no judgment or prediction (FR-012).
- Offline (N-01).
- The Apple job took 32 of its 45 minutes on #140 (#130), so one new UI test and no relaunch.

**Scale/Scope**: Ten metrics over six measures; one new screen, one reworked screen, and one new link.

R1–R9 in [research.md](research.md) resolve every design choice. Two platform behaviors must be checked early in implementation: a link in a section header (R6) and how UI tests see chart marks (R7). Both have fallbacks.

## Constitution Check

*Checked before research and again after design (2026-12-24).*

| Principle | Result |
| --- | --- |
| I. `AGENTS.md` governs | Pass. Counting, ordering, and values are in Rust, and this removes an existing duplicate in Swift. Swift formats, lays out, and finds the latest and highest of the returned values. |
| II. Product truth and scope | Pass. Traces to R-20, with R-03, R-10, R-16, R-19, R-23, N-01, N-03, N-05, and N-08. |
| III. Approval gates | Pass. The spec and D1–D5 were accepted on 2026-12-24. This plan was accepted and its implementation authorized on 2026-12-24. |
| IV. Evidence over claims | Pass. Every FR and SC has a named check; unverified platform behavior is marked. |
| V. Git and tracker boundaries | Pass. No Git or tracker changes are planned. |
| Security and data boundaries | Pass. No storage, key, export, or format change. The generated long-history backup is synthetic and local. |

No violations.

## Project Structure

### Documentation (this feature)

```text
specs/006-exercise-history-charts/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/history-bindings.md
├── checklists/requirements.md
└── tasks.md             # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/rook-core/src/
├── progress.rs      # new: ChartMetric, ExerciseHistory, the per-workout calculation
├── records.rs       # counted() and value() become visible inside the crate
└── lib.rs           # module declaration and re-export
crates/rook-db/tests/workout_store.rs   # histories after edit, delete, merge, restore; long-history backup writer
crates/rook-ffi/src/lib.rs              # Snapshot.histories, WorkoutSet.counts
apple/Rook/
├── ExerciseProgress.swift   # new: exercise page, chart, ChartText, workouts list
├── HistoryProgress.swift    # Progress becomes the list; History detail headers link to the page
├── Records.swift            # the Epley sentence moves to the chart footer
└── TestFixtures.swift       # Debug-only `exercise-history` and `long-history`
apple/RookKit/Tests/RookKitTests/EngineTests.swift
apple/RookUITests/RookUITests.swift
apple/RookAccessibilityUITests/AccessibilityUITests.swift
scripts/ci-policy.py         # new required native test identity
```

**Structure Decision**: The existing Rust core and iPhone target. The page gets its own file to keep view builders within CI's type-check limits.

## Complexity Tracking

None.

## Architecture decisions

- No new ADR. The design follows [ADR 0007](../../docs/adr/0007-derived-metrics-and-records.md) (derived on demand) and [ADR 0004](../../docs/adr/0004-exercise-catalog-and-identity.md) (exercise identity).
- **Interpretations for review**:
  - Set text in the workouts list always names its unit ("3 × 140 kg × 5"). The mockup left "kg" out, which would be ambiguous beside an lb set (R4).
  - Only estimated 1RM rounds to one decimal. Converted loads and volumes keep up to two, as records do today (R5).
  - Charts for other measures take the record names, so "Best set" becomes "Most reps" and "Longest" becomes "Longest time" (R3).
  - Time of longest distance uses the earliest set when two tie (R3).
  - The Epley sentence appears once, under the chart, instead of under Records (R6).

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: None. Older builds read the same stores and backups. Charts cover existing history on first launch.
- **Failure and interruption handling**: Nothing is written. If the snapshot can't be read, the app shows today's storage error, never partial charts. If a restore, merge, or deletion removes the exercise while its page is open, the page follows the merge or shows an empty state.
- **Security boundaries**: Only derived numbers and IDs are added to the bindings. There is no logging, file, key, or network access. The `long-history` fixture is compiled into Debug only and is covered by the Release binary scan.
- **Unchanged guarantees**: logging, records and markers, history editing, merge, restore, encryption, backups, and entered units.

## Verification *(mandatory)*

Covering checks before review are the five commands in [quickstart.md](quickstart.md). Test names are planned; tasks may refine them. "UI test" means `testExerciseHistoryCombinesRoutinesAndDescribesItsCharts`.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | UI test: Progress lists the exercise with its count; its page shows chart, records, and workouts | Pass | UI test: the row reads "4 workouts"; the page shows chart, records, and workouts |
| FR-002 | `rook-core` table: two routines and an empty-started workout form one series; measures stay separate; two rows in one workout give one session | Pass | `weight_workouts_match_hand_computed_values_across_routines` (15 workouts, two routines, two started empty; day 8's two rows are one session); `testExerciseHistoriesWorkThroughTheBindings` |
| FR-003 | `rook-core` table: warm-ups and incomplete sets never contribute; drop and failure sets do | Pass | Same test: hand-marked and generated warm-ups and an incomplete set never contribute; drop and failure sets do |
| FR-004 | `rook-core` table for the four metrics; UI test: the Chart menu offers four full names | Pass | Same test for all four metrics; UI test finds the four full names |
| FR-005 | `rook-core`: 12 and 13 reps, a single, and no value when every set is above 12; UI test: "No estimate" and the Epley footer | Pass | Same test: 1, 12, and 13 reps, and no value for 15 reps; UI test: "No estimate" and the Epley footer |
| FR-006 | `rook-core` tables for the five other measures | Pass | `other_measures_match_hand_computed_values` |
| FR-007 | `rook-core`: each matching metric's peak equals its record; review: no chart calculation remains in Swift | Pass | `peaks_equal_the_records_exactly` (11 metric and record pairs); `ProgressMetric` is deleted |
| FR-008 | `rook-db`: histories after an edit, deletion, merge, and restore; review: no stored field | Pass | `records_follow_history_edits_deletions_merges_and_restores` also checks histories; no stored field, schema, or archive change |
| FR-009 | UI test: order, set text, values, and a row that opens its workout | Pass | UI test: order, set text, values, and a row that opens its workout |
| FR-010 | UI test: switching to lb changes charted values and leaves "285 lb × 6"; transport test: stored values unchanged | Pass | UI test: 1710 lb and 4684.82 lb after switching, "285 lb × 6" unchanged; the transport test reads 285 lb back |
| FR-011 | UI test: the chart's summary; marks by UI test, or by hand with VoiceOver if not exposed (R7) | Pass | UI test: summaries for two charts, and a point read as "775.64 kg". XCUITest does expose the marks. Not checked by ear with VoiceOver |
| FR-012 | Review of all new copy | Pass | Copy review: descriptions give the metric, count, dates, latest, and highest only |
| FR-013 | `check-accessibility.sh`: Progress list and exercise page at both text sizes; dark mode by the manual walk-through | Pass | `check-accessibility.sh`: all 8 audits pass, with the Progress list and four parts of the exercise page at both sizes. Dark accessibility XXXL reviewed in captures |
| FR-014 | UI test: opens from Progress and from History detail, and back returns to each | Pass | UI test: opens from Progress and from History detail; back returns to the workout, then to the same chart |
| FR-015 | Diff review: no network, telemetry, or notification code | Pass | Diff review: none added |
| SC-001 | `rook-core` table of at least 12 workouts against hand-computed values | Pass | FR-002 to FR-006 evidence |
| SC-002 | Covered by FR-007 | Pass | FR-007 evidence |
| SC-003 | Covered by FR-008 | Pass | FR-008 evidence |
| SC-004 | `cargo test --release -p rook-core progress -- --ignored`; local opening-time measurement on `long-history` | Pass | `a_thousand_workouts_chart_in_under_fifty_milliseconds` passes in release. On the 1,000-workout store, histories take 1.0–1.6 ms beside a 17 ms archive read. In a Debug build on the simulator, the page opened 0.57 s after the tap began. Switching charts took 1.7 s including the menu's animation, against 1.5 s with 4 workouts |
| SC-005 | Covered by FR-001: one tap from the list shows estimated 1RM | Pass | FR-001 evidence: one tap |
| SC-006 | UI test: the summary matches displayed values in kg and lb; audit as FR-013 | Pass | FR-011 and FR-013 evidence |
| Bindings | `EngineTests.swift`: `Snapshot.histories` and `WorkoutSet.counts` through the real bindings | Pass | `testExerciseHistoriesWorkThroughTheBindings` |

Hosted CI: on PR #141, run [51734626896](https://github.com/kafkade/rook/actions/runs/51734626896) passed every job, with Apple validation in 15 minutes on Xcode 26.6. It ran 25 selected native tests (#142), including the new UI test (35 s) and the three existing UI tests this change edits. The full UI suite passed locally, and on the merged `main` in the first nightly run, [51823225289](https://github.com/kafkade/rook/actions/runs/51823225289) (49 tests, no skips). The PR merged on 2026-12-25 (UTC) as `737f6f9`. Issue #30's acceptance criteria were ticked with an evidence comment, and the issue was closed on 2026-12-24 with the maintainer's authorization.

Existing tests to update because Progress or a History header changes: `testRecordIsMarkedWhenSetAndListedInProgress`, `testCompletedWorkoutIsCorrectedFromHistory`, `testCustomExercisesAreCreatedMergedAndArchivedWithHistoryKept`, and the records audit.

Suggested delivery is one PR, with the spec 005 closeout already in the working tree. It updates `docs/architecture.md`, `PRODUCT.md`, `PROJECT-BRIEF.md`, `README.md`, `DESIGN.md`, and `CHANGELOG.md`. Before review, build with `-Xfrontend -warn-long-expression-type-checking=150`.

## Revisions

| Date | Change | Reason |
| --- | --- | --- |
| 2026-12-24 | At accessibility sizes the chart is taller, shows fewer values and only the first and last dates, and its axis text stops growing at the first accessibility size | The default axis labels overlapped and truncated at XXXL. Every value is also in Workouts at full size |
| 2026-12-24 | The line drops its circles above 60 points | On 1,000 workouts they merged into a band |
| 2026-12-24 | The Records footer is removed, not only its Epley sentence | The chart footer already states the formula and what counts, as in the approved mockup |
| 2026-12-24 | Progress's totals and header use `RookColor.secondary` | The system gray measured 3.3:1 when the audit first covered this screen |
| 2026-12-24 | T003 tried the header link with the real page instead of a placeholder | The page was ready; the link passed, so D2 needed no fallback |

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-24 | Plan | Maintainer accepted plan 006 and requested tasks (`/speckit-tasks`). Implementation is not yet authorized. |
| 2026-12-24 | Implementation | Maintainer authorized implementing spec 006 (`/speckit-implement`). |
