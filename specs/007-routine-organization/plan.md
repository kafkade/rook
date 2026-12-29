# Implementation Plan: Routine organization

**Branch**: chosen by the maintainer (Spec Kit's Git extension is not installed) | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/007-routine-organization/spec.md` (accepted 2026-12-25; D1 = A, D2 = A, D3 = B, D4 = A)

**Status**: Accepted 2026-12-25. The first pull request (Rust, migration, archive, bindings) merged as #144; the second (the app) was authorized 2026-12-29 and merged as #160.

## Summary

Store the arrangement of routines as one document: folders in order, each listing its routines in order, then the routines in no folder ([ADR 0016](../../docs/adr/0016-store-routine-arrangement-as-one-document.md)). A new Rust module, `rook-core/src/organize.rs`, owns its validation, moves, folder rules, starting order, and duplicate naming.

The store goes from schema 11 to 12 in one transaction that adds the document with routines in the alphabetical order shown today. The archive goes from version 10 to 11, and older backups get the same starting order when read.

Swift shows collapsible folders on the Routines tab, adds an Organize sheet for dragging or menu moves, and adds Duplicate and Move to folder to each routine's menu. A throwaway app showed how dragging has to be built for empty folders to work (R8). [research.md](research.md) explains each decision.

## Technical Context

**Language/Version**: Rust (workspace minimum 1.91, pinned 1.100.1); Swift/SwiftUI (CI uses Xcode 26.6).

**Primary Dependencies**: SQLCipher through rusqlite, serde/serde_json, UniFFI, and age. No new dependencies.

**Storage**: The encrypted SQLite store gains one single-row table, `routine_layout`. The archive gains a top-level `layout`. `UserDefaults` holds collapsed folder identifiers, without names (R11).

**Testing**:

- Rust unit tests (`rook-core`), store tests (`rook-db` in-crate and `tests/workout_store.rs`), and an FFI ordering test.
- Swift transport tests (`EngineTests.swift`).
- App-hosted tests in `apple/RookRecoveryTests` for the drag mapping, without driving the interface.
- One UI test, with the Debug-only `ROOK_FIXTURE=routine-folders`.
- The local accessibility audit.

**Target Platform**: iPhone on iOS 17+. The macOS app doesn't show routines yet.

**Project Type**: A mobile app with a Rust core and UniFFI bindings.

**Performance Goals**: The layout adds one small row to a snapshot whose archive read takes about 17 ms at 1,000 workouts (`docs/architecture.md`). A move writes one row.

**Constraints**:

- Offline, with rules in Rust and store calls off the main thread.
- No workout is written by any arrangement change.
- A damaged arrangement is rejected, never repaired silently.
- The Apple CI time budget (#126, #130): one new UI test with one relaunch.

**Scale/Scope**: Tested at 100 routines in 10 folders with 1,000 workouts. No fixed folder limit; the archive size limit applies.

R1–R12 in [research.md](research.md) resolve every unknown.

## Constitution Check

*Checked before research and again after design (2026-12-25).*

| Principle | Result |
| --- | --- |
| I. `AGENTS.md` governs | Pass. Order, folder, naming, and duplication rules live in Rust. Swift maps a drag to one command and formats. |
| II. Product truth and scope | Pass. Traces to R-21, with R-01, R-04, R-06, R-12, N-01, N-04, N-05, and N-08. `PRODUCT.md` changes only after verification. |
| III. Approval gates | Pass. Spec and D1–D4 accepted 2026-12-25. This plan, ADR 0016, and the mockup additions accepted 2026-12-25; implementation is not authorized. |
| IV. Evidence over claims | Pass. Every FR and SC has a named check. The drag spike's limits are stated in R8. |
| V. Git and tracker boundaries | Pass. No Git or tracker changes. |
| Security and data boundaries | Pass. Names stay in the encrypted store and backups. The schema and archive changes are versioned and data-preserving. |

No violations.

## Approved additions

These go beyond what the spec settled. The maintainer approved all four on 2026-12-25. Mockup: `routines-plan.png` in `.impeccable/mocks/decision/` (local, not in Git), with the native spike's screenshot in `routines-organize-native-spike.png`.

1. **Organize rows gain a ••• menu** (R9), so arranging never needs dragging.
2. **Folder headings gain a drag handle** (R8), which moves a folder with its routines. "No folder" shows one too but always stays last, because a fixed heading blocks drops just above it.
3. **The delete confirmation and Move to folder menu**, as drawn, including New folder… in that menu.
4. **[ADR 0016](../../docs/adr/0016-store-routine-arrangement-as-one-document.md)**, storing the arrangement as one document.

## Project Structure

### Documentation (this feature)

```text
specs/007-routine-organization/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── organize-bindings.md
│   └── archive-v11.md
├── checklists/requirements.md
└── tasks.md             # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/rook-core/src/
├── organize.rs      # new: RoutineLayout, RoutineFolder, operations, starting order, Routine::duplicate
└── lib.rs           # Archive.layout, ARCHIVE_VERSION 11, validation, migrate_v1 layout
crates/rook-db/
├── src/lib.rs       # schema 12, pre-12 archive reader, layout transactions, parse_archive 11
└── tests/workout_store.rs
crates/rook-ffi/src/lib.rs   # RoutineFolder, Routine.folder_id, Snapshot.folders, arranged order, engine methods
apple/Rook/
├── RoutinesView.swift       # new: RoutinesView moved from RookApp.swift, with folder headings and menus
├── OrganizeRoutines.swift   # new: Organize sheet, OrganizeRow mapping, folder name sheet
├── RookApp.swift            # RoutinesView moves out
├── Storage.swift            # EngineCommand cases
├── AppModel.swift           # inline-error folder saves, announcements
└── TestFixtures.swift       # Debug-only `routine-folders` fixture
apple/RookKit/Tests/RookKitTests/EngineTests.swift
apple/RookRecoveryTests/OrganizeTests.swift   # new: drag mapping
apple/RookUITests/RookUITests.swift
apple/RookAccessibilityUITests/AccessibilityUITests.swift
scripts/ci-policy.py         # new required native test identities
```

**Structure Decision**: The existing three-crate core and single iPhone target. `RoutinesView` moves to its own file because it grows well past what `RookApp.swift` should hold, and splitting it into small views keeps CI's SwiftUI type-check limits.

## Complexity Tracking

None.

## Architecture decisions

- [ADR 0016](../../docs/adr/0016-store-routine-arrangement-as-one-document.md) (Accepted): store the routine arrangement as one validated document, not as fields on each routine.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**:
  - Schema 11 → 12 creates the table, writes the starting layout, and raises the version in one transaction. No other row changes.
  - Steps before 12 read archives through a function that doesn't use the new table, and the 10 → 11 step targets 11 instead of the current version (R3). Without both, every store older than 12 would fail to open.
  - Archives 1–10 get the starting layout; newer versions are refused ([contract](contracts/archive-v11.md)).
  - There's no downgrade. Going back to an older build needs a backup made before the update.
- **Failure and interruption handling**:
  - Every operation is one immediate transaction. Termination before commit leaves the old state, and after commit the new one.
  - An interrupted migration leaves schema 11 readable, and the next launch retries it.
  - Restore writes the layout in its existing transaction, so its interruption guarantees (spec 001) cover it.
  - A failed move shows Rust's message, and the list returns to the stored order.
- **Security boundaries**: No new keys or files. Folder names exist only in the encrypted store and backups, and cross the FFI like routine names. `UserDefaults` gets random identifiers only. Messages and logs contain no names.
- **Unchanged guarantees**:
  - completed and active workouts, exercise identity, Previous values, and records;
  - routine contents, except when the lifter chooses to delete a folder's routines;
  - restore confirmation, encryption, and size limits.

## Verification *(mandatory)*

Covering checks before review are the four commands in [quickstart.md](quickstart.md). Test names are planned; tasks may refine them.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `rook-db`: order persists across reopen; UI `testRoutinesAreOrganizedIntoFoldersAndDuplicated`: order after a relaunch | Pass | `rook-db` order across reopen (T018); UI `testRoutinesAreOrganizedIntoFoldersAndDuplicated` relaunch keeps order and membership |
| FR-002 | `rook-core`: a routine moves from every position to every other; the rest keep their order; an index past the end changes nothing | Pass | `rook-core` move tests (T017); UI: Move up through the ••• menu |
| FR-003 | `rook-core`: create, rename, move, and delete folders, including empty ones | Pass | `rook-core` folder tests (T026); UI: New folder, Delete folder |
| FR-004 | `rook-core`: move between folders and to none, with and without an index; each routine is listed once afterwards | Pass | `rook-core` (T026); UI: drag into the empty folder, Move to folder → No folder |
| FR-005 | `rook-core`: blank, 121 characters, and names repeated by case or spacing are refused; UI: the refused name stays in the field with the message | Pass | `rook-core` name tests (T026); UI: "travel" refused with `folder-name-error`, field keeps "travel" |
| FR-006 | `rook-db`: deleting a folder both ways leaves workouts, including an active one, equal; UI: the confirmation states the count, and Cancel changes nothing | Pass | `rook-db` (T027, T028); UI: alert states "1 routine", Cancel keeps Travel, Keep routines moves Hotel gym to the end of No folder |
| FR-007 | `rook-db`: a new routine and one saved from a workout go to the end of No folder | Pass | `rook-db` (T010 tests) |
| FR-008 | `rook-db`: the layout is equal before and after a routine edit, an exercise edit with a new measure, and a merge | Pass | `rook-db` (T018) |
| FR-009 | `rook-core`: a duplicate has new routine and entry identifiers and otherwise equal entries, including an archived exercise | Pass | `rook-core` (T045) |
| FR-010 | `rook-core`: naming table in [data-model.md](data-model.md) and position after the original; `rook-db`: workouts unchanged | Pass | `rook-core`, `rook-db` (T045, T046); UI: "Upper A copy" directly below Upper A |
| FR-011 | `rook-db`: backup and restore into a new store with another key gives an equal archive, including an empty folder | Pass | `rook-db` round trip (T041); recovery `testARestoredBackupBringsBackTheRoutineFoldersAndOrder` |
| FR-012 | `rook-db`: stores from every faked schema and archives 1–10 open with their existing data and the starting order, ties included | Pass | `rook-db` version tests (T012, T043) |
| FR-013 | `rook-db`: an interrupted 11 → 12 migration leaves 11 readable and retries; newer versions are refused | Pass | `rook-db` (T012) |
| FR-014 | `rook-db`: each failed operation leaves the archive equal; process-termination test for a folder deletion with its routines | Pass | `rook-db` (T027, T028); a refused Organize move resets the sheet to the stored order |
| FR-015 | `rook-db`: archives with a missing, repeated, or unknown routine, or a repeated folder ID or name, are rejected, and the store is unchanged | Pass | `rook-db` (T042) |
| FR-016 | Diff review: Swift holds no order, naming, or duplication rule | Pass | Diff review (T055): Swift maps drag positions to one command and formats announcements; no order, naming or duplication rule |
| FR-017 | UI: without folders, the screen shows "Your routines" and no folder headings | Pass | UI: with `routines-unfiled`, "Your routines" and no `folder-heading` |
| FR-018 | UI: collapse and expand; Organize; Move to folder from the routine menu; Start workout in one tap | Pass | UI: collapse persists across relaunch; Organize; Move to folder; Start workout stays on each card |
| FR-019 | UI: moves through menus only; `bash scripts/check-accessibility.sh` audits Routines with folders and Organize at default and largest sizes; VoiceOver announcements by the manual walk-through | Pass (VoiceOver walk-through blocked) | UI moves through menus only; audits `testRoutineOrganizationScreens…` at default and XXXL passed; announcements are built but not heard: no VoiceOver walk-through was run |
| FR-020 | Diff review: no network, telemetry, or notification code | Pass | Diff review (T055): no network, telemetry, or notification code |
| SC-001 | `rook-db`: 20 routines in 4 folders (one empty) and none, compared after reopen and after restore | Pass | FR-011 evidence |
| SC-002 | FR-012 evidence | Pass | FR-012 evidence |
| SC-003 | FR-013 and FR-014 evidence | Pass | FR-013 and FR-014 evidence |
| SC-004 | `rook-db`: editing, moving, and deleting either of a pair leaves the other equal; no shared identifiers | Pass | `rook-db` (T046) |
| SC-005 | `OrganizeTests`: every source and destination offset of a 20-routine arrangement gives the expected command; UI: one drag into an empty folder | Pass | `OrganizeTests`: all 650 source and destination offsets of a 20-routine arrangement match an independent model, plus named drops; UI: one drag into the empty Deload |
| SC-006 | UI: menu, then Duplicate | Pass | UI: menu, then Duplicate |
| SC-007 | Timed `rook-db` run with 100 routines, 10 folders, and 1,000 workouts: a move and snapshot in well under 1 second; the interface by the manual walk-through | Core passed; interface by walk-through blocked | 2026-12-25: a move plus the full engine snapshot took 40 ms median, 47 ms maximum over 20 moves (release build on a Mac, 5 exercises and 20 sets per workout; temporary test, removed) |
| SC-008 | FR-019 evidence | Pass | FR-019 evidence |
| Bindings | `EngineTests.swift`: every new method through the real bindings | Pass | `EngineTests.testRoutineOrganizationWorksThroughTheBindings` (T051) in `check-apple.sh` |
| Existing tests | Full UI suite, because routine order changes from alphabetical to creation order (R12) | Pass | `SIMULATOR_UDID=5CC1ECE4-… bash scripts/check-apple.sh` (2026-12-29): 70 native tests, the full suite, without skips; every required identity passed |

New native test identities go into `REQUIRED_NATIVE_TESTS`. Before review, build SwiftUI changes with `-Xfrontend -warn-long-expression-type-checking=150`. If the UI test's drag proves unreliable on hosted runners, `OrganizeTests` still covers the mapping; record the change here.

Suggested delivery is two PRs:

1. Rust core, migration, archive, bindings, and transport tests. The app keeps working: routines show in creation order, and nothing creates folders yet. A build from this PR already moves the store to schema 12.
2. The Swift screens, fixture, UI and accessibility tests, and documentation (`docs/architecture.md`, `SECURITY.md`, `PRODUCT.md`, `PROJECT-BRIEF.md`, `DESIGN.md`, `README.md`, `CHANGELOG.md`).

Changing `rook-db` makes a pull request run every interrupted-restore test. Label both PRs `full-ui`, because order and a main tab change. The release that includes this must note that older builds can't read its data or backups.

## Revisions

<!-- Append approved changes to the plan here instead of rewriting it. -->

- 2026-12-29 (second pull request, implementation notes; no design change):
  - A second Debug fixture, `routines-unfiled` (the same eight routines, no folders), lets the UI
    test check the no-folder screen before the folder steps. The test launches twice plus one
    relaunch, instead of once plus one relaunch.
  - Organize keeps a local copy of its rows during a drag and resets it to the stored arrangement
    after each command, so a refused move snaps back. Its row menus are labelled "Arrange …", so
    they don't collide with the cards' "Actions for …" under the sheet.
  - The first audit of the Routines tab found two older issues, fixed here: the start-empty footer
    now uses `RookColor.secondary` (the system footer gray measured 3.3:1), and Start empty workout
    is an `HStack` instead of a `Label`, whose wrapped title the audit reported as clipped at XXXL
    though it showed in full. The folder name sheet is full height: with a medium detent, its
    system bar buttons sat mid-screen, outside the audit's existing navigation-bar allowance.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-25 | Plan | Maintainer accepted plan 007 with all four additions: the ••• menu on Organize rows, drag handles on folder headings, the delete confirmation and Move to folder menu as drawn, and ADR 0016. Implementation is not yet authorized. |
| 2026-12-25 | Implementation, first pull request | Maintainer authorized the tasks listed for the first pull request only (Rust core, migration, archive, bindings), stopping there for review. |
| 2026-12-29 | Implementation, second pull request | After the recommendation to start #31 next, the maintainer ran `/speckit-implement` for the remaining tasks. |
