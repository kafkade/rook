---
description: "Task list for spec 005: estimated 1RM and personal records"
---

# Tasks: Estimated 1RM and personal records

**Input**: Design documents from `specs/005-personal-records/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contracts](contracts/), [quickstart](quickstart.md))

**Prerequisites**:

- Spec accepted 2026-12-23 (D1 = C, D2 = B, D3 = B, D4 = A, D5 = C with mockup A).
- Plan and the Progress records list mockup accepted 2026-12-23.
- Implementation not yet authorized.

**Tests**: Included. The plan's Verification table names a check for every FR and SC, and `AGENTS.md` requires Rust and native checks for binding changes.

**Organization**: Shared foundations first (record types, Epley, counting and ordering, binding types), then one phase per user story in spec priority order.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 see a record when I set it, US2 see my records for an exercise, US3 records stay true after corrections (from spec.md)

## Path Conventions

- **Rust**: `crates/rook-core/src/` (unit tests in each module's `tests`), `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`.
- **Swift**: `apple/Rook/`, `apple/RookKit/Tests/RookKitTests/`, `apple/RookUITests/`, `apple/RookAccessibilityUITests/`.
- **Generated bindings** under `apple/RookKit/Sources/` are regenerated with `bash scripts/build-apple.sh simulator`, never edited.

---

## Phase 1: Setup

- [x] T001 Create `crates/rook-core/src/records.rs`, and declare and re-export it from `crates/rook-core/src/lib.rs`. Its module doc says records are derived on demand and never stored (ADR 0007, research R1). (verified: cargo test -p rook-core records passed)
- [x] T002 [P] Add a Debug-only `ROOK_FIXTURE` value `records-history` in `apple/Rook/TestFixtures.swift`, seeded through the engine (research R10):
  - a routine with `rook:barbell-back-squat`;
  - a finished baseline workout with 140 kg × 5 and 100 kg × 12 completed;
  - an active workout from the same routine with 140 × 5 and 145 × 5, not completed. (verified: testRecordIsMarkedWhenSetAndListedInProgress and record audits use it)

---

## Phase 2: Foundational (blocks all stories)

- [x] T003 Define `RecordKind` in `crates/rook-core/src/records.rs` with every variant in data-model.md `RecordKind`, and a function mapping each `MeasureType` to its record kinds per that table (D1 = C, no pace). (verified: every_set_in_the_table_gets_exactly_the_expected_markers)
- [x] T004 Implement `estimated_one_rep_max(weight_kg, reps) -> Option<f64>` in `crates/rook-core/src/records.rs` per research R4 (FR-003). (verified: epley_covers_one_to_twelve_reps_and_nothing_else)
- [x] T005 Implement the counted-set walk in `crates/rook-core/src/records.rs` per research R2. It yields each set with its series (data-model.md `Series.exercise_id`, `Series.measure`), its workout, and its order:
  - finished workouts by `started_ms`, then ID, then row, then set;
  - the active workout last;
  - only sets where `counts_as_work()` is true. (verified: order_is_start_then_row_then_set_and_the_active_workout_is_last)
- [x] T006 [P] Add unit tests in `crates/rook-core/src/records.rs`:
  - Epley at 1, 5, 12, and 13 reps, and zero and negative weight (FR-003);
  - the walk skips hand-marked and generated warm-ups and incomplete sets, keeps drop and failure sets, splits measures into series, and orders two rows of one exercise in a workout and the active workout last (FR-002, FR-006, FR-007). (verified: cargo test -p rook-core records passed, 52-row table)
- [x] T007 In `crates/rook-ffi/src/lib.rs`, add the `RecordKind` enum (mirrored) and the pure `estimated_one_rep_max` export per contracts/records-bindings.md. Regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: testRecordsWorkThroughTheBindings)

**Checkpoint**: The core can enumerate counted sets in record order, and Swift sees the record types.

---

## Phase 3: User Story 1 - See a record when I set it (Priority: P1) 🎯 MVP

**Goal**: A completed set that beats every earlier counted set shows the quiet record line, in the active workout and in History.

**Independent Test**: With `ROOK_FIXTURE=records-history`, completing 145 × 5 shows "Record · Heaviest weight · Estimated 1RM"; 140 × 5 shows none; after Finish, History shows the line on 145 × 5 and none on the baseline.

### Tests for User Story 1

- [x] T008 [P] [US1] Add marker tests in `crates/rook-core/src/records.rs` (FR-004, FR-005, FR-007, FR-013, SC-001):
  - every record kind for each measure beats strictly; ties keep the earliest;
  - the first session is a baseline with no markers, including an active first session (D3);
  - a later best never removes an earlier marker (D4);
  - `MostRepsAtWeight` follows the at-or-above rule (D2) and is omitted when `HeaviestWeight` is present;
  - `BestSessionVolume` never appears as a marker;
  - the fixture table covers at least 50 sets across every measure. (verified: cargo test -p rook-core records passed)

### Implementation for User Story 1

- [x] T009 [US1] Implement `RecordBook::build(workouts)` in `crates/rook-core/src/records.rs`, producing data-model.md `RecordBook.markers` per research R3, R5, and R6 with per-series running bests. (verified: cargo test -p rook-core records passed)
- [x] T010 [US1] In `crates/rook-ffi/src/lib.rs`, build the book in `snapshot()` and pass its markers to `Workout::resolve`, filling `WorkoutSet.records` for history and active workouts per contracts/records-bindings.md (empty for `HistoryEdit` drafts). Regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: testRecordsWorkThroughTheBindings; HistoryEdit passes no markers)
- [x] T011 [P] [US1] Add `testRecordsWorkThroughTheBindings` to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: after a baseline workout, completing a heavier set returns `records` containing `heaviestWeight` and `estimatedOneRepMax`; `estimatedOneRepMax(weightKg: 145, reps: 5)` is about 169.17; 13 reps returns nil. (verified: swift test, 6 transport tests passed)
- [x] T012 [US1] Create `apple/Rook/Records.swift` per research R8 and mockup A:
  - `RecordText`: type names and the VoiceOver label "Record: heaviest weight, estimated 1RM";
  - `RecordLine`: a drawn summit shape sized with `@ScaledMetric`, **Record**, and the names in `RookColor.secondary`, wrapping at large sizes, never in the tint;
  - identifier `record-line-{position}-{index}`; localization-ready strings. (verified: check-apple.sh passed)
- [x] T013 [US1] Show `RecordLine` under the plate line in `SetRow` (standard and accessibility layouts) in `apple/Rook/WorkoutView.swift`, and on History detail set rows in `apple/Rook/HistoryProgress.swift` (FR-008, FR-009). (verified: testRecordIsMarkedWhenSetAndListedInProgress passed)
- [x] T014 [US1] Add UI test `testRecordIsMarkedWhenSetAndListedInProgress` in `apple/RookUITests/RookUITests.swift` with `ROOK_FIXTURE=records-history`:
  - completing set 2 (145 × 5) shows the record line with its VoiceOver label;
  - set 1 (140 × 5) shows none;
  - un-completing set 2 removes the line;
  - after Finish, History detail shows the line on 145 × 5 only. (verified: check-apple.sh, 48 native tests passed; VoiceOver text is the completion value, see plan Revisions)

  Add the identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (FR-008, FR-009, SC-005).

**Checkpoint**: Records show when they happen and in History; this is a viable increment on its own.

---

## Phase 4: User Story 2 - See my records for an exercise (Priority: P1)

**Goal**: Progress lists the chosen exercise's current records, with the set and date that hold each, and rep records per weight.

**Independent Test**: With the fixture finished, Progress › Barbell back squat shows heaviest weight 145 kg, estimated 1RM 169.2 kg, best set volume 1,200 kg, best session volume 1,900 kg, and most reps 145 kg × 5 and 100 kg × 12. Tapping a row opens its workout.

### Tests for User Story 2

- [x] T015 [P] [US2] Add series tests in `crates/rook-core/src/records.rs` (FR-004, FR-005, FR-011):
  - data-model.md `SeriesRecords.records` holds one entry per kind with a value, in order, each held by its earliest set;
  - `SeriesRecords.reps_at_weight` is the at-or-above frontier, heaviest first;
  - best session volume is held by the workout, with `RecordEntry.set_id` none;
  - lb-entered holders keep `RecordEntry.weight_unit` and canonical `RecordEntry.value`;
  - distance holders keep `RecordEntry.distance_unit`. (verified: series_list_the_current_bests_with_the_earliest_holder, entered_units_and_measures_stay_separate)

### Implementation for User Story 2

- [x] T016 [US2] Extend `RecordBook::build` in `crates/rook-core/src/records.rs` to produce data-model.md `RecordBook.series`: `SeriesRecords.records` and `SeriesRecords.reps_at_weight`, with every `RecordEntry` field (`kind`, `value`, `workout_id`, `started_ms`, `set_id`, `weight_kg`, `reps`, `weight_unit`, `distance_unit`) per research R3, R6, and R7. (verified: cargo test -p rook-core records passed)
- [x] T017 [US2] In `crates/rook-ffi/src/lib.rs`, add the `RecordEntry` and `SeriesRecords` records and `Snapshot.records` per contracts/records-bindings.md. Regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: testRecordsWorkThroughTheBindings)
- [x] T018 [P] [US2] Extend `testRecordsWorkThroughTheBindings` in `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: `snapshot.records` has the back squat series with the expected entries and rep frontier. (verified: testRecordsWorkThroughTheBindings)
- [x] T019 [US2] Add `RecordsSection` to `apple/Rook/Records.swift`, per the approved `records-list.png` and research R7–R8:
  - a "Records" section with value, holder set, and date;
  - a "Most reps at a weight" section;
  - footers naming Epley and the counting rule;
  - values in the holder's entered unit, and session volume in the settings unit;
  - each row is a `NavigationLink` to that workout's `WorkoutHistoryDetail`;
  - identifiers `record-{kind}` and `reps-at-{index}`. (verified: record audits passed at both sizes)
- [x] T020 [US2] Show `RecordsSection` after the chart and its rows in `ProgressViewPage` in `apple/Rook/HistoryProgress.swift`, for the selected series found in `snapshot.records`. (verified: testRecordIsMarkedWhenSetAndListedInProgress passed)
- [x] T021 [US2] Extend `testRecordIsMarkedWhenSetAndListedInProgress` in `apple/RookUITests/RookUITests.swift`: Progress shows the five values from this phase's Independent Test, and tapping heaviest weight opens today's workout (FR-010). (verified: testRecordIsMarkedWhenSetAndListedInProgress passed)

**Checkpoint**: The marker and the list both work.

---

## Phase 5: User Story 3 - Records stay true after corrections (Priority: P2)

**Goal**: Edits, deletions, merges, and restores give the same records as a fresh computation.

**Independent Test**: Correct a mistyped 1000 kg × 5 to 100 kg × 5 in the history editor; records and markers fall back to the true bests.

### Tests for User Story 3

- [x] T022 [P] [US3] Add recompute tests in `crates/rook-core/src/records.rs`: after a history edit (`HistoryEdit`), a deleted workout, and a merge (`merge_exercises`), the book equals one built from scratch, and markers on later workouts update (FR-012, SC-003). (verified: records_follow_history_edits_deletions_merges_and_restores in rook-db, see plan Revisions)
- [x] T023 [P] [US3] Add a restore test in `crates/rook-db/tests/workout_store.rs`: the book built from a store and from its backup restored on a replacement device with another key are equal (FR-012, SC-003). (verified: records_follow_history_edits_deletions_merges_and_restores passed)

### Implementation for User Story 3

- [x] T024 [US3] Confirm that no record data is cached or stored anywhere, so recomputation is automatic. Fix any place the book could be stale in `crates/rook-ffi/src/lib.rs` (FR-001, FR-012). (verified: review; snapshot() builds the book on every call and nothing is stored)

**Checkpoint**: All three stories work; records stay correct after corrections.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [x] T025 [P] Add the SC-004 timing test to `crates/rook-core/src/records.rs` (`#[ignore]`): 1,000 synthetic workouts × 20 sets build in under 50 ms. Run it with `cargo test --release -p rook-core records -- --ignored` (research R9). (verified: cargo test --release -p rook-core records -- --ignored passed)
- [x] T026 [P] Extend `apple/RookAccessibilityUITests/AccessibilityUITests.swift` to audit the `records-history` workout with a record line, History detail, and Progress Records at the default and largest text sizes. Run `bash scripts/check-accessibility.sh` (FR-015, SC-006). (verified: check-accessibility.sh, 8 audits passed)
- [x] T027 [P] Record the record line and records section in `.impeccable/surfaces/active-workout.md`, and in `DESIGN.md` only if they add a token or component. (verified: surface brief updated; no new DESIGN.md token)
- [x] T028 Build the app with `-Xfrontend -warn-long-expression-type-checking=150`, and split any view it flags in `apple/Rook/Records.swift`, `apple/Rook/WorkoutView.swift`, or `apple/Rook/HistoryProgress.swift`. (verified: no type-check warnings)
- [x] T029 Review the change for FR-014 and FR-016: no streak, badge, sound, notification, animation, network, telemetry, or logging code, and `estimated_one_rep_max` is pure. (verified: diff review; estimated_one_rep_max is pure)
- [x] T030 Run the covering checks, then walk through [quickstart.md](quickstart.md):
  - `bash scripts/check-rust.sh`
  - `cargo +1.91 check --workspace --all-targets --all-features --locked`
  - `SIMULATOR_UDID=<dedicated> bash scripts/check-apple.sh`
  - `bash scripts/check-repository.sh` (verified: check-rust.sh, cargo +1.91 check, check-apple.sh, check-repository.sh passed; quickstart flows covered by the UI test and audits)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: after T001; blocks every story. T003 → T004 → T005 (same file); T007 after T003–T004.
- **US1 (Phase 3)**: after Phase 2.
- **US2 (Phase 4)**: after T009 (it extends the same build), T010 (same snapshot), and T012 (`Records.swift`). T021 extends T014's UI test.
- **US3 (Phase 5)**: after T009 and T016.
- **Polish (Phase 6)** and **TV01–TV03**: after the desired stories.

### Within Each User Story

- Write each test first and confirm it fails, then implement.
- Core before FFI before Swift; regenerate the bindings after each FFI change.
- T014 and T021 edit the same UI test, in order. T011 and T018 edit the same transport test, in order.

### Parallel Opportunities

- T002 alongside Phase 2.
- T006 alongside T007.
- In US1: T008 first; T011 alongside T012–T013.
- In US2: T015 first; T018 alongside T019–T020.
- In US3: T022 and T023 together.
- In Polish: T025, T026, and T027 together.

## Parallel Example: User Story 2

```text
After T017: run T018 (transport test) alongside T019 (RecordsSection) and T020 (Progress placement).
```

## Implementation Strategy

### MVP First (User Story 1)

1. Phases 1–2, then Phase 3.
2. Validate with quickstart steps 1–5 and the US1 part of the UI test. Stop for review.

### Incremental Delivery

The plan suggests one PR covering all phases, since the Rust and Swift halves are only meaningful together. US1 and US2 can still be reviewed in order within it.

---

## Notes

- [P] tasks touch different files and have no incomplete dependencies.
- `AGENTS.md` overrides the core template's "commit after each task": agents leave all changes uncommitted for maintainer review.
- Use a dedicated simulator (`SIMULATOR_UDID`), and check `ps` for other projects' UI runs before UI tests.
- Stop at each checkpoint to validate the story independently.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T008 … (verified: cargo test -p rook-core records passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.

## Phase N+1: Verification and documentation

- [x] TV01 Fill the plan's Verification table with each command, result, and evidence. (verified: plan Verification table filled)
- [x] TV02 Update directly related documentation and the Unreleased section of `CHANGELOG.md`:
  - `docs/architecture.md`: the record book, derived and never stored;
  - `PRODUCT.md`: capabilities. (verified: CHANGELOG, PRODUCT.md, docs/architecture.md updated)
- [x] TV03 Update the release contract or issue checklists (R-19, #29) only as far as the evidence supports, and change issues only with authorization. (verified: release contract unchanged (R-19 wording already fits); #29 acceptance criteria ticked with an evidence comment and closed as completed, and #97 ticked, authorized by the maintainer 2026-12-23)
