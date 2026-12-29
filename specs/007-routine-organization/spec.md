# Feature Specification: Routine organization

**Feature Branch**: Not used (Spec Kit's Git extension is not installed; see `AGENTS.md`)

**Created**: 2026-12-25

**Status**: Accepted 2026-12-25; implemented 2026-12-29 (#144, #160)

**Input**: User description: issue #31 "Routine organization: folders, reorder, duplicate" (Alpha step 17, release requirement R-21). A growing routine list becomes hard to navigate. Add folders, manual ordering, and duplicate routine. Acceptance: folders and order persist and export; duplicate creates independent routine IDs. This changes persisted data (store schema 11 and archive version 10 today), so plan the migration and the restore of older backups.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Put routines in the order I train (Priority: P1)

The lifter trains Upper A, Lower A, Upper B, Lower B. Today the list is alphabetical, so both Lower days come first. They arrange the four in training order, and the list stays that way.

**Why this priority**: It helps with as few as two routines, and folders depend on a stored order.

**Independent Test**: With four routines and no folders, change their order, relaunch, and confirm the order. Then edit and rename one, and confirm it keeps its place.

**Acceptance Scenarios**:

1. **Given** routines from an earlier version, **When** the lifter opens the updated app, **Then** they appear in the same alphabetical order as before, and nothing else about them has changed.
2. **Given** several routines, **When** the lifter moves one to another position, **Then** the others keep their relative order, and the new order survives a relaunch.
3. **Given** an arranged list, **When** a routine is edited or renamed, **Then** it keeps its position.
4. **Given** VoiceOver or no ability to drag, **When** the lifter arranges routines, **Then** every move is possible without dragging, and the new position is announced.

---

### User Story 2 - Group routines in folders (Priority: P1)

The lifter has a strength block, two travel routines, and a few others. They create folders named "Strength block" and "Travel", move routines into them, and find this week's routine without scrolling past the rest.

**Why this priority**: Folders are the issue's main answer to a long list.

**Independent Test**: Create two folders, move routines between them and out again, reorder and rename the folders, relaunch, and confirm the arrangement. Delete one folder keeping its routines and another with its routines, and confirm the result of each.

**Acceptance Scenarios**:

1. **Given** at least one routine, **When** the lifter creates a folder and moves a routine into it, **Then** the routine appears in that folder only, and the arrangement survives a relaunch.
2. **Given** a routine in a folder, **When** the lifter moves it to another folder or to no folder, **Then** it goes to the end of its new place unless they choose a position by dragging.
3. **Given** several folders, **When** the lifter reorders or renames one, **Then** its routines and their order don't change.
4. **Given** a folder containing routines, **When** the lifter deletes it and chooses "Keep routines", **Then** its routines move to the end of No folder in their existing order, and no workout changes.
5. **Given** a folder containing routines, **When** the lifter deletes it and chooses "Delete routines", **Then** the folder and all its routines are removed together, and completed workouts and the active workout don't change.
6. **Given** the delete confirmation, **When** the lifter cancels, **Then** nothing changes.
7. **Given** no folders, **When** the lifter opens Routines, **Then** the screen looks as it does today, without folder headings.

---

### User Story 3 - Start a variation from an existing routine (Priority: P2)

The lifter wants a lighter version of Upper A. They duplicate it and change the copy. Upper A stays as it was.

**Why this priority**: It saves retyping a long routine, but the lifter can already build one by hand.

**Independent Test**: Duplicate a routine, change and delete the copy, and confirm the original is unchanged. Repeat by changing the original and checking the copy.

**Acceptance Scenarios**:

1. **Given** a routine in a folder, **When** the lifter duplicates it, **Then** a copy named "Upper A copy" appears directly below it in the same folder, with the same exercises, order, targets, and rest times.
2. **Given** a routine and its copy, **When** either is edited, moved, or deleted, **Then** the other doesn't change.
3. **Given** a new copy, **When** the lifter starts a workout from it, **Then** Previous values and prefill follow each exercise's history as they do for any new routine, and past workouts stay linked to the original.
4. **Given** "Upper A copy" already exists, **When** Upper A is duplicated again, **Then** the new one is named "Upper A copy 2".

---

### User Story 4 - Keep the arrangement in backups (Priority: P1)

The lifter moves to a new phone and restores their encrypted backup. Folders and order are as they left them. An older backup, made before folders existed, still restores.

**Why this priority**: Persistence and export are acceptance criteria of the issue and R-21, and older backups must stay usable.

**Independent Test**: Export and restore an arranged set of routines into an empty app and compare every folder, position, and routine. Restore a backup of each older version and compare it with its known contents.

**Acceptance Scenarios**:

1. **Given** folders, an empty folder, and an arranged order, **When** a backup is exported and restored, **Then** the folders, their order, and every routine's folder and position match exactly.
2. **Given** a backup from any earlier supported version, **When** it's restored, **Then** its routines appear in alphabetical order with no folders, and all other data restores as it does today.
3. **Given** folders on this device, **When** an older backup replaces the data, **Then** those folders are gone too, because a restore replaces everything after confirmation.
4. **Given** a backup made with this version, **When** an earlier app version tries to restore it, **Then** that app refuses it as created by a newer version and changes nothing.

---

### Edge Cases

- **Empty folder**: it stays, shown with "0 routines", until deleted. It is also kept in backups.
- **Deleting an empty folder**: it still asks for confirmation, but offers only Delete folder and Cancel.
- **Folders but no routines**: the first-run message appears, and the folders remain for the next routine.
- **Folder names**: blank names and names over 120 characters are rejected, like routine names. A name that matches another folder, ignoring case and extra spaces, is rejected with a message.
- **Long names and large text**: folder and routine names wrap and are never cut off.
- **Same-named routines**: they remain allowed. Where their old alphabetical order was a tie, the update keeps the order shown before it.
- **Name too long to extend**: when "copy" would pass 120 characters, the original part of the name is shortened.
- **Archived or retired exercise in a duplicated routine**: the copy keeps it, as the original does. Duplicating isn't choosing an exercise anew.
- **Exercise edited or merged**: affected routines keep their folder and position.
- **Active workout**: arranging and duplicating stay available. The active workout doesn't change, even if its routine moves or its folder is deleted.
- **Routine deleted**: the others in its folder close the gap and keep their order. History is unaffected.
- **Stale action**: if a routine or folder no longer exists when the action runs, nothing changes and the lifter sees a message.
- **App terminated while arranging**: the last completed move is saved, and a move is never half applied.
- **Update interrupted**: the earlier data stays readable, and the update runs again on the next launch.
- **Damaged backup**: one with a routine in a missing folder, duplicate folder identifiers, or contradictory positions is rejected before anything is replaced.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Routines MUST keep an order chosen by the lifter, within each folder and among routines in no folder. The order MUST survive relaunch.
- **FR-002**: Lifters MUST be able to move a routine to any position in its folder.
- **FR-003**: Lifters MUST be able to create, rename, reorder, and delete folders. A folder MAY be empty.
- **FR-004**: A routine MUST be in one folder or none, and lifters MUST be able to move it between them. Folders MUST NOT contain folders.
- **FR-005**: Folder names MUST have 1–120 characters and MUST be unique ignoring case and extra spaces. A rejected name MUST show why and keep what was typed.
- **FR-006**: Deleting a folder MUST ask for confirmation, and, when the folder has routines, state how many and offer to keep them (moving them to the end of No folder), delete them with the folder, or cancel (D3). Deleting them MUST be marked as destructive and say that completed workouts are kept. No choice may change a workout.
- **FR-007**: A new routine, an example routine, or one saved from a workout MUST go to the end of No folder.
- **FR-008**: Editing, renaming, or relinking a routine, or editing or merging its exercises, MUST NOT change its folder or position.
- **FR-009**: Duplicating a routine MUST create a separate routine with its own identifier and separate identifiers for each exercise entry. It MUST copy the exercises, order, targets, and rest times, and link to the same exercises, so exercise history stays combined.
- **FR-010**: A duplicate MUST be placed directly below its original in the same folder, as soon as the lifter chooses Duplicate (D4), with "copy" added to its name. It MUST NOT copy or relink any workout.
- **FR-011**: Encrypted backups MUST include folders, their order, and each routine's folder and position, and restoring one MUST reproduce them exactly.
- **FR-012**: Existing stores and all supported older backups (versions 1–10) MUST open or restore with no loss. Their routines MUST start in no folder, in the alphabetical order shown today.
- **FR-013**: The change to stored data MUST complete entirely or not at all. If it's interrupted, the original MUST stay readable. Older app versions MUST refuse the new store and backups as newer, without changing them.
- **FR-014**: Each arrangement change MUST be saved as one step, and a failed change MUST leave the previous arrangement in place with a message.
- **FR-015**: Backups with inconsistent folders or positions MUST be rejected before any data is replaced.
- **FR-016**: Folder, order, naming, and duplication rules MUST be defined once in the shared core (N-05).
- **FR-017**: With no folders, the Routines screen MUST show no folder headings or empty folder controls beyond the way to start organizing.
- **FR-018**: Folders MUST appear as collapsible groups in the Routines list (D1). An Organize screen MUST list every folder and routine in compact rows for arranging, and each routine's menu MUST also offer Move to folder (D2). Starting a workout from a visible routine MUST stay one tap.
- **FR-019**: All actions MUST be available without dragging, through controls that VoiceOver can reach. Screens MUST support Dynamic Type including accessibility sizes, light and dark, and never rely on color alone (N-08).
- **FR-020**: The feature MUST work fully offline and add no network access, telemetry, or notifications (N-01, N-03).

### Key Entities

- **Folder**: a named group of routines with a stable identifier and a position among folders. It may be empty.
- **Routine**: as today, plus the folder it's in (or none) and its position there.
- **Duplicate**: an ordinary routine. Nothing links it to its original after it's created.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For a synthetic set of at least 20 routines in 4 folders (one empty) and none, 100% of folders, positions, and routine contents match after a relaunch and after an export and restore into an empty app.
- **SC-002**: 100% of tested older stores and backups, covering every supported version, keep all routines, workouts, and settings, with routines in the order shown before the update.
- **SC-003**: In every tested interruption of the update or of an arrangement change, the data afterwards is entirely the old or entirely the new state.
- **SC-004**: After any tested edit, move, or deletion of a duplicate or its original, the other is identical to before, and no identifier is shared between them.
- **SC-005**: With 20 routines, a lifter moves any routine to any position, including in another folder, in one visit to the arranging controls.
- **SC-006**: Duplicating a routine takes two taps from the Routines screen.
- **SC-007**: With 100 routines in 10 folders and 1,000 workouts, the Routines screen opens and shows a completed move with no perceptible delay, within 1 second.
- **SC-008**: Every action is completed with accessibility actions alone, and the accessibility audit of new screens passes at default and largest text sizes.

## Assumptions

- "Export" in the issue means today's encrypted backup. The open JSON export (#32, R-22) will include folders and order when it's built. The planned CSV export holds workouts, not routines.
- Manual order replaces alphabetical order. After the update, a new routine goes to the end of No folder instead of its alphabetical place.
- Folders appear above the routines in no folder, which are headed "No folder" only when a folder exists.
- Whether a folder is collapsed is remembered on the device and isn't part of a backup. A restored folder starts open.
- There is no fixed limit on folders, as there is none on routines today. The backup size limit still applies.
- Moving a routine out of a folder isn't destructive, so it isn't confirmed.
- There is no undo for a move, because moving it back is enough. Routines deleted with their folder can't be undone either, as with deleting one routine today; a backup made earlier still has them.
- New interface checks fit the pull request time budget (#126, #130). Because this changes a main tab, the pull request should carry the `full-ui` label.
- iPhone only for the Alpha. The macOS app (#109) will read the same stored arrangement.

## Traceability *(mandatory)*

- **Release requirements**: R-21 (primary). Related: R-01 (routines; edits never alter history), R-04 (backup and restore), R-06 (migration), R-11 (Previous follows the exercise), R-12 (save as routine), R-22 (open export), N-01, N-02, N-03, N-04 (data-preserving change), N-05, N-08.
- **Issue**: #31. Depends on #16 (done). Needs a spec because it changes persisted data and the backup format, changes the interface between the shared core and the app, and has open visual decisions.
- **Related ADRs**: [ADR 0004](../../docs/adr/0004-exercise-catalog-and-identity.md) (exercise identity), [ADR 0006](../../docs/adr/0006-data-interchange-formats.md) (interchange formats), [ADR 0001](../../docs/adr/0001-select-encrypted-store-generations.md) (restore into a new encrypted store).

## Current behavior and evidence *(mandatory)*

Read from the code at `737f6f9`; nothing was run for this spec.

| Surface | Current behavior | Source |
| --- | --- | --- |
| Routines tab | One "Your routines" section of tall cards, each with a Start workout button and a menu holding Edit and Delete. | [`RoutinesView`](../../apple/Rook/RookApp.swift) |
| Displayed order | Alphabetical by lowercased name, computed for each snapshot. Ties keep stored identifier order. | [`rook-ffi`](../../crates/rook-ffi/src/lib.rs) (`routines.sort_by_key`) |
| Stored order | None. Stored records are read by random identifier, so the stored sequence means nothing to the lifter. | `read_archive` in [`rook-db`](../../crates/rook-db/src/lib.rs), `sort_canonical` in [`rook-core`](../../crates/rook-core/src/lib.rs) |
| Routine record | Identifier, name, and exercise entries. Unknown fields are rejected, so older apps can't read a record with new fields. | `Routine` in [`rook-core`](../../crates/rook-core/src/lib.rs) |
| Saving a routine | Rebuilds the whole record from the editor's draft. A folder or position kept on the record would be lost unless it's carried over (FR-008). | `save_routine` in [`rook-db`](../../crates/rook-db/src/lib.rs) |
| Identifiers | Routine identifiers are unique, and exercise entry identifiers are unique across all routines. A copy that reused entry identifiers would fail validation. | `Archive::validate` in [`rook-core`](../../crates/rook-core/src/lib.rs) |
| Archived exercises | Can stay on an entry that already uses them but can't be newly added, so a duplicate can't be saved as a new draft unchanged. | `save_routine` in [`rook-db`](../../crates/rook-db/src/lib.rs) |
| Migrations | Each schema step is one transaction, and an interrupted step leaves the earlier schema readable. Schemas 7–11 only raised the version, because their new fields were optional. | `bump_schema` in [`rook-db`](../../crates/rook-db/src/lib.rs) |
| Older backups | Versions 1–9 are upgraded in memory, then validated and restored. Newer versions are refused. | `parse_archive` in [`rook-db`](../../crates/rook-db/src/lib.rs) |
| Existing drag and menus | Exercises and sets in a workout reorder by dragging and through Move up and Move down. Settings › Exercises has an Edit mode. | [`WorkoutView.swift`](../../apple/Rook/WorkoutView.swift), [`ExerciseManager.swift`](../../apple/Rook/ExerciseManager.swift) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Adds folders, and a folder and position for each routine. This takes the next store schema (12) and archive version (11). Unlike the last few steps, this one must give existing routines a starting order, because the alphabetical order is only computed for display today. That order must match what the lifter saw (FR-012). The same rule applies to backups of versions 1–10. The plan chooses how positions are stored and must cover: one transaction, an interruption test, upgrade tests from existing schemas, restore tests for older archive versions, and refusal by older versions.
- **Encryption, keys, and secrets**: Unchanged. Folder names are personal data, stored only in the encrypted store and encrypted backups. If the collapsed state is kept outside the store, it must not contain names.
- **Interruption and recovery**: A move, folder change (including deleting a folder with its routines), duplicate, or update is applied entirely or not at all. Restore keeps its current confirmation, validation, and recovery behavior. Going back to an older app version after the update requires a backup made before it, as with earlier schema changes.
- **Privacy**: Folder and routine names stay out of logs, notifications, and diagnostics. Tests and mockups use synthetic names only.

## Out of scope

- Folders inside folders, tags, colors, icons, and a routine in several folders.
- Automatic sorting (by name, last used, or most used) and search.
- Programs, schedules, and "next routine" suggestions (Beta or later).
- Duplicating a folder, and selecting several routines to move or delete at once.
- Organizing exercises or completed workouts.
- Sharing routines or folders, and the open JSON and CSV exports (#32).
- The macOS app (#109), Apple Watch, and widgets.

## Decisions

The mockups named below are local, illustrative browser renderings in `.impeccable/mocks/decision/` (not in Git), made on 2026-12-25 with eight synthetic routines. Each shows light, dark, and accessibility XXXL.

### D1: How folders appear (visual)

- **Options**: A: collapsible folders in one list. Every routine stays on the Routines tab and starts in one tap when its folder is open, but the list is long when many are open. B: folders open their own page. The first screen is always short, but every routine in a folder is one tap further away. C: a folder menu filters the list. It's compact, but other folders are hidden, so a routine can seem to be missing.
- **Mockups**: `routines-layout-a.png`, `routines-layout-b.png`, `routines-layout-c.png`.
- **Recommendation**: A. Lifters usually train from one folder at a time, so it stays open and the rest collapse to a line each.
- **Status**: Resolved 2026-12-25 by the maintainer: **A**, collapsible folders in one list, as in the mockup.

### D2: How routines and folders are arranged (visual)

- **Options**: A: an Organize screen with compact rows, dragged within or between folders, and the folder controls in one place. It costs one extra tap to begin. B: drag the cards in the main list. There's no extra screen, but the cards are tall, collapsed folders can't take a drop, and nothing shows that it's possible. C: Move up, Move down, and Move to folder in each routine's menu only. It's simple and accessible, but two taps per step.
- **Mockups**: `routines-organize-a.png`, `routines-organize-b.png`, `routines-organize-c.png`.
- **Recommendation**: A, with Move to folder also in each routine's menu for single moves. Move up and Move down are available as accessibility actions in every option.
- **Status**: Resolved 2026-12-25 by the maintainer: **A**, an Organize screen, with Move to folder also in each routine's menu, as in the mockup.

### D3: What deleting a folder does to its routines

- **Options**: A: routines always move to No folder. Nothing is lost, but clearing out an old block means deleting each routine too. B: the confirmation offers "Keep routines" or "Delete routines". It's faster for clearing out, but one mistaken tap loses several routines with no undo. C: only empty folders can be deleted. It's the safest, and the most work.
- **Recommendation**: A. No routine is lost by tidying up. B can be added later if clearing out proves tedious.
- **Status**: Resolved 2026-12-25 by the maintainer: **B**, the confirmation offers to keep or delete the folder's routines.

### D4: What happens right after duplicating

- **Options**: A: the copy is created at once, directly below the original, with "copy" added to its name. B: the routine editor opens with the copy filled in, and nothing is saved until Save. It makes renaming natural, but adds a step when no change is wanted yet, and Cancel leaves no copy.
- **Recommendation**: A. It's predictable and takes two taps. Edit is in the same menu.
- **Status**: Resolved 2026-12-25 by the maintainer: **A**, the copy is created at once, directly below the original.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-25 | Spec decisions | Maintainer chose D1 = A, D2 = A, D3 = B, D4 = A. |
| 2026-12-25 | Spec | Maintainer accepted this spec and asked for the plan. Implementation is not yet authorized. |
