---
description: "Task list for spec 004: warm-up set generator"
---

# Tasks: Warm-up set generator

**Input**: Design documents from `specs/004-warmup-set-generator/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contracts](contracts/), [quickstart](quickstart.md))

**Prerequisites**:

- Spec accepted 2026-12-22 (D1 = A, D2 = B, D3 = A, D4 = A).
- Plan accepted 2026-12-22.
- The scheme editor mockup (`warmups-scheme.png`, research R10) is not yet approved; T038 waits for that approval.
- Implementation is not yet authorized.

**Tests**: Included. The plan's Verification table names a check for every FR and SC, and `AGENTS.md` requires Rust and native checks for binding changes.

**Organization**: Shared foundations first (scheme and set types, validation, settings field, versions, binding records), then one phase per user story in spec priority order.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 add warm-ups toward today's working weight, US2 warm-ups never count as work, US3 my own warm-up scheme (from spec.md)

## Path Conventions

- **Rust**:
  - `crates/rook-core/src/` (unit tests in each module's `tests`);
  - `crates/rook-db/src/lib.rs` (its `tests` module holds version and migration tests);
  - `crates/rook-db/tests/workout_store.rs`;
  - `crates/rook-ffi/src/lib.rs`.
- **Swift**: `apple/Rook/`, `apple/RookKit/Tests/RookKitTests/`, `apple/RookUITests/`, `apple/RookAccessibilityUITests/`.
- **Generated bindings** under `apple/RookKit/Sources/` are regenerated with `bash scripts/build-apple.sh simulator`, never edited.

---

## Phase 1: Setup

- [x] T001 Create `crates/rook-core/src/warmups.rs`, and declare and re-export it from `crates/rook-core/src/lib.rs`. Its module doc says it owns the warm-up scheme, the target rule, and rounding through `plates` (research R1). (verified: cargo test -p rook-core passed (89))
- [x] T002 [P] Add a Debug-only `ROOK_FIXTURE` value `warmup-workout` in `apple/Rook/TestFixtures.swift`, seeded through the engine (research R11): (verified: fixture seeds testWarmUpsAreAddedFromTheExerciseMenu and the warm-up audits)
  - unit kg; default inventories and scheme;
  - a routine "Squat day" with `rook:barbell-back-squat`, 3 sets × 5 reps at 140 kg;
  - a workout started from that routine, with no set completed and rest skipped.

---

## Phase 2: Foundational (blocks all stories)

- [x] T003 In `crates/rook-core/src/warmups.rs`, define `WarmupScheme` and `WarmupStep` per data-model.md `WarmupScheme.steps`, `WarmupStep.percent`, and `WarmupStep.reps`, with serde `deny_unknown_fields`. Add `WarmupScheme::default()` (the FR-012 default in data-model.md) and `is_default`. (verified: warmups::tests::the_default_scheme_matches_the_spec_and_validates)
- [x] T004 Implement `WarmupScheme::validate` in `crates/rook-core/src/warmups.rs` for every rule in data-model.md `WarmupScheme.steps`, `WarmupStep.percent`, and `WarmupStep.reps`. It returns typed `ValidationError` messages that name the rule, not the data (FR-011). (verified: warmups::tests::invalid_schemes_are_refused)
- [x] T005 Add `Settings.warmups` in `crates/rook-core/src/lib.rs` (serde default; omitted while `is_default`) and validate it in `Archive::validate`, next to `plates`. (verified: rook-db version test; default scheme not written)
- [x] T006 Add `WorkoutSet.generated` in `crates/rook-core/src/lib.rs` per data-model.md `WorkoutSet.generated`: (verified: warmups::tests::a_generated_set_must_be_a_warm_up)
  - serialized only when true;
  - initialized `false` in `WorkoutSet::new` and in every `WorkoutSet { … }` literal in `crates/`;
  - `Workout::validate` rejects a generated set whose kind isn't warm-up;
  - `copy_values` doesn't copy it.
- [x] T007 Bump `ARCHIVE_VERSION` to 10 in `crates/rook-core/src/lib.rs`. Make `parse_archive` in `crates/rook-db/src/lib.rs` read versions 5–9 unchanged, per contracts/archive-v10.md, and update its version comment. (verified: schema_ten_stores_and_version_nine_archives_read_with_the_default_scheme_and_mark_schema_eleven)
- [x] T008 Bump `SCHEMA_VERSION` to 11 in `crates/rook-db/src/lib.rs`: add a `PLATES_SCHEMA = 10` constant and a 10 → 11 step through `bump_schema` (records unchanged). Extend the schema doc comment for `Settings.warmups` and `WorkoutSet.generated`. (verified: same test; interrupted bump leaves schema 10)
- [x] T009 [P] Add version tests to the `tests` module of `crates/rook-db/src/lib.rs`: (verified: cargo test -p rook-db --lib passed (31))
  - a schema 10 store opens as 11 with identical records and the default scheme;
  - an interrupted 10 → 11 bump (via `before_migration_commit`) leaves schema 10;
  - archives 5–9 parse with the default scheme and no generated sets;
  - archive 10 round-trips with a custom scheme and a generated set;
  - an archive with the default scheme and no generated sets has neither field;
  - a generated non-warm-up set is rejected as invalid records;
  - archive 11 and schema 12 are refused with the "newer rook version" messages.
- [x] T010 [P] Add unit tests in `crates/rook-core/src/warmups.rs`: the default equals FR-012 and validates, and each rule in T004 is rejected (FR-011, FR-012). (verified: warmups tests passed (11))
- [x] T011 In `crates/rook-ffi/src/lib.rs`, add the `WarmupStep` and `WarmupScheme` records, `WorkoutSet.generated`, `Snapshot.warmups` (always populated), and the `default_warmup_scheme` export, per contracts/warmup-bindings.md. (verified: cargo clippy --workspace passed; Swift transport test reads snapshot.warmups)
- [x] T012 Regenerate the Swift bindings with `bash scripts/build-apple.sh simulator`, and confirm that `apple/RookKit` and the app build. (verified: bash scripts/build-apple.sh simulator; Debug build with -warn-long-expression-type-checking=150, no warnings)

**Checkpoint**: Stores and backups carry the scheme and generated marks, with the right versions; snapshots show the default scheme in Swift.

---

## Phase 3: User Story 1 - Add warm-ups toward today's working weight (Priority: P1) 🎯 MVP

**Goal**: The exercise menu adds rounded warm-up sets before the first working set in two taps, and redoes them for a new target.

**Independent Test**: With `ROOK_FIXTURE=warmup-workout`, the back squat's menu reads "Add warm-ups · to 140 kg". Tapping it adds W rows 20 × 10, 55 × 5, 85 × 3, and 112.5 × 2 before set 1, none completed, and the menu then reads "Redo warm-ups".

### Tests for User Story 1

- [x] T013 [P] [US1] Add target tests in `crates/rook-core/src/warmups.rs` (research R3; FR-002): (verified: warmups::tests::the_target_is_the_heaviest_set_that_is_not_a_warm_up)
  - the heaviest non-warm-up set wins, completed or not;
  - mixed units compare in kg and keep the winner's entered unit;
  - ties take the first set;
  - a set with no entered unit uses the settings unit;
  - zero, empty, and warm-up-only rows give none.
- [x] T014 [P] [US1] Add a rounding table in `crates/rook-core/src/warmups.rs` with at least 40 targets (research R4; FR-003, FR-004, SC-002): (verified: steps_round_to_the_nearest_load_the_plates_make, ties_round_lighter_and_loads_at_the_target_are_dropped, every_generated_load_is_reachable_lighter_and_ascending (110 targets, 300+ schemes checked))
  - 100, 140, and 30 kg, and 225 lb, with the default scheme and default inventories;
  - 102.5 × 35% (rounded to hundredths first);
  - a tie rounds to the lighter load; a load below the bar becomes the bar;
  - loads at or above the target are dropped; percentage duplicates are dropped; repeated empty-bar steps are kept;
  - a custom 15 kg bar; an inventory without 2.5 kg plates; lb inventories;
  - a target equal to the bar fails with the "nothing lighter" error.

  Every expected load is asserted reachable with `PlateInventory::loading`.
- [x] T015 [P] [US1] Add `add_warmups` tests in `crates/rook-core/src/warmups.rs` (research R7; FR-001, FR-005, FR-006, FR-007): (verified: warm_ups_go_before_the_first_working_set_and_redo_replaces_only_incomplete_ones, warm_ups_use_the_entered_unit_and_the_chosen_bar, refused_warm_ups_change_nothing)
  - ineligible rows (dumbbell, bodyweight, timed, no equipment) are refused;
  - new sets go before the first non-warm-up set and after hand-marked warm-ups;
  - each new set has kind warm-up, `generated`, the step's reps, the entered unit, no effort or note, is not completed, and loads ascend;
  - a redo replaces only incomplete generated sets;
  - the set limit, no target, and nothing lighter each leave the workout unchanged;
  - rest and pause are unchanged;
  - the returned count matches the sets added.

### Implementation for User Story 1

- [x] T016 [US1] Implement `warmup_target` in `crates/rook-core/src/warmups.rs` per research R3, returning data-model.md `WarmupTarget.value` and `WarmupTarget.unit`. It works over a slice of (load in kg, entered unit, kind) inputs, so stored sets and Swift's displayed values share it. (verified: target tests)
- [x] T017 [US1] Implement the loads in `crates/rook-core/src/warmups.rs` per research R4, using `PlateInventory::loading` with `PlateSettings::bar_for(exercise_id, unit)`. Results go into generated sets per data-model.md "Generated warm-up" and `WorkoutSet.generated`. (verified: rounding tests)
- [x] T018 [US1] Implement `Workout::add_warmups(row_id, exercise, settings) -> Result<u32, ValidationError>` in `crates/rook-core/src/warmups.rs` per research R7. Eligibility comes from `offers_plate_calculator`, and everything is computed before any change. (verified: add_warmups tests)
- [x] T019 [US1] Add `Database::add_warmups(workout_exercise_id)` in `crates/rook-db/src/lib.rs`: one immediate transaction that reads the archive, finds the catalog exercise, calls `Workout::add_warmups`, and stores the workout. Add a store test in `crates/rook-db/tests/workout_store.rs` showing that the sets persist across reopen and that a refused call leaves the stored workout identical. (verified: warm_ups_and_the_scheme_persist_validate_and_restore_on_a_replacement_device)
- [x] T020 [US1] In `crates/rook-ffi/src/lib.rs`, add `RookEngine::add_warmups`, the `WarmupSource` and `WarmupTarget` records, and the pure `warmup_target` export, per contracts/warmup-bindings.md (invalid input returns `Operation` and never panics). Then regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: bash scripts/build-apple.sh simulator; rook-ffi tests passed (2))
- [x] T021 [P] [US1] Add `testWarmUpsWorkThroughTheBindings` to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: (verified: swift test EngineTests passed (5))
  - `warmupTarget` for three 140 kg sets returns 140 kg;
  - `addWarmups` adds four generated warm-ups with the expected loads;
  - `snapshot.warmups` equals `defaultWarmupScheme()`.
- [x] T022 [US1] Add `EngineCommand.addWarmups(String)` in `apple/Rook/Storage.swift`. Add `RookModel.warmupTarget(for:)` in `apple/Rook/AppModel.swift`, built from `fields(for:)` (drafts included), parsing each row's load and entered unit (research R8). (verified: UI test reads the target subtitle)
- [x] T023 [US1] In `ExerciseHeader`'s actions menu in `apple/Rook/WorkoutView.swift`, add the warm-up button between Rest timer and Move up for eligible rows (`offersPlateCalculator`), per research R8: (verified: testWarmUpsAreAddedFromTheExerciseMenu; VoiceOver label carries the subtitle (plan Revisions))
  - "Add warm-ups", or "Redo warm-ups" when any set is generated;
  - the subtitle "to {target}";
  - disabled with "Enter a working weight first" when there is no target;
  - identifier `warmups-{position}`; localization-ready strings.

  On success, post the VoiceOver announcement "Added N warm-up sets" (FR-014).
- [x] T024 [US1] Add UI test `testWarmUpsAreAddedFromTheExerciseMenu` in `apple/RookUITests/RookUITests.swift` with `ROOK_FIXTURE=warmup-workout`: (verified: testWarmUpsAreAddedFromTheExerciseMenu passed (19 s); in REQUIRED_NATIVE_TESTS)
  - open `exercise-actions-0`, check the item's label contains "to 140 kg", and tap it with `tapHittable`;
  - rows 0–3 are W with weights 20, 55, 85, and 112.5, and set 1 is 140;
  - the menu now reads "Redo warm-ups".

  Add the identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (FR-001, FR-005, SC-001).

**Checkpoint**: User Story 1 works with the default scheme and inventories, and is a viable increment on its own.

---

## Phase 4: User Story 2 - Warm-ups never count as work (Priority: P1)

**Goal**: Generated warm-ups stay out of volume, Progress, usage, and records; lose their mark when their kind changes; and don't shift the next workout's sets (D2).

**Independent Test**: After a session with four generated warm-ups and three working sets of 140 × 5:

- volume is 2,100 kg;
- the next workout from the routine prefills three working 140 × 5 sets with Previous 140 × 5;
- a warm-up changed to working counts as work.

### Tests for User Story 2

- [x] T025 [P] [US2] Add exclusion tests in `crates/rook-core/src/warmups.rs`: a workout with completed generated warm-ups has the same `volume_kg` and usage counts as without them, and the same completed-set count plus the warm-ups (FR-008, SC-003). (verified: completed_warm_ups_count_as_sets_but_not_as_work)
- [x] T026 [P] [US2] Add matching tests in `crates/rook-core/src/lib.rs` and `crates/rook-core/src/live.rs` (research R6; FR-010, SC-004). After a finished session with four generated plus three working sets: (verified: generated_warm_ups_are_left_out_when_matching_sets_between_sessions, a_session_with_only_generated_warm_ups_completed_is_not_the_previous_one, the_next_session_skips_generated_warm_ups_but_keeps_hand_marked_ones)
  - `from_routine` (3 planned) gives working kinds and a 140 × 5 prefill;
  - `add_exercise` creates 3 working sets;
  - `Routine::from_workout` plans 3 sets;
  - a session that completed only generated sets doesn't count as the previous session;
  - hand-marked warm-ups still match by position, as before.
- [x] T027 [P] [US2] Add mark tests in `crates/rook-core/src/history.rs` and `crates/rook-db/tests/workout_store.rs` per data-model.md `WorkoutSet.generated` (FR-009): (verified: a_kind_change_makes_a_generated_warm_up_ordinary_and_other_edits_keep_it; store test kind change)
  - a kind change clears `generated`, live and in the history editor;
  - weight, reps, effort, note, and completion changes keep it;
  - Add set never copies it.

### Implementation for User Story 2

- [x] T028 [US2] Apply data-model.md `WorkoutSet.generated`'s kind-change transition: clear the mark in `Database::set_set_kind` in `crates/rook-db/src/lib.rs` and in `HistoryEdit::set_kind` in `crates/rook-core/src/history.rs`. (verified: history and store tests above)
- [x] T029 [US2] Make `PreviousSessions::set` and its "performed" check, and `Workout::from_routine`'s kind repeat, use non-generated positions in `crates/rook-core/src/lib.rs` (research R6). (verified: matching tests above)
- [x] T030 [US2] Make `Workout::add_exercise`'s set count and kinds, and `Routine::from_workout`'s set count, skip generated sets in `crates/rook-core/src/live.rs` (research R6). (verified: matching tests above)
- [x] T031 [US2] In `crates/rook-ffi/src/lib.rs`, make `resolve` give generated sets no Previous value and other sets the Previous value at their non-generated position. Add an FFI unit test in its `tests` module, then regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: generated_warm_ups_have_no_previous_and_working_sets_match_working_sets)

**Checkpoint**: Generated warm-ups never count as work and never distort later workouts.

---

## Phase 5: User Story 3 - My own warm-up scheme (Priority: P2)

**Goal**: The lifter edits the one scheme in Settings › Warm-ups, and generation follows it.

**Independent Test**: Change the scheme to bar × 5, bar × 5, 50% × 5, 70% × 3, 85% × 1. Relaunch, and adding warm-ups for 100 kg gives exactly those loads; Restore default brings back the default.

### Tests for User Story 3

- [x] T032 [P] [US3] Add a store test in `crates/rook-db/tests/workout_store.rs` (FR-011, FR-013, SC-006): (verified: warm_ups_and_the_scheme_persist_validate_and_restore_on_a_replacement_device)
  - `replace_warmup_scheme` persists across reopen;
  - an invalid scheme leaves the stored settings identical;
  - backup → restore into a fresh store with another key returns the scheme and generated marks.
- [x] T033 [P] [US3] Add a custom-scheme generation test in `crates/rook-core/src/warmups.rs`: User Story 3's scheme at 100 kg gives bar × 5, bar × 5, 50 × 5, 70 × 3, and 85 × 1. (verified: steps_round_to_the_nearest_load_the_plates_make (User Story 3 scheme))

### Implementation for User Story 3

- [x] T034 [US3] Add `Database::replace_warmup_scheme(scheme)` in `crates/rook-db/src/lib.rs`: one immediate transaction that validates through `Archive::validate` and writes settings, like `replace_plate_inventory`. (verified: store test)
- [x] T035 [US3] Add `RookEngine::replace_warmup_scheme` in `crates/rook-ffi/src/lib.rs` per contracts/warmup-bindings.md, and regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: build-apple.sh simulator; transport test)
- [x] T036 [P] [US3] Extend `testWarmUpsWorkThroughTheBindings` in `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: `replaceWarmupScheme` with a valid scheme updates `snapshot.warmups`; an invalid one throws `Operation` and leaves it unchanged. (verified: testWarmUpsWorkThroughTheBindings)
- [x] T037 [US3] Add `EngineCommand.replaceWarmupScheme(WarmupScheme)` in `apple/Rook/Storage.swift`, and `RookModel.changeWarmups(_:)` in `apple/Rook/AppModel.swift`, mirroring `changePlates`. (verified: UI test scheme changes)
- [x] T038 [US3] Create `apple/Rook/WarmupScheme.swift` with `WarmupSchemeView`, per the approved scheme mockup and research R10. It needs the mockup approved first. (verified: UI test and audit; built per the rendered scheme mockup (plan Revisions))
  - A list in edit mode; each step has a step menu picker (Empty bar, 5%–95%) and a reps menu picker (1–20), as data-model.md `WarmupStep.percent` and `WarmupStep.reps` define.
  - Native delete and move.
  - "Add step" and "Restore default" (shown only when the scheme isn't the default).
  - A footer explaining rounding.
  - Every change saves through `changeWarmups`; a refused change shows Rust's message and the stored scheme stays on screen.
  - Identifiers `warmup-step-{index}`, `add-warmup-step`, `restore-warmup-default`; localization-ready strings.
- [x] T039 [US3] Add a "Warm-ups" `NavigationLink` next to "Plates and bars" in the Training section of `apple/Rook/BackupsSettings.swift`. (verified: UI test opens Settings › Warm-ups)
- [x] T040 [US3] Extend `testWarmUpsAreAddedFromTheExerciseMenu` in `apple/RookUITests/RookUITests.swift` (FR-011, FR-012, SC-005): (verified: UI test; refused change made with a picker (plan Revisions))
  - open Settings › Warm-ups and change 80% to 85%;
  - try to move the empty-bar step below 40% and check the message;
  - choose Restore default;
  - the edit finishes in under 60 s.

**Checkpoint**: All three stories work; the scheme drives generation.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [x] T041 [P] Extend `apple/RookAccessibilityUITests/AccessibilityUITests.swift` to audit the `warmup-workout` workout with generated rows and Settings › Warm-ups at the default and largest text sizes. Run `bash scripts/check-accessibility.sh` (FR-014). (verified: check-accessibility tests 6 of 6 passed, including the warm-up audits at both sizes)
- [x] T042 [P] Mark the warm-up menu item built in `.impeccable/surfaces/active-workout.md`. Record the scheme editor in `DESIGN.md` only if it adds a token or component. (verified: surface brief and DESIGN.md secondary role updated)
- [x] T043 Build the app with `-Xfrontend -warn-long-expression-type-checking=150`, and split any view it flags in `apple/Rook/WorkoutView.swift` or `apple/Rook/WarmupScheme.swift`. (verified: Debug build with -warn-long-expression-type-checking=150, no warnings)
- [x] T044 Review the change for FR-015: there is no network, notification, Live Activity, or logging code, and the `rook-ffi` exports are pure. (verified: diff review found no network, notification, Live Activity, or logging code; warmup_target and default_warmup_scheme are pure)
- [x] T045 Run the covering checks, then walk through [quickstart.md](quickstart.md): (verified: check-rust, cargo +1.91 check, check-apple (47 passed, no skips), check-repository, and the accessibility audits (6 of 6) passed 2026-12-22; quickstart steps 1–4 and 9 are covered by the UI test, 5–7 by core and store tests, 8 by the FFI test, 10 by the store restore test, 11 by the audits)
  - `bash scripts/check-rust.sh`
  - `cargo +1.91 check --workspace --all-targets --all-features --locked`
  - `SIMULATOR_UDID=<dedicated> bash scripts/check-apple.sh`
  - `bash scripts/check-repository.sh`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: after T001; blocks every story. Run T007 → T008 → T009 in order (same files), then T011 → T012.
- **US1 (Phase 3)**: after Phase 2.
- **US2 (Phase 4)**:
  - T025–T030 need only Phase 2. They only matter once generated sets exist, but can be written against hand-built generated sets.
  - T031 regenerates bindings after T020.
- **US3 (Phase 5)**:
  - Rust tasks (T032–T035) need only Phase 2; T033 needs T017.
  - T038 needs the maintainer's approval of the scheme mockup.
  - T040 extends T024's UI test.
- **Polish (Phase 6)** and **TV01–TV03**: after the desired stories.

### Within Each User Story

- Write each test first and confirm it fails, then implement.
- Core before store before FFI before Swift; regenerate the bindings after each FFI change.
- T024 and T040 edit the same UI test, in order. T021 and T036 edit the same transport test, in order.

### Parallel Opportunities

- T002 alongside Phase 2.
- T009 and T010 together once T003–T008 are in.
- In US1: T013, T014, and T015 together; T021 alongside T022–T023.
- In US2: T025, T026, and T027 together.
- In US3: T032 and T033 together; T036 alongside T037–T039.
- US2 and US3's Rust tasks can proceed alongside US1's Swift work.

## Parallel Example: User Story 1

```text
After Phase 2: run T013 (target tests), T014 (rounding table), and T015 (add_warmups tests) together.
After T020: run T021 (transport test) alongside T022–T023 (Swift command, target, menu item).
```

## Implementation Strategy

### MVP First (User Story 1)

1. Phases 1–2, then Phase 3.
2. Validate with quickstart steps 1–4 and the US1 part of the UI test. Stop for review.

US1 alone already excludes warm-ups from volume (the existing `counts_as_work`). The next workout stays aligned only once US2's T029–T031 are in, so ship US1 and US2 together.

### Incremental Delivery

The plan suggests two PRs:

1. **Rust core, store, archive, and bindings**: T001, T003–T021, T025–T036 (Swift transport tests included, because the bindings change).
2. **Swift UI and UI tests**: T002, T022–T024, T037–T045, TV01–TV03.

---

## Notes

- [P] tasks touch different files and have no incomplete dependencies.
- `AGENTS.md` overrides the core template's "commit after each task": agents leave all changes uncommitted for maintainer review.
- Use a dedicated simulator (`SIMULATOR_UDID`), and check `ps` for other projects' UI runs before UI tests.
- Stop at each checkpoint to validate the story independently.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T014 … (verified: cargo test -p rook-core warmups passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.

## Phase N+1: Verification and documentation

- [x] TV01 Fill the plan's Verification table with each command, result, and evidence. (verified: plan Verification table filled; hosted CI run 51211132933 passed on PR #139, merged 2026-12-22 as 0dcb021)
- [x] TV02 Update directly related documentation and the Unreleased section of `CHANGELOG.md`: (verified: CHANGELOG.md Unreleased, PRODUCT.md, docs/architecture.md, SECURITY.md, DESIGN.md, surface brief; Markdown lint passed)
  - `docs/architecture.md`: the warm-ups module, the `generated` mark, and the matching rule;
  - `SECURITY.md`: schema 11 and archive 10;
  - `PRODUCT.md`: capabilities.
- [x] TV03 Update the release contract or issue checklists (R-18, #28) only as far as the evidence supports, and change issues only with authorization. (verified: release contract unchanged (R-18 wording already fits); #28 acceptance criteria ticked with an evidence comment and closed as completed, authorized by the maintainer 2026-12-23)
