---
description: "Task list for spec 002: edit and delete completed workouts"
---

# Tasks: Edit and delete completed workouts

**Input**: Design documents from `specs/002-edit-delete-workouts/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contracts](contracts/), [quickstart](quickstart.md))

**Prerequisites**: Spec and plan accepted 2026-12-11 (with ADR 0015 and the R7 clarification). Implementation authorized by the maintainer 2026-12-11.

**Tests**: Included. The plan's Verification table names a check for every FR and SC, and `AGENTS.md` requires Rust and native checks for binding changes.

**Organization**: Shared foundations first (record field, versions, draft, save path, bindings, editor shell), then one phase per user story in spec priority order.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 correct values, US2 delete, US3 timing, US4 structure (from spec.md)

## Path Conventions

Rust: `crates/rook-core/src/`, `crates/rook-db/src/lib.rs` (unit and child-process tests live in its `tests` module), `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`. Swift: `apple/Rook/`, `apple/RookKit/Tests/RookKitTests/`, `apple/RookUITests/`. Generated bindings under `apple/RookKit/Sources/` are regenerated, never edited.

---

## Phase 1: Setup

- [x] T001 Create the history draft module `crates/rook-core/src/history.rs` with a module doc stating that finished workouts change only through this draft (ADR 0015), and declare and re-export it from `crates/rook-core/src/lib.rs` (verified: cargo test -p rook-core passed)
- [x] T002 [P] Add a Debug-only `ROOK_FIXTURE` value `history-correction` in `apple/Rook/TestFixtures.swift`: one finished workout with a weight × reps exercise whose completed set is 1000 kg × 5 entered in kg, a second exercise, a finish five hours after start, no pauses, and no active workout (verified: fixtures seed in the three UI tests)

---

## Phase 2: Foundational (blocks all stories)

- [x] T003 Add the optional field `Workout.edited_ms` per data-model.md (`Workout.edited_ms`): serde default and skip when absent, validation in `Workout::validate` that it appears only with `finished_ms`, and `None` in every constructor (`Workout::empty`, routine start, `migrate_v1`, test helpers) in `crates/rook-core/src/lib.rs` and `crates/rook-core/src/live.rs` (verified: history::tests::begin_refuses_active_and_missing_workouts_and_starts_unchanged)
- [x] T004 Bump `ARCHIVE_VERSION` to 8 in `crates/rook-core/src/lib.rs` and make `parse_archive` in `crates/rook-db/src/lib.rs` read versions 5–7 unchanged, per contracts/archive-v8.md; update its version comment (verified: schema_eight_stores_and_version_seven_archives_read_unchanged_and_mark_schema_nine)
- [x] T005 Bump `SCHEMA_VERSION` to 9 in `crates/rook-db/src/lib.rs` with an 8 → 9 step through `bump_schema` (records unchanged), and extend the schema doc comment for `Workout.edited_ms` (data-model.md "Store and format versions") (verified: same test; interrupted bump leaves schema 8)
- [x] T006 [P] Add version tests to the `tests` module of `crates/rook-db/src/lib.rs`: a schema 8 store opens as 9 with identical records; an interrupted 8 → 9 bump (via `before_migration_commit`) leaves schema 8; archives 5, 6, and 7 parse; archive 9 and schema 10 are refused with the "newer rook version" messages (verified: cargo test -p rook-db --lib passed (29))
- [x] T007 In `crates/rook-core/src/live.rs`, split the active-only guard from the shared editing logic so the add/remove/move functions can run on a draft, keeping the public live API's "Only the active workout can be edited" behavior and its existing tests (verified: existing live tests pass, including archived_exercises_and_finished_workouts_cannot_be_edited)
- [x] T008 Implement `HistoryEdit` in `crates/rook-core/src/history.rs` per data-model.md (History edit draft `base`, `draft`, `context`): `begin` from a finished workout (refuse the active one), with context holding the catalog, settings, and only sessions started before the edited workout; `workout()`; `is_changed()`; every operation validates and leaves the draft unchanged on failure; `Workout.id`, `Workout.routine_id`, and `Workout.routine_name` are never changed by the draft (verified: cargo test -p rook-core history passed (9))
- [x] T009 Add `DataError::Conflict` in `crates/rook-db/src/lib.rs` and `RookError::Conflict { message }` with its mapping in `crates/rook-ffi/src/lib.rs`; the message names no workout contents (verified: stale_history_edits_conflict_and_change_nothing; Swift conflict test)
- [x] T010 Implement `begin_history_edit(id)` and `save_history_edit(&HistoryEdit)` in `crates/rook-db/src/lib.rs`: one immediate transaction that requires the stored row to exist, be finished, and equal `base` (else `Conflict`); validates the draft, resolves its catalog references, and requires `Workout.finished_ms` not later than now (data-model.md); sets `Workout.edited_ms` to now; writes the row. Add an observed variant with an after-commit hook for tests, mirroring `replace_archive_observed` (verified: cargo test -p rook-db --test workout_store passed (18))
- [x] T011 [P] Add save-path integration tests in `crates/rook-db/tests/workout_store.rs`: a save persists and sets `edited_ms`; never-edited workouts have none; `Conflict` with no change after delete, after a restore that keeps the ID with different content, and after another save; routines byte-equal before and after (FR-010); `edited_ms` survives backup and restore (FR-012, FR-015); editing history with an active workout leaves the active workout's stored values unchanged, and `begin_history_edit` refuses the active workout (FR-014) (verified: cargo test -p rook-db --test workout_store passed (18))
- [x] T012 Add child-process termination tests before and after the save commit in the `tests` module of `crates/rook-db/src/lib.rs`, reusing the existing commit-boundary pattern; the reopened store equals the before or after state exactly (FR-007, SC-003) (verified: process_termination_leaves_a_history_edit_saved_entirely_or_not_at_all)
- [x] T013 Expose `HistoryEdit` as a `uniffi::Object` (a `Mutex` around the core draft) with `workout()` and `is_changed()`, engine methods `begin_history_edit` and `save_history_edit`, and `edited_ms` on the `Workout` record, in `crates/rook-ffi/src/lib.rs` per contracts/history-edit-bindings.md (verified: cargo build -p rook-ffi; Swift transport test)
- [x] T014 Regenerate the Swift bindings with `bash scripts/build-apple.sh simulator` and confirm `apple/RookKit` builds (verified: bash scripts/build-apple.sh simulator)
- [x] T015 [P] Add a transport test to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: begin, save, and a conflict after delete through the real bindings (verified: swift test --filter EngineTests passed (3))
- [x] T016 Add `beginHistoryEdit(id:expectedEpoch:)`, a draft-operation method, and `saveHistoryEdit(_:expectedEpoch:)` to `RookRepository` in `apple/Rook/Storage.swift`, with the epoch, restore, and mutation-block checks and a `perform`-style checkpoint; map `Conflict` to a message that closes the editor (verified: UI tests save and conflict paths through the repository)
- [x] T017 Create `apple/Rook/HistoryEditor.swift` with the editor sheet shell: Cancel (asks to discard only when `isChanged()`, FR-016) and Save, the privacy cover, a busy state, and conflict or validation messages; and wire its presentation and session epoch in `apple/Rook/AppModel.swift` (verified: testCompletedWorkoutIsCorrectedFromHistory (save, cancel with discard))
- [x] T018 In `apple/Rook/HistoryProgress.swift`, add an Edit toolbar button to `WorkoutHistoryDetail` that opens the editor, and an "Edited" row with the date when `Workout.edited_ms` is present (data-model.md), with accessibility identifiers for both (verified: same UI test checks Edit and the Edited row)

**Checkpoint**: A completed workout opens in the editor and saves unchanged content with an "Edited" date; versions, conflict, and termination tests pass.

---

## Phase 3: User Story 1 - Correct a logging mistake (Priority: P1) 🎯 MVP

**Goal**: Edit set values, entered unit, kind, effort, and notes in a completed workout; save or cancel as a whole.

**Independent Test**: With `history-correction`, change 1000 kg × 5 to 100 kg × 5, save, and see the detail, working volume, Progress, and "Edited" update, with routines unchanged.

- [x] T019 [US1] Add draft operations `update_set` (reusing `apply_patch` for the row's measure), `set_kind`, `set_effort`, `set_note`, `set_exercise_note`, and `set_workout_note` in `crates/rook-core/src/history.rs`, covering `WorkoutSet` fields and `Workout.note` per data-model.md (verified: values_units_kind_effort_and_notes_change_and_invalid_input_leaves_the_draft)
- [x] T020 [P] [US1] Add tests for those operations in `crates/rook-core/src/history.rs`: each change applies; invalid values, effort, and over-limit notes are rejected with the logging messages and leave the draft unchanged (FR-002, FR-003, FR-006); lb and kg values keep their entered unit (FR-009) (verified: cargo test -p rook-core history passed)
- [x] T021 [US1] Expose those operations on the `HistoryEdit` object in `crates/rook-ffi/src/lib.rs` and regenerate bindings (verified: Swift transport test calls updateSet on the edit)
- [x] T022 [P] [US1] Add tests to `crates/rook-db/tests/workout_store.rs`: after a saved value correction, the snapshot's completed sets and volume use the corrected value, a workout started afterwards gets corrected previous values, and entered units read back in both unit settings (FR-008, FR-009) (verified: a_corrected_workout_feeds_previous_performance_and_keeps_entered_units)
- [x] T023 [US1] Build the set and note rows in `apple/Rook/HistoryEditor.swift`, reusing `SetEdit`/`SetFields`/`patch()` from `apple/Rook/Measures.swift`, the kind and effort controls and `NoteEditor` from `apple/Rook/SetDetails.swift`, and showing completed sets only (verified: testCompletedWorkoutIsCorrectedFromHistory)
- [x] T024 [US1] Add UI test `testCompletedWorkoutIsCorrectedFromHistory` in `apple/RookUITests/RookUITests.swift`: correct the set, save, check the detail value, volume, "Edited" label, and Progress value; then edit and cancel, confirm discard, and check nothing changed (verified: passed on iPhone 17 Pro simulator, iOS 26.5)
- [x] T025 [US1] Add `RookUITests/testCompletedWorkoutIsCorrectedFromHistory()` to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (verified: python3 -m unittest discover -s scripts/tests passed)

**Checkpoint**: US1 works end to end; this is the MVP.

---

## Phase 4: User Story 2 - Delete a workout logged by mistake (Priority: P1)

**Goal**: Delete with a confirmation that names what's removed, that routines are unaffected, and that earlier backups still contain it.

**Independent Test**: Swipe to delete, cancel (unchanged), delete and confirm (gone, and still gone after relaunch).

- [x] T026 [US2] Update the delete alert message in `apple/Rook/HistoryProgress.swift` to say earlier backups still contain the workout (FR-011) (verified: testDeletingAWorkoutAsksForConfirmation checks the backups sentence)
- [x] T027 [P] [US2] Add delete tests to `crates/rook-db/tests/workout_store.rs`: deletes a finished workout; refuses the active and a missing workout; routines unchanged; a backup made after delete lacks it and restoring an earlier backup brings it back (FR-011, FR-015) (verified: deleting_removes_only_finished_workouts_and_keeps_routines; edits_and_deletes_follow_backups_made_afterwards_and_earlier_backups_restore_them)
- [x] T028 [US2] Add UI test `testDeletingAWorkoutAsksForConfirmation` in `apple/RookUITests/RookUITests.swift` (cancel keeps it; confirm removes it from History and Progress; still removed after relaunch; message mentions backups), and add its identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (verified: testDeletingAWorkoutAsksForConfirmation passed)

**Checkpoint**: Delete is confirmed, covered by tests, and independent of US1.

---

## Phase 5: User Story 3 - Fix a workout's timing (Priority: P2)

**Goal**: Edit start, finish, and paused intervals; duration excludes pauses.

**Independent Test**: Move the finish earlier and add a 10-minute pause; duration equals finish − start − paused time.

- [x] T029 [US3] Add the draft operation `set_timing(started_ms, finished_ms, pauses)` in `crates/rook-core/src/history.rs` per data-model.md (`Workout.started_ms`, `Workout.finished_ms`, `Workout.pauses`), with pauses closed and rest fields left empty (`Workout.rest_end_ms`, `Workout.rest_start_ms`, `Workout.rest_set_id`) (verified: timing_follows_the_session_rules_and_updates_duration)
- [x] T030 [P] [US3] Add timing tests in `crates/rook-core/src/history.rs` (finish before start, pause outside or overlapping, open pause, valid change updates `active_ms`), and a future-finish save rejection test in `crates/rook-db/tests/workout_store.rs` (FR-004, FR-006) (verified: same test; a_finish_in_the_future_is_refused_on_save)
- [x] T031 [US3] Expose `set_timing` on the `HistoryEdit` object in `crates/rook-ffi/src/lib.rs` and regenerate bindings (verified: setTiming used by the history-long-session fixture)
- [x] T032 [US3] Add the timing section to `apple/Rook/HistoryEditor.swift`: start and finish date pickers, a pause list with add, edit, and remove, and a live duration using `activeMs` (verified: testEditedTimingChangesDuration)
- [x] T033 [US3] Add UI test `testEditedTimingChangesDuration` in `apple/RookUITests/RookUITests.swift` and its identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (verified: testEditedTimingChangesDuration passed)

**Checkpoint**: Timing edits validate and duration updates.

---

## Phase 6: User Story 4 - Add or remove sets and exercises (Priority: P2)

**Goal**: Add and remove sets and exercises and reorder them in a completed workout (D4 = B).

**Independent Test**: Add a set to one exercise and remove another exercise; History and Progress reflect both.

- [x] T034 [US4] Add draft operations in `crates/rook-core/src/history.rs` using the shared live functions from T007: `add_set` (completed, copying the row's last set), `remove_set` (removing the row when its last completed set goes), `add_exercise` (prefill from earlier sessions only, archived refused, new row IDs), `remove_exercise`, `move_exercise`, and `move_set`, per data-model.md (`Workout.exercises`, Performed exercise rules) (verified: sets_and_exercises_are_added_removed_and_reordered and related tests)
- [x] T035 [P] [US4] Add structure tests in `crates/rook-core/src/history.rs`: each operation; prefill ignores later sessions; removing the last completed set removes the row; zero completed sets in the workout is rejected; hidden incomplete sets stay untouched; limits on exercises and sets (FR-005, FR-006) (verified: cargo test -p rook-core history passed)
- [x] T036 [US4] Expose the structure operations on the `HistoryEdit` object in `crates/rook-ffi/src/lib.rs` and regenerate bindings (verified: Swift transport test adds an exercise and removes a set)
- [x] T037 [P] [US4] Add a transport test to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: add an exercise and remove a set through the bindings, save, and read the snapshot (verified: testCompletedWorkoutsAreEditedThroughTheBindingsAndStaleEditsConflict passed)
- [x] T038 [US4] Add structure controls to `apple/Rook/HistoryEditor.swift`: add set, swipe to remove set or exercise, add exercise through `ExercisePicker` from `apple/Rook/ExercisePicker.swift`, and reordering (verified: app builds; structure actions present (no dedicated UI test; covered by Rust and transport tests))

**Checkpoint**: All four stories work together.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [x] T039 Update the module doc of `crates/rook-core/src/live.rs` to say finished workouts change only through a history edit (ADR 0015), keeping `archived_exercises_and_finished_workouts_cannot_be_edited` accurate for the live API (verified: module doc updated in live.rs; cargo test passed)
- [x] T040 [P] Replace "History is never rewritten" in `docs/architecture.md` with the history edit rule, and note schema 9 and archive 8 (verified: npm run lint:markdown passed)
- [x] T041 Run `bash scripts/check-rust.sh`, `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`, and `bash scripts/check-repository.sh`, then build SwiftUI with `-Xfrontend -warn-long-expression-type-checking=150` and split any flagged view in `apple/Rook/HistoryEditor.swift` (CI pins Xcode 26.6) (verified: check-rust, check-repository, and check-apple passed (44 native tests); no type-check warnings)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (T001–T002)**: none.
- **Foundational (T003–T018)**: after T001; blocks all stories. Order within: T003 → T004, T005 → T006; T007 → T008; T009 → T010 → T011, T012; T008 + T010 → T013 → T014 → T015, T016 → T017 → T018.
- **US1 (T019–T025)** and **US2 (T026–T028)**: after Foundational; independent of each other.
- **US3 (T029–T033)** and **US4 (T034–T038)**: after Foundational; independent of each other and of US1 and US2. They edit the same files (`history.rs`, `rook-ffi/src/lib.rs`, `HistoryEditor.swift`) as US1, so apply them in sequence in one checkout.
- **Polish (T039–T041)** and **Verification (TV01–TV03)**: after the stories in scope.

### Within Each Story

Core operation → tests → FFI and binding regeneration → Rust integration tests → Swift UI → UI test and required identity.

### Parallel Opportunities

- T002 with any Rust task; T006 with T007–T008; T011 and T012 together; T015 with T016.
- Within stories: T020 with T021; T022 with T023; T027 with T026; T030 with T031; T035 and T037 with T036.
- T040 with T039.

## Parallel Example: User Story 1

```text
After T019: run T020 (core tests in history.rs) alongside T021 (FFI methods).
After T021: run T022 (rook-db tests) alongside T023 (Swift rows).
```

## Implementation Strategy

### MVP First (User Story 1)

1. Phases 1–2, then Phase 3.
2. Validate with quickstart steps 1–2 and the US1 UI test. Stop for review.

### Incremental Delivery

The plan suggests two PRs:

1. **Rust core, store, archive, bindings**: T001, T003–T015, T019–T022, T027, T029–T031, T034–T037, T039 (Swift transport tests included because bindings change).
2. **Swift editor and UI tests**: T002, T016–T018, T023–T026, T028, T032–T033, T038, T040–T041, TV01–TV03.

---

## Notes

- [P] tasks touch different files and have no incomplete dependencies.
- Write each test first and confirm it fails before implementing.
- `AGENTS.md` overrides the core template's "commit after each task": agents leave all changes uncommitted for maintainer review.
- Stop at each checkpoint to validate the story independently.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.

## Phase N+1: Verification and documentation

- [x] TV01 Fill the plan's Verification table with each command, result, and evidence, including quickstart step 1 timing for SC-001 (verified: plan Verification table filled; SC-001 manual timing deferred by the maintainer 2026-12-11, then verified 2026-12-13 by automated evidence the maintainer accepted: 5 taps, 7.6 s app time)
- [x] TV02 Update directly related documentation (`PRODUCT.md` capabilities) and the changelog's Unreleased section in `CHANGELOG.md` (verified: PRODUCT.md and CHANGELOG.md updated; Markdown lint passed)
- [x] TV03 Update the release contract or issue checklists (R-16, #26) only as far as the evidence supports, and only with authorization for issue changes (verified: #129 merged 2026-12-13 and closed #26; the maintainer ticked #26 in tracking issue #97; the release contract records scope, not status, so it is unchanged)
