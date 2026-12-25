---
description: "Task list for spec 006: per-exercise history and progress charts"
---

# Tasks: Per-exercise history and progress charts

**Input**: Design documents from `specs/006-exercise-history-charts/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contract](contracts/history-bindings.md), [quickstart](quickstart.md))

**Prerequisites**:

- Spec accepted 2026-12-24 (D1 = B, D2 = B, D3 = B, D4 = B, D5 = A).
- Plan accepted 2026-12-24.
- Implementation authorized 2026-12-24.

**Tests**: Included. The plan's Verification table names a check for every FR and SC, and `AGENTS.md` requires Rust and native checks for binding changes.

**Organization**: Shared foundations first, then one phase per user story in spec priority order.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 see how one exercise is going, US2 read the workouts behind the chart, US3 use the charts with VoiceOver, US4 switch between kg and lb (from spec.md)

## Path Conventions

- **Rust**: `crates/rook-core/src/` (unit tests in each module's `tests`), `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`.
- **Swift**: `apple/Rook/`, `apple/RookKit/Tests/RookKitTests/`, `apple/RookUITests/`, `apple/RookAccessibilityUITests/`.
- **Generated bindings** are regenerated with `bash scripts/build-apple.sh simulator`, never edited.
- **The UI test** means `testExerciseHistoryCombinesRoutinesAndDescribesItsCharts` in `apple/RookUITests/RookUITests.swift`. Each story extends it; it launches once, with animations off.

---

## Phase 1: Setup

- [x] T001 Create `crates/rook-core/src/progress.rs`, and declare and re-export it from `crates/rook-core/src/lib.rs`. Its module doc says histories are derived on demand and never stored (ADR 0007, research R1). (verified: cargo test -p rook-core passed)
- [x] T002 [P] Add a Debug-only `ROOK_FIXTURE` value `exercise-history` in `apple/Rook/TestFixtures.swift`, seeded through the engine with the four back squat workouts and the warm-up in quickstart.md's table. Put them on different past days with saved history edits, as `history-long-session` does (research R9). (verified: the new UI test uses it)
- [x] T003 [P] Try a `NavigationLink` inside a `List` section header in `WorkoutHistoryDetail` in `apple/Rook/HistoryProgress.swift`, with a placeholder destination. Check that a tap opens it, going back returns, and it reads as one labelled button with a 44 pt target. If it fails, stop and ask the maintainer about the fallback row (research R6). Remove the placeholder. (verified: UI test: tap, back, and 44 pt target; see plan Revisions)

---

## Phase 2: Foundational (blocks all stories)

- [x] T004 In `crates/rook-core/src/records.rs`, make `counted()`, `Counted`, and `value()` visible inside the crate without changing behavior. `cargo test -p rook-core records` still passes (research R2). (verified: cargo test -p rook-core passed)
- [x] T005 In `crates/rook-core/src/progress.rs`, define the types in data-model.md: `ChartMetric`, `ExerciseHistory`, `HistorySession`, and `ChartValue`. Add the metric list per `MeasureType`, in the order of research R3, and each metric's matching `RecordKind`. (verified: cargo test -p rook-core passed)

**Checkpoint**: The types compile, and records are unchanged.

---

## Phase 3: User Story 1 - See how one exercise is going (Priority: P1) 🎯 MVP

**Goal**: Progress lists exercises. Each opens a page with a Chart menu, a chart across every routine, and its records.

**Independent Test**: With `ROOK_FIXTURE=exercise-history`, Progress shows Barbell back squat with 4 workouts. Its page opens on Estimated 1RM, offers four charts, and names Epley.

### Tests for User Story 1

- [x] T006 [P] [US1] Add table tests in `crates/rook-core/src/progress.rs` against hand-computed values, with at least 12 workouts from two routines and one started empty (FR-002 to FR-006, SC-001):
  - warm-ups (by hand and generated), incomplete, drop, and failure sets; 1, 12, and 13 reps; zero and assisted loads; kg and lb;
  - every measure, including time of longest distance with a tie;
  - two rows of one exercise in a workout give one session; two measures give two histories; two workouts on one day give two sessions;
  - an active workout contributes nothing. (verified: weight and other-measure tables passed)
- [x] T007 [US1] Add a test in `crates/rook-core/src/progress.rs` that each metric with a matching record peaks at exactly that `RecordBook` value for the T006 table (FR-007, SC-002). (verified: peaks_equal_the_records_exactly passed)
- [x] T008 [P] [US1] In `crates/rook-db/tests/workout_store.rs`, extend `records_follow_history_edits_deletions_merges_and_restores` to check histories after the edit, deletion, and merge, and that a restored store gives equal histories (FR-008, SC-003). (verified: check-rust.sh passed)

### Implementation for User Story 1

- [x] T009 [US1] Implement the calculation in `crates/rook-core/src/progress.rs` in one pass over `counted()`, for finished workouts only. It fills data-model.md `ExerciseHistory.exercise_id`, `ExerciseHistory.measure`, `ExerciseHistory.metrics`, `ExerciseHistory.sessions`, `HistorySession.workout_id`, `HistorySession.started_ms`, `HistorySession.values`, `ChartValue.metric`, and `ChartValue.value` (research R2, R3). T006–T008 pass. (verified: cargo test -p rook-core progress passed)
- [x] T010 [US1] In `crates/rook-ffi/src/lib.rs`, add the enum and records in contracts/history-bindings.md and fill `Snapshot.histories` in `snapshot()`. Regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: check-rust.sh and check-apple.sh passed)
- [x] T011 [P] [US1] Add `testExerciseHistoriesWorkThroughTheBindings` to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: two routines give one history with ordered sessions and expected values, and every `workoutId` is in `history`. (verified: transport tests passed in check-apple.sh)
- [x] T012 [US1] Create `apple/Rook/ExerciseProgress.swift` with (research R5, R6, mockup `charts-b.png`):
  - `ChartText`: full metric names, and one formatting function for values in the unit setting, distance unit, or time;
  - the exercise page for an exercise ID and measure: Chart menu picker (a plain name when there is one metric), line or bar chart from zero, a footer naming Epley where it applies and the counting rule, then `RecordsSection`;
  - an ID resolved through `resolvedExerciseID`, a message when a chart has no values, and an empty state when no history remains;
  - localization-ready strings. (verified: UI test and captures reviewed)
- [x] T013 [US1] In `apple/Rook/HistoryProgress.swift`, turn `ProgressViewPage` into the exercise list per `charts-layout.png`: totals, then a row per history with name, workout count, and latest date, sorted by name, with the measure named when an exercise has several. Delete `ProgressMetric`, `ProgressPoint`, `ExerciseSeries`, and the chart code (FR-001, FR-007). (verified: UI test passed)
- [x] T014 [US1] In `apple/Rook/HistoryProgress.swift`, make each exercise header in `WorkoutHistoryDetail` a link to its page when a history exists for that ID and measure, using T003's result; otherwise keep plain text (D2, FR-014). (verified: UI test passed)
- [x] T015 [US1] In `apple/Rook/Records.swift`, remove the Epley sentence from the Records footer, now that the chart footer has it. (verified: footer removed; see plan Revisions)
- [x] T016 [US1] Update the tests these screens change:
  - in `apple/RookUITests/RookUITests.swift`: `testRecordIsMarkedWhenSetAndListedInProgress`, `testCompletedWorkoutIsCorrectedFromHistory`, and `testCustomExercisesAreCreatedMergedAndArchivedWithHistoryKept`;
  - in `apple/RookAccessibilityUITests/AccessibilityUITests.swift`: `auditRecordScreens` opens the exercise page. (verified: check-apple.sh and check-accessibility.sh passed)
- [x] T017 [US1] Add the UI test in `apple/RookUITests/RookUITests.swift` with `ROOK_FIXTURE=exercise-history`: the Progress row and count, the page opening on Estimated 1RM, the four menu names (choose them with `tapHittable`), the Epley footer, and opening the page from History detail and going back. Add its identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (FR-001, FR-004, FR-005, FR-014, SC-005). (verified: passed 8 of 8 repeats at 20–24 s; check-apple.sh passed)

**Checkpoint**: Charts and records work for every exercise, from Progress and History.

---

## Phase 4: User Story 2 - Read the workouts behind the chart (Priority: P1)

**Goal**: The page lists each workout with its sets and charted value, and opens it.

**Independent Test**: With the fixture, the page lists four workouts, newest first. The 80 × 15 workout reads "No estimate", no warm-up is listed, and a row opens its workout.

- [x] T018 [US2] In `crates/rook-ffi/src/lib.rs`, add `counts` to `WorkoutSet`, filled from `counts_as_work()`: data-model.md `WorkoutSet.counts`. Regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: transport test passed)
- [x] T019 [P] [US2] Extend `testExerciseHistoriesWorkThroughTheBindings` in `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: `counts` is true for a completed working set and false for a completed warm-up and an incomplete set. (verified: transport tests passed)
- [x] T020 [US2] Add the Workouts section to `apple/Rook/ExerciseProgress.swift` (FR-009, research R4):
  - newest first, with date, workout name, and the selected chart's value or a plain statement that it has none ("No estimate" for estimated 1RM);
  - counted sets of the matching rows through `WorkoutSet.summary`, joining consecutive identical sets ("3 × 140 kg × 5");
  - each row opens `WorkoutHistoryDetail`, with workouts found through one dictionary per snapshot (research R8). (verified: UI test passed)
- [x] T021 [US2] Extend the UI test in `apple/RookUITests/RookUITests.swift`: row order, set text, "No estimate", no warm-up, a row that opens its workout, and going back to the same chart. (verified: UI test passed)

**Checkpoint**: Every point can be traced to its workout.

---

## Phase 5: User Story 3 - Use the charts with VoiceOver (Priority: P1)

**Goal**: The chart reads a factual summary, and each point reads its date and value.

**Independent Test**: With the fixture, the Estimated 1RM summary gives 3 workouts, the date range, and latest and highest 169.2 kilograms, and changes with the selected chart.

- [x] T022 [US3] In `apple/Rook/ExerciseProgress.swift`, add the summary to `ChartText` and set it as the chart's label. Give each mark a date label and a value with its unit, and add an `AXChartDescriptor` with the same figures (FR-011, FR-012, research R7). (verified: UI test passed)
- [x] T023 [US3] Extend the UI test in `apple/RookUITests/RookUITests.swift` to check the summary for two charts. Check whether marks are exposed to XCUITest: assert one if they are; otherwise check them by hand with VoiceOver or Accessibility Inspector, and record that in the plan (SC-006). (verified: UI test passed; marks are exposed)
- [x] T024 [US3] In `apple/RookAccessibilityUITests/AccessibilityUITests.swift`, audit the Progress list and the exercise page at the default and largest text sizes. Use `raiseAboveTabBar` before auditing list rows. Check machine load first, then run `bash scripts/check-accessibility.sh` (FR-013, SC-006). (verified: 8 of 8 audits passed)

**Checkpoint**: The charts can be used without seeing them.

---

## Phase 6: User Story 4 - Switch between kg and lb (Priority: P2)

**Goal**: Charts follow the unit setting, and sets read as entered.

**Independent Test**: With the fixture, choosing lb in Settings changes the charted values and summary, and "285 lb × 6" doesn't change.

- [x] T025 [US4] Extend the UI test in `apple/RookUITests/RookUITests.swift`: choose lb in Settings, return to the page, and check a charted value, the summary's unit, and the unchanged "285 lb × 6" (FR-010, SC-006). (verified: UI test passed)
- [x] T026 [US4] In `apple/Rook/ExerciseProgress.swift`, confirm that the axis, marks, list, and summary all use `ChartText`'s formatting function, and fix any that don't. T025 passes. (verified: one ChartText function; UI test passed)

**Checkpoint**: All four stories work.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [x] T027 [P] Add an ignored timing test to `crates/rook-core/src/progress.rs`: 1,000 workouts of 20 sets build in under 50 ms. Run `cargo test --release -p rook-core progress -- --ignored` (SC-004). (verified: passed in release)
- [x] T028 Measure opening time on a long history (SC-004, research R8). Then delete the generated backup and record the measurement in the plan:
  - an ignored test in `crates/rook-db/tests/workout_store.rs` writes a synthetic 1,000-workout encrypted backup under `target/`;
  - a Debug-only `long-history` fixture in `apple/Rook/TestFixtures.swift` restores the file named by `ROOK_FIXTURE_FILE`;
  - `scripts/run-fixture.sh` passes that variable through. (verified: 0.57 s to open; see plan SC-004; backup deleted)
- [x] T029 [P] Update `DESIGN.md` for the exercise list, the exercise page, the Chart menu, and the linked History headers. (verified: DESIGN.md updated)
- [x] T030 Build with `OTHER_SWIFT_FLAGS='$(inherited) -Xfrontend -warn-long-expression-type-checking=150'`, and split any view it flags in `apple/Rook/ExerciseProgress.swift` or `apple/Rook/HistoryProgress.swift`. (verified: no type-check warnings)
- [x] T031 Review the diff for FR-007, FR-012, and FR-015: no counting or metric rules in Swift; no judgment, prediction, or comparison in copy; no network, telemetry, notification, or logging code. (verified: diff review)
- [x] T032 Run the covering checks, then the walk-through in [quickstart.md](quickstart.md), including dark mode:
  - `bash scripts/check-rust.sh`
  - `cargo +1.91 check --workspace --all-targets --all-features --locked`
  - `SIMULATOR_UDID=<dedicated> bash scripts/check-apple.sh`
  - `bash scripts/check-repository.sh` (verified: all four passed; walk-through steps 1–9 covered by the UI test and temporary simulator checks, step 10 by captures and the audit)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T003 comes before T014 and can change its design.
- **Foundational (Phase 2)**: T004 → T005; blocks every story.
- **US1 (Phase 3)**: after Phase 2. T006–T008 → T009 → T010 → T012 → T013 → T014 → T016 → T017.
- **US2 (Phase 4)**: after T012; T018 → T020 → T021.
- **US3 (Phase 5)**: after T012. T024 also needs T020, so it audits the finished page.
- **US4 (Phase 6)**: after T020 and T022, because it checks their text.
- **Polish (Phase 7)** and **TV01–TV03**: after the stories.

### Within Each User Story

- Write each Rust test first and confirm it fails, then implement.
- Core before FFI before Swift; regenerate the bindings after each FFI change.
- T017, T021, T023, and T025 edit the same UI test, in order. T011 and T019 edit the same transport test, in order.

### Parallel Opportunities

- T002 and T003 alongside Phase 2.
- T008 alongside T006 and T007, which share a file.
- T011 alongside T012; T019 alongside T020.
- T027 and T029 together.

## Parallel Example: User Story 1

```text
After T010: run T011 (transport test) alongside T012 (exercise page).
```

## Implementation Strategy

### MVP First (User Story 1)

1. Phases 1–2, then Phase 3.
2. Validate with quickstart steps 1, 3, and 7. Stop for review if anything departs from the mockups.

### Incremental Delivery

The plan suggests one PR for all phases. US1 alone would replace today's per-workout values without the list that explains them, so US2 should ship with it.

---

## Notes

- `AGENTS.md` overrides the core template's "commit after each task": agents leave all changes uncommitted for maintainer review.
- Use a dedicated simulator (`SIMULATOR_UDID`), and check `ps` for other projects' UI runs before UI tests.
- The new UI test should stay under 60 s on hosted CI (#126). Record its time.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T009 … (verified: cargo test -p rook-core progress passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.

## Phase N+1: Verification and documentation

- [x] TV01 Fill the Verification table in `specs/006-exercise-history-charts/plan.md` with each command, result, and evidence. (verified: plan Verification table filled)
- [x] TV02 Update directly related documentation and the Unreleased section of `CHANGELOG.md`: `docs/architecture.md`, `PRODUCT.md`, `PROJECT-BRIEF.md`, and `README.md`. (verified: CHANGELOG, PRODUCT, PROJECT-BRIEF, README, and docs/architecture.md updated)
- [x] TV03 Check R-20 in `docs/release-alpha.md` and #30's criteria against the evidence. Change issues only with authorization. (verified: R-20's wording already fits; #30 ticked with an evidence comment and closed, and #97 ticked, authorized by the maintainer 2026-12-24)
