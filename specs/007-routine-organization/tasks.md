---
description: "Task list for spec 007: routine organization"
---

# Tasks: Routine organization

**Input**: Design documents from `specs/007-routine-organization/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contracts](contracts/), [quickstart](quickstart.md))

**Prerequisites**:

- Spec accepted 2026-12-25 (D1 = A, D2 = A, D3 = B, D4 = A).
- Plan accepted 2026-12-25 with its four additions, including the mockup `routines-plan.png` and [ADR 0016](../../docs/adr/0016-store-routine-arrangement-as-one-document.md).
- Implementation of the first pull request (see Implementation Strategy) authorized 2026-12-25 and merged as #144. The second was authorized 2026-12-29 (`/speckit-implement`).

**Tests**: Included. The plan's Verification table names a check for every FR and SC, and `AGENTS.md` requires migration tests and checks from both languages for binding changes.

**Organization**: The stored arrangement, its migration, and the snapshot come first because every story needs them. Then one phase per user story: the P1 stories in spec order (US1, US2, US4), then US3 (P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 order routines, US2 folders, US3 duplicate, US4 backups (from spec.md)

## Path Conventions

- **Rust**: `crates/rook-core/src/` (unit tests in each module), `crates/rook-db/src/lib.rs` (its `tests` module holds migration and archive tests), `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`.
- **Swift**: `apple/Rook/`, `apple/RookKit/Tests/RookKitTests/`, `apple/RookRecoveryTests/`, `apple/RookUITests/`, `apple/RookAccessibilityUITests/`.
- **Generated bindings** under `apple/RookKit/Sources/` are regenerated with `bash scripts/build-apple.sh simulator`, never edited. The same script regenerates the Xcode project, which new Swift files need.

---

## Phase 1: Setup

- [X] T001 Create `crates/rook-core/src/organize.rs`, and declare and re-export it from `crates/rook-core/src/lib.rs`. Its module doc says it owns the routine arrangement and its rules (research R1). (verified: `check-rust.sh` passed)
- [X] T002 [P] Move `RoutinesView` and `RoutineEditorChoice` from `apple/Rook/RookApp.swift` to a new `apple/Rook/RoutinesView.swift` with no behavior change, and confirm that the app builds. (verified: the app builds; `RoutinesView.swift` holds `RoutinesView` and `RoutineEditorChoice`)

---

## Phase 2: Foundational (blocks all stories)

**Purpose**: Every store, backup, and snapshot carries a valid arrangement.

- [X] T003 Define `RoutineLayout` and `RoutineFolder` in `crates/rook-core/src/organize.rs` with serde `deny_unknown_fields`, per data-model.md `RoutineLayout.folders`, `RoutineLayout.unfiled`, `RoutineFolder.id`, `RoutineFolder.name`, and `RoutineFolder.routines`. (verified: `check-rust.sh` passed)
- [X] T004 Implement `RoutineLayout::validate(&self, routines)` in `crates/rook-core/src/organize.rs` for every rule in data-model.md `RoutineLayout.folders`, `RoutineLayout.unfiled`, `RoutineFolder.id`, `RoutineFolder.name`, and `RoutineFolder.routines`. Messages name the rule, never a name or ID (FR-015). (verified: `check-rust.sh` passed)
- [X] T005 Implement `RoutineLayout::starting(routines)` in `crates/rook-core/src/organize.rs` per data-model.md "Starting order" (research R3), and the helpers every create and delete path uses: append to `unfiled`, and remove an ID from its list. (verified: `check-rust.sh` passed)
- [X] T006 In `crates/rook-core/src/lib.rs`, add `Archive.layout` with a serde default, validate it in `Archive::validate`, set `ARCHIVE_VERSION` to 11, and give `migrate_v1` the starting layout. Update every `Archive { … }` literal in `crates/`. (verified: `check-rust.sh` passed)
- [X] T007 In `crates/rook-db/src/lib.rs`, split archive reading (research R3): `read_archive` reads the layout from `routine_layout`, and a second function for schemas before 12 derives the starting layout without touching that table. Use the second one in `bump_schema`, and set the starting layout in `migrate_entered_units`. (verified: `check-rust.sh` passed)
- [X] T008 In `crates/rook-db/src/lib.rs`, set `SCHEMA_VERSION` to 12 and (verified: `check-rust.sh` passed):
  - add `WARMUPS_SCHEMA = 11`, and point the 10 → 11 step at it instead of `SCHEMA_VERSION`;
  - add an 11 → 12 step that, in one immediate transaction, creates `routine_layout` (without `IF NOT EXISTS`), inserts the starting layout, and raises the version, calling the `before_migration_commit` hook before commit;
  - create the table with an empty layout for new stores;
  - extend the schema doc comment.
- [X] T009 In `crates/rook-db/src/lib.rs`, write the layout in `replace_archive_observed`, and make `parse_archive` read versions 1–10 with the starting layout, replacing any `layout` they contain, per contracts/archive-v11.md. (verified: `check-rust.sh` passed)
- [X] T010 In `crates/rook-db/src/lib.rs`, make `save_routine` (new routines only), `save_workout_as_routine`, and `delete_routine` each read the archive and write the routine and the layout in one immediate transaction (research R5; FR-007). (verified: `check-rust.sh` passed)
- [X] T011 In the `tests` module of `crates/rook-db/src/lib.rs`, add a helper that turns a new store into an older one by dropping `routine_layout` and lowering `user_version`. Use it in every existing test that lowers `user_version` (schemas 3–10). Update version assertions and archive version lists. (verified: `check-rust.sh` passed; helper `fake_schema`)
- [X] T012 Add version tests to the `tests` module of `crates/rook-db/src/lib.rs` (FR-012, FR-013, SC-002) (verified: `check-rust.sh` passed; the version tests fail when the 10 → 11 step targets the current version):
  - a schema 11 store with routines "b", "A", "C", and two named "a" opens as 12 in the order shown before, ties by ID, with all other data equal;
  - an interrupted 11 → 12 step leaves schema 11 without the table, and the next open succeeds;
  - stores from schemas 1–10 open as 12;
  - archives 1–10 parse with the starting layout, and parsing the same file twice gives equal results;
  - archive 12 and schema 13 are refused with the "newer rook version" messages.
- [X] T013 [P] Add unit tests in `crates/rook-core/src/organize.rs` for each validation rule in T004 and for the starting order. (verified: `check-rust.sh` passed)
- [X] T014 In `crates/rook-ffi/src/lib.rs`, add the `RoutineFolder` record, `Routine.folder_id`, and `Snapshot.folders`, and order `Snapshot.routines` by the layout instead of by name, per contracts/organize-bindings.md. Add an FFI test for the order with folders, an empty folder, and unfiled routines (research R12). (verified: `check-rust.sh` passed)
- [X] T015 Regenerate the bindings with `bash scripts/build-apple.sh simulator`, and fix any `Routine` or `Snapshot` literal in `apple/`. Confirm that the app builds. (verified: `check-apple.sh` built it; no Swift literal needed changes)
- [X] T016 Run the full UI suite with `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`. Fix fixtures or tests in `apple/Rook/TestFixtures.swift` and `apple/RookUITests/RookUITests.swift` that relied on alphabetical order (research R12). (verified: `check-apple.sh` passed: 49 native tests, no skips; no fixture or test relied on alphabetical order)

**Checkpoint**: Existing data opens in the same order as before. The app behaves as today, except that new routines go last.

---

## Phase 3: User Story 1 - Put routines in the order I train (Priority: P1) 🎯 MVP

**Goal**: Lifters arrange routines in an Organize sheet, by dragging or by menu, and the order stays.

**Independent Test**: With four routines and no folders, reorder them in Organize, relaunch, and confirm the order. Rename one, and confirm that it keeps its place.

### Tests for User Story 1

- [X] T017 [P] [US1] Add move tests in `crates/rook-core/src/organize.rs` for a list of 5: every source to every destination, the rest keeping their order; no index means the end; the current position changes nothing; an index past the end or an unknown ID is an error and changes nothing (FR-002). (verified: `check-rust.sh` passed)
- [X] T018 [P] [US1] Add store tests in `crates/rook-db/tests/workout_store.rs`: an order persists across reopen, and the layout is equal before and after a routine edit and rename, an exercise edit that changes its measure, and an exercise merge (FR-001, FR-008). (verified: `check-rust.sh` passed)

### Implementation for User Story 1

- [X] T019 [US1] Implement `RoutineLayout::move_routine(id, folder_id, to_index)` in `crates/rook-core/src/organize.rs` per research R6. It covers folders from the start, so US2 adds no second move rule. (verified: `check-rust.sh` passed)
- [X] T020 [US1] In `crates/rook-db/src/lib.rs`, add one helper that runs a layout change in an immediate transaction (read, change, validate, write only when changed) and `Database::move_routine` on top of it (FR-014). (verified: `check-rust.sh` passed; the helper, `Database::arrange`, also serves deletion, duplication, and saving from a workout)
- [X] T021 [US1] Add `RookEngine::move_routine` in `crates/rook-ffi/src/lib.rs` per contracts/organize-bindings.md, and regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: `check-apple.sh` passed)
- [X] T022 [US1] Add `EngineCommand.moveRoutine` in `apple/Rook/Storage.swift`, and a move helper in `apple/Rook/AppModel.swift` that posts the VoiceOver announcement after success, for example "Upper B, position 1 of 4" (research R9). (verified: `EngineCommand.moveRoutine`; `RookModel.moveRoutine` announces `routinePlace`, e.g. "Upper B, position 1 of 4 in Strength block"; UI test)
- [X] T023 [US1] Create `apple/Rook/OrganizeRoutines.swift` with the Organize sheet for routines without folders: compact rows always in edit mode, `.onMove`, a ••• menu with Move up and Move down (disabled at the ends), the same VoiceOver actions, and Done. It hosts its own errors like other sheets (`rookIssueLayer`, `rookPrivacyCover`). (verified: `OrganizeRoutinesSheet`; UI test moves Mobility with Move up; audits passed)
- [X] T024 [US1] In `apple/Rook/RoutinesView.swift`, add the Organize toolbar button, shown when any routine or folder exists. Without folders, keep the "Your routines" section and no other new control (research R10; FR-017). (verified: UI test: with `routines-unfiled`, "Your routines" and no `folder-heading`; Organize leading, as in the mockup)
- [X] T025 [US1] Add UI test `testRoutinesAreOrganizedIntoFoldersAndDuplicated` in `apple/RookUITests/RookUITests.swift`, starting with this story's steps: no folder headings without folders, and a move through the ••• menu that shows in the list. Later stories extend it. Add its identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`. (verified: `testRoutinesAreOrganizedIntoFoldersAndDuplicated` passed; registered)

**Checkpoint**: Manual order works on its own.

---

## Phase 4: User Story 2 - Group routines in folders (Priority: P1)

**Goal**: Lifters create, rename, reorder, collapse, and delete folders, and move routines among them.

**Independent Test**: With `ROOK_FIXTURE=routine-folders`, move routines between folders and out, reorder and rename folders, relaunch, and compare. Delete one folder keeping its routines and another with them.

### Tests for User Story 2

- [X] T026 [P] [US2] Add folder tests in `crates/rook-core/src/organize.rs` (FR-003, FR-004, FR-005) (verified: `check-rust.sh` passed):
  - create with and without a routine to move in;
  - rename, including changing only the case of its own name;
  - refuse names that break data-model.md `RoutineFolder.name` or repeat under data-model.md `RoutineLayout.folders`, leaving the layout equal;
  - move folders to every position;
  - move routines between folders and to none, each still listed once;
  - delete with either choice, including an empty folder.
- [X] T027 [P] [US2] Add store tests in `crates/rook-db/tests/workout_store.rs`: deleting a folder either way leaves completed and active workouts equal, deleted routines are gone, and kept ones end No folder in order (FR-006). Each failed folder operation leaves the archive equal (FR-014). (verified: `check-rust.sh` passed)
- [X] T028 [US2] In the `tests` module of `crates/rook-db/src/lib.rs`, extend the process-termination worker pattern (`transaction_worker`) to a folder deletion with its routines: ending before commit leaves everything, after commit nothing of it (FR-014, SC-003). (verified: `check-rust.sh` passed)
- [X] T029 [P] [US2] Create `apple/RookRecoveryTests/OrganizeTests.swift` for the drag mapping (research R8; SC-005). For an arrangement of 20 routines in 4 folders (one empty) and none, check every source and destination offset, plus named cases: into an empty folder, the end of the last folder, above the first heading, a folder with its routines moved up and down, and the "No folder" heading (no command). Add the identities to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`. (verified: `OrganizeTests` passed: all 650 offsets against an independent model, named drops, and no folders; registered)

### Implementation for User Story 2

- [X] T030 [US2] Implement create (with an optional routine), rename, move, and delete for folders in `crates/rook-core/src/organize.rs`, per data-model.md "Operations" and research R6. New and changed names follow data-model.md `RoutineFolder.name` and `RoutineLayout.folders`. (verified: `check-rust.sh` passed)
- [X] T031 [US2] Add the four folder methods to `Database` in `crates/rook-db/src/lib.rs` through T020's helper. Deleting with routines removes their rows in the same transaction. (verified: `check-rust.sh` passed)
- [X] T032 [US2] Add the four folder methods to `RookEngine` in `crates/rook-ffi/src/lib.rs` per contracts/organize-bindings.md, and regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: `check-apple.sh` passed)
- [X] T033 [US2] Add the folder cases to `EngineCommand` in `apple/Rook/Storage.swift`. In `apple/Rook/AppModel.swift`, add create and rename calls that return an error message to show inline, like `saveAsRoutine`, and announcements that name the folder. (verified: folder cases in `EngineCommand`; `createRoutineFolder`/`renameRoutineFolder` return inline errors; announcements name the folder)
- [X] T034 [P] [US2] Add the Debug-only fixture `routine-folders` in `apple/Rook/TestFixtures.swift`, seeded through the engine with the contents in quickstart.md. (verified: `routine-folders`, plus `routines-unfiled` for T025; both seeded through the engine)
- [X] T035 [US2] In `apple/Rook/OrganizeRoutines.swift`, add `OrganizeRow` and the pure `OrganizeRow.command(rows:from:to:)` per research R8, and show folder headings as rows of the same `ForEach`. Leave every row movable, "No folder" included, with a comment saying why. (verified: `OrganizeTests`; every row movable, with the comment)
- [X] T036 [US2] In `apple/Rook/OrganizeRoutines.swift`, add New folder, the folder ••• menu (Rename, Move up, Move down, Delete), Move to folder in the routine menu, and the delete confirmation as drawn in `routines-plan.png`. An empty folder's confirmation offers only Delete folder and Cancel (FR-006). (verified: UI test: Move to folder, delete with Cancel then Keep routines; the empty-folder alert offers only Delete folder and Cancel)
- [X] T037 [US2] In `apple/Rook/OrganizeRoutines.swift`, add the folder name sheet with an inline error that keeps the typed text (research R10; FR-005). (verified: UI test: "travel" refused with the text kept)
- [X] T038 [US2] In `apple/Rook/RoutinesView.swift`, show folders per research R10 and D1: (verified: UI test and audits: headings with count and Expanded/Collapsed value, No folder last, Move to folder with New folder…, first-run message when no routines)
  - a heading button with the name and routine count, and an expanded or collapsed accessibility value;
  - "No folder" last, only when a folder exists;
  - Move to folder in the routine menu, with the current folder checked and New folder…;
  - with folders but no routines, the first-run message, with Organize still available.
- [X] T039 [US2] Remember collapsed folders in `UserDefaults` from `apple/Rook/RoutinesView.swift` per research R11: identifiers and a marker only, dropping those that no longer exist on the next change. (verified: UI test: a collapsed folder stays collapsed after relaunch; `CollapsedFolders` stores identifiers and a marker only, per test store in Debug)
- [X] T040 [US2] Extend the UI test in `apple/RookUITests/RookUITests.swift` with the fixture (FR-005, FR-006, FR-018, FR-019): collapse a folder; drag a routine into the empty folder; move one with Move to folder; a repeated folder name is refused with the text kept; Cancel, then Keep routines; one relaunch confirms the order and the collapsed folder. (verified: UI test passed in 30 s)

**Checkpoint**: The issue's folders and ordering work together.

---

## Phase 5: User Story 4 - Keep the arrangement in backups (Priority: P1)

**Goal**: Backups restore the exact arrangement, older ones still restore, and damaged ones are refused.

**Independent Test**: Export 20 arranged routines, restore into an empty store with another key, and compare. Restore a backup of each older version.

The reading and writing code is in Phase 2 (T006, T009); this phase proves it on arranged data.

- [X] T041 [P] [US4] Add a round-trip test in `crates/rook-db/tests/workout_store.rs`: 20 routines in 4 folders (one empty) and none give an equal archive after reopening, and after export and restore into a new store with another key (FR-011, SC-001). (verified: `check-rust.sh` passed)
- [X] T042 [P] [US4] Add rejection tests in the `tests` module of `crates/rook-db/src/lib.rs`: version 11 archives with a missing `layout`, a missing, repeated, or unknown routine, and a repeated folder ID or name are refused, and the current store is unchanged (FR-015). (verified: `check-rust.sh` passed)
- [X] T043 [US4] Add a test in `crates/rook-db/tests/workout_store.rs`: restoring a version 10 backup over arranged data removes the folders and gives the starting order, and the restored store equals a second parse of the same file (User Story 4 scenario 3; research R4). (verified: `check-rust.sh` passed)
- [X] T044 [US4] Add a case to `apple/RookRecoveryTests/RecoveryTests.swift` that restores a backup with folders through the repository and compares `snapshot.folders` and the routine order. Add its identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`. (verified: `testARestoredBackupBringsBackTheRoutineFoldersAndOrder` passed; registered)

**Checkpoint**: Both of the issue's persistence criteria have evidence.

---

## Phase 6: User Story 3 - Start a variation from an existing routine (Priority: P2)

**Goal**: Duplicate adds an independent copy directly below the original in two taps.

**Independent Test**: Duplicate a routine, change and delete the copy, and confirm that the original is unchanged. Repeat from the other side.

### Tests for User Story 3

- [X] T045 [P] [US3] Add tests in `crates/rook-core/src/organize.rs`: the naming table in data-model.md "Duplicate naming", a name taken in different case, and a copy with new routine and entry IDs whose entries otherwise match, including an archived exercise (FR-009, FR-010). (verified: `check-rust.sh` passed)
- [X] T046 [P] [US3] Add store tests in `crates/rook-db/tests/workout_store.rs`: the copy follows the original in its folder; workouts are unchanged; editing, moving, or deleting either leaves the other equal; a workout started from the copy prefills from exercise history (SC-004). (verified: `check-rust.sh` passed)

### Implementation for User Story 3

- [X] T047 [US3] Implement `Routine::duplicate` and the copy name in `crates/rook-core/src/organize.rs` per research R7, and insert the new ID after the original in data-model.md `RoutineFolder.routines` or `RoutineLayout.unfiled`. (verified: `check-rust.sh` passed)
- [X] T048 [US3] Add `Database::duplicate_routine` in `crates/rook-db/src/lib.rs` (one immediate transaction, not through `save_routine`) and `RookEngine::duplicate_routine` in `crates/rook-ffi/src/lib.rs`. Regenerate the bindings with `bash scripts/build-apple.sh simulator`. (verified: `check-rust.sh` and `check-apple.sh` passed)
- [X] T049 [US3] Add `EngineCommand.duplicateRoutine` in `apple/Rook/Storage.swift`, and Duplicate in the routine menu in `apple/Rook/RoutinesView.swift`, between Edit routine and Move to folder, announcing the new name to VoiceOver. (verified: UI test; menu order Edit routine, Duplicate, Move to folder, Delete routine; announces "Added …")
- [X] T050 [US3] Extend the UI test in `apple/RookUITests/RookUITests.swift`: menu, Duplicate, and "Upper A copy" appears directly below Upper A (SC-006). (verified: UI test: "Upper A copy" between Upper A and Lower A)

**Checkpoint**: Every story works.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T051 [P] Add `testRoutineOrganizationWorksThroughTheBindings` to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`, calling every new engine method, one refused name, and one out-of-range index. (verified: `check-apple.sh` passed)
- [X] T052 [P] Add two audits, at default and largest text sizes, to `apple/RookAccessibilityUITests/AccessibilityUITests.swift` for Routines with folders, Organize, and the folder name sheet. Use `raiseAboveTabBar(_:)` for rows near the tab bar (FR-019, SC-008). (verified: both audits passed after fixing the heading color, the start-empty footer and label, and the sheet height; see the plan's Revisions)
- [X] T053 Time a move plus a snapshot for 100 routines, 10 folders, and 1,000 workouts with a temporary release-mode run against `crates/rook-db/src/lib.rs`. Record the result in the plan and remove the code (SC-007). (verified: 40 ms median, 47 ms maximum; code removed)
- [X] T054 Build the app with `-Xfrontend -warn-long-expression-type-checking=150`, and split any flagged view in `apple/Rook/RoutinesView.swift` or `apple/Rook/OrganizeRoutines.swift`. (verified: `-warn-long-expression-type-checking=150` build had no warnings)
- [X] T055 Review the diff of `apple/Rook/` and `crates/`: no order, naming, or duplication rule in Swift; no network, telemetry, or notification code; no names in logs, messages, or `UserDefaults` (FR-016, FR-020). (verified: no rule beyond mapping drag positions in Swift; no network, telemetry or notification code; no names in logs, messages or `UserDefaults`)
- [X] T056 Run the four commands and the manual walk-through in `specs/007-routine-organization/quickstart.md`, including the update from a build before this change. Mark anything not run as blocked. (run: `check-rust.sh`, `check-apple.sh`, `check-accessibility.sh`, `check-repository.sh` passed; the walk-through's steps 1–9 are covered by the UI test, step 10 by the recovery test, and the update from an older build by `rook-db` migration tests. Blocked: dark mode at XXXL with VoiceOver (step 11) and installing over a `main` build were not run by hand)

---

## Phase 8: Verification and documentation

- [X] TV01 Fill the Verification table in `specs/007-routine-organization/plan.md` with each command, result, and evidence. (done)
- [X] TV02 Update directly related documentation and the Unreleased section of `CHANGELOG.md`: (done: architecture, SECURITY, PRODUCT, PROJECT-BRIEF, README, DESIGN, CHANGELOG; the "older builds" note was added with the first pull request)
  - `docs/architecture.md` (schema 12, archive 11, arrangement);
  - `SECURITY.md` (archive contents, and `UserDefaults` holding identifiers only);
  - `PRODUCT.md`, `PROJECT-BRIEF.md`, `README.md`, and `DESIGN.md` (folders, Organize);
  - in the changelog, that older builds can't read the updated store or its backups.
- [X] TV03 Check R-21 in `docs/release-alpha.md` and #31's criteria against the evidence. Change issues only with authorization. (checked: R-21 and #31's two criteria are met by FR-011/SC-001 and FR-009/SC-004; no issue changed without authorization)

---

## Dependencies & Execution Order

### Phase dependencies

- **Setup**: none. T002 is independent of T001.
- **Foundational**: T001 → T003 → T004 and T005 → T006 → T007 → T008 → T009 and T010 → T011 → T012. T006–T011 compile and pass only together, so treat them as one change. T013 follows T005; T014 follows T010; then T015 → T016.
- **User stories**: all need Phase 2.
- **Polish and verification**: after the stories they cover.

### Story dependencies

- **US1**: only Phase 2.
- **US2**: T019, T020, and T023, because folders reuse the move rule, the transaction helper, and the Organize sheet.
- **US4**: T041 and T044 need T031 and T032 to build folders. T042 needs only Phase 2. T043 needs T031.
- **US3**: only Phase 2 for the Rust work; T049 needs T038 so that the menu order is final.

Within each story, write its Rust tests first and see them fail, then core, store, bindings, and Swift. UI test tasks come last.

### Parallel opportunities

- T001 and T002 (Rust and Swift).
- US1: T017 and T018.
- US2: T026, T027, T029, and T034.
- US4: T041 and T042.
- US3: T045 and T046.
- Polish: T051 and T052.

Tasks that edit the same file (`organize.rs`, `rook-db/src/lib.rs`, `RookUITests.swift`) run in order, even across stories.

## Parallel Example: User Story 2

```text
T026 folder rules        crates/rook-core/src/organize.rs
T027 store behavior      crates/rook-db/tests/workout_store.rs
T029 drag mapping        apple/RookRecoveryTests/OrganizeTests.swift
T034 fixture             apple/Rook/TestFixtures.swift   (compiles after T032)
```

## Implementation Strategy

- **MVP**: Phases 1–3. Manual order is useful alone, and it proves the migration on real data before folders exist.
- **Then**: US2, US4, and US3, checking each story's independent test before the next.
- **Pull requests** (plan): the Rust work for all stories, then the Swift work.
  1. T001, T003–T021, T026–T028, T030–T032, T041–T043, T045–T048, T051, T053. T021, T032, and T048 land together. Include `CHANGELOG.md`, `docs/architecture.md`, and `SECURITY.md` for the new versions.
  2. Every other task.

  Label both `full-ui`.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task line, for example `- [x] T012 … (verified: cargo test -p rook-db passed)`.
- If the implementation contradicts the plan, stop and propose a revision for the plan's Revisions section instead of changing the design silently.
- Leave changes uncommitted for maintainer review, per `AGENTS.md`.
