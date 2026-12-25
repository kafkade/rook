# Research: Routine organization

Decisions for [plan.md](plan.md), from the accepted [spec](spec.md) (D1 = A, D2 = A, D3 = B, D4 = A) and the code on `main` at `737f6f9`. Each entry gives the decision, the rationale, and the alternatives considered.

## R1: Where the rules live

- **Decision**: A new platform-free module `crates/rook-core/src/organize.rs` owns the arrangement, its validation, every move and folder rule, the starting alphabetical order, and duplicate naming. `rook-db` wraps each operation in one transaction, and `rook-ffi` exposes one method per action.
- **Rationale**: FR-016 and N-05. It follows `plates.rs` and `warmups.rs`.
- **Alternatives**: Computing the new order in Swift and sending the whole arrangement (duplicates the rules, and a stale list could overwrite a newer one).

## R2: How the arrangement is stored

- **Decision**: One document, `RoutineLayout { folders: [{ id, name, routines: [id] }], unfiled: [id] }`, in a new single-row table `routine_layout` and as the archive's top-level `layout`. List order is the order. Every routine is listed exactly once. See [ADR 0016](../../docs/adr/0016-store-routine-arrangement-as-one-document.md).
- **Rationale**: A move is one small write. Positions can't collide. `save_routine` rebuilds the routine record and exercise merges rewrite it, so fields on the record would have to be carried through both (FR-008); a separate document isn't touched by either.
- **Alternatives**: Folder and position on each routine; fractional positions; a settings field. ADR 0016 gives the reasons.

## R3: Migration from schema 11

- **Decision**: One transaction creates `routine_layout`, writes every existing routine as unfiled in alphabetical order, and sets schema 12. The order is lowercased name, then identifier, which is exactly what `rook-ffi` shows today: it sorts by lowercased name with a stable sort over records read by identifier.
- **Finding**: Every earlier migration step (`bump_schema`, `migrate_entered_units`, `migrate_exercise_catalog`) reads or builds a full validated archive. Once `read_archive` reads the new table, those steps would fail on any store older than 12, because the table doesn't exist yet. So pre-12 steps read through a separate function that derives the alphabetical layout and never touches the table. Only the 11 → 12 step writes it.
- **Finding**: The 10 → 11 step targets `SCHEMA_VERSION`. It must target a new constant fixed at 11, or a schema 10 store would be marked 12 without a layout.
- **Finding**: Existing migration tests fake an old store by lowering `user_version` on a new one. They need a shared helper that also drops the table, or they'd test a store that never existed. Creating the table with `IF NOT EXISTS` would hide that mistake, so the migration doesn't.
- **Alternatives**: Creating the layout lazily on the first move (an unmigrated store would have two valid shapes).

## R4: Older backups

- **Decision**: Archive version 11. Versions 1–10 get the same alphabetical layout as R3, whatever their JSON says about `layout`. Version 11 must list every routine, so a version 11 archive without `layout` is invalid unless it has no routines.
- **Rationale**: FR-012. The result depends only on the backup, so `matches_backup`, which compares the restored store with a second parse of the same file, keeps working for retried restores (spec 001).
- **Alternatives**: Leaving old routines out of the layout and appending unlisted ones when reading (weakens FR-015, since a damaged archive would look valid).

## R5: Creating and deleting routines

- **Decision**: `save_routine` without an ID and `save_workout_as_routine` append to `unfiled`. `delete_routine` removes the ID from its list. Each reads the archive and writes both rows in one immediate transaction. Today `delete_routine` and `save_workout_as_routine` are single statements without one.
- **Rationale**: FR-007 and the exactly-once rule. A failure between two separate writes would leave a store that fails validation.

## R6: Moves and folder changes

- **Decision**: Moves take a target folder (or none) and an index counted after the item is removed, as `move_workout_exercise` does. No index means the end. An index past the end, or an unknown ID, is an error and changes nothing. A move to the current position succeeds without a write. Folder names are trimmed, 1–120 characters, and unique by `normalized_name`.
- **Decision**: Creating a folder can move one routine into it in the same step. This serves "New folder…" inside Move to folder, which is also how the first folder can be made from a routine.
- **Decision**: Deleting a folder takes an explicit choice: keep the routines (appended to `unfiled` in order) or delete them. Both are one transaction. Workouts keep their routine name and link, as after deleting one routine today.
- **Alternatives**: Separate create and move calls (a failure in between leaves a stray empty folder, against FR-014).

## R7: Duplicating

- **Decision**: `Routine::duplicate` copies the record, gives it and every entry new identifiers, and keeps exercise links and targets. It doesn't go through `save_routine`, whose rule against newly choosing an archived exercise would refuse a faithful copy (spec Edge Cases). The new ID goes directly after the original in the layout.
- **Decision**: The name is the original's base plus " copy", then " copy 2", " copy 3", taking the first that no routine has, compared by `normalized_name`. A name already ending in " copy" or " copy N" uses the part before it, so duplicating "Upper A copy" gives "Upper A copy 2". The base is shortened, never the suffix, to stay within 120 characters.
- **Rationale**: FR-009, FR-010, D4. A copy has no sessions of its own, so set kinds and prefill follow the existing rule for a routine never performed.
- **Note**: "copy" is English text in Rust, like the validation messages. Localization (1.0) will need to handle both.

## R8: Dragging between folders in SwiftUI

- **Decision**: Organize is one flat `ForEach` of heading rows and routine rows with `.onMove`, always in edit mode. No row is `moveDisabled`. A pure Swift function turns the source and destination offsets into one command: a routine move, a folder move, or nothing.
  - A routine lands in the folder whose heading is nearest above the drop, or the first folder when dropped above every heading.
  - A dragged folder heading takes its routines along.
  - Dragging the "No folder" heading does nothing. It always stays last.
- **Evidence**: A throwaway app and XCUITest on the iPhone 17 Pro simulator (iOS 26.5, Xcode 27.3, 2026-12-25), since deleted:

  | Variant | Between folders | Into an empty folder |
  | --- | --- | --- |
  | Headings `moveDisabled` | Works | Refused in all 7 tries |
  | Headings and an empty-folder placeholder `moveDisabled` | Not tested | Refused in all 7 tries |
  | Every row movable | Works | Works |

  SwiftUI refuses a drop directly above a `moveDisabled` row. A fixed "No folder" heading would therefore also block the end of the last folder. With every row movable, the mapping gave the right result for a drop above the first heading, a folder moved up and down with its routines, the "No folder" heading (ignored), and a drop at the end of the last folder. Physical devices and CI's Xcode 26.6 are untested.
- **Consequence for the mockup**: folder headings show a handle, "No folder" included. That adds to the approved mockup, which the maintainer approved with the plan ([plan](plan.md#approved-additions)).
- **Alternatives**: One `Section` per folder with its own `.onMove` (can't move between sections); `draggable` and `dropDestination` per section (no handles, and an empty section has no row to drop on).

## R9: Arranging without dragging

- **Decision**: Each routine row in Organize has a ••• menu with Move up, Move down, and Move to folder. Folder menus have Rename, Move up, Move down, and Delete. The same moves are VoiceOver actions on the row, and each announces its result, for example "Upper B, position 1 of 4 in Strength block". Move up and Move down stay within the folder and are disabled at its ends.
- **Rationale**: FR-019 and User Story 1 scenario 4 cover people who can't drag, not only VoiceOver users, so the controls must be visible.
- **Alternatives**: VoiceOver actions only (leaves out touch users who can't drag).

## R10: The Routines screen

- **Decision**: With no folders, today's "Your routines" section stays. With folders, each has a heading button showing its name and routine count, which expands or collapses its cards. "No folder" comes last. Organize appears in the toolbar when there is any routine or folder, and opens a sheet. The routine menu gains Duplicate and Move to folder.
- **Decision**: Folder names are entered in a small sheet with an inline error, like Save as routine, because a native alert closes when its button is tapped and would lose the text (FR-005).
- **Rationale**: D1, D2, FR-017. `Section(isExpanded:)` collapses only in the sidebar list style, so the heading is a button with an expanded or collapsed accessibility value.

## R11: Remembering collapsed folders

- **Decision**: `UserDefaults` holds a list of collapsed folder identifiers, plus a fixed marker for "No folder". It holds no names. Identifiers of folders that no longer exist are dropped on the next change.
- **Rationale**: The spec keeps this out of backups. Identifiers are random and mean nothing on their own. Restoring replaces the identifiers' folders only if they differ, so restoring the same backup on the same phone may keep a folder collapsed, which is harmless.
- **Consequence**: This is the app's first use of `UserDefaults`. App Store submission requires declaring it in a privacy manifest, which the app doesn't have yet. That belongs to release preparation, not this feature.
- **Alternatives**: A non-exported table in the encrypted store (a schema and binding surface for a display preference); view state only (forgotten at relaunch, against D1).

## R12: Snapshot shape

- **Decision**: `Snapshot.routines` stays one flat list, now in arranged order: each folder's routines in turn, then the unfiled ones. Each `Routine` gains `folder_id`, and `Snapshot.folders` lists the folders in order, including empty ones.
- **Rationale**: Existing readers of `routines` keep working. A nested shape would force every one of them to change.
- **Risk**: Order changes from alphabetical to creation order for new routines. Tests that take the first routine must be checked with the full UI suite.
