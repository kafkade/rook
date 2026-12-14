# Feature Specification: Edit and delete completed workouts

**Feature Branch**: Not used (Spec Kit's Git extension is not installed; see `AGENTS.md`)

**Created**: 2026-12-11

**Status**: Accepted 2026-12-11. Implemented 2026-12-13 (merged in #129); SC-001 verified by automated evidence the maintainer accepted.

**Input**: User description: "Spec issue #26 'Edit and delete completed workouts' (release requirement R-16). Cover editing any field of a completed workout (sets, set kinds, effort, notes, measures, units, duration and pauses), deleting with confirmation, recomputing records and charts, and keeping history independent of routine edits. List open choices as decisions with a recommendation, including undo versus confirmation-only delete, whether edits leave a trace, and how edits interact with backups and an active workout."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Correct a logging mistake in a past workout (Priority: P1)

After a session, the lifter notices a mistake: 100 kg was logged as 1000 kg, a warm-up was logged as a working set, or a set's reps are wrong. They open the workout in History, change the values, and save. History, the workout's summary, and Progress show the corrected values from then on.

**Why this priority**: Logging between sets is fast and error-prone. Without corrections, one typo permanently distorts Progress and, from #29, personal records. This is the core of R-16.

**Independent Test**: Finish a workout with a deliberately wrong set, correct it from History, and confirm the workout detail, working volume, and Progress chart all show the corrected value while the routine is unchanged.

**Acceptance Scenarios**:

1. **Given** a completed workout with a weight × reps set logged as 1000 kg × 5, **When** the lifter edits it to 100 kg × 5 and saves, **Then** the workout detail shows 100 kg × 5 and its working volume and the exercise's Progress points use 100 kg.
2. **Given** a completed set marked working, **When** the lifter changes it to warm-up and saves, **Then** the set no longer counts toward working volume or Progress.
3. **Given** a set originally entered as 225 lb, **When** the lifter edits the value to 230 lb and saves, **Then** it reads back as 230 lb regardless of the current unit setting.
4. **Given** the lifter has changed values in the editor, **When** they cancel, **Then** they're asked to confirm discarding, and nothing in the stored workout changes.

---

### User Story 2 - Delete a workout logged by mistake (Priority: P1)

The lifter started and finished a workout by accident, or logged a duplicate. They delete it from History after confirming, and it disappears from History, summaries, and Progress.

**Why this priority**: Accidental or duplicate sessions distort history as badly as wrong values. Deletion exists today but has no automated coverage and must meet R-16's confirmation rule.

**Independent Test**: Delete a completed workout from History, confirm, and verify it's gone from History and Progress after relaunch; cancel instead and verify nothing changed.

**Acceptance Scenarios**:

1. **Given** a completed workout in History, **When** the lifter chooses delete, **Then** a confirmation explains that the session and its sets will be removed from this device and that routines are unaffected.
2. **Given** that confirmation, **When** the lifter cancels, **Then** the workout is unchanged.
3. **Given** that confirmation, **When** the lifter confirms, **Then** the workout is removed from History and Progress, and stays removed after relaunch.

---

### User Story 3 - Fix a workout's timing (Priority: P2)

The lifter forgot to finish a workout until hours later, or forgot to pause during an interruption. They adjust the start time, finish time, or paused intervals so the recorded duration is right.

**Why this priority**: Duration and pauses (R-15) appear in History; a forgotten finish makes a 60-minute session read as 5 hours. Less frequent than value corrections.

**Independent Test**: Edit a completed workout's finish time earlier and add a paused interval; verify the shown duration excludes the pause and equals finish minus start minus paused time.

**Acceptance Scenarios**:

1. **Given** a workout that started at 18:00 and finished at 23:00, **When** the lifter changes the finish time to 19:05 and saves, **Then** its duration shows 1:05:00 (less any paused time).
2. **Given** a completed workout, **When** the lifter adds a paused interval of 10 minutes inside it, **Then** the duration decreases by 10 minutes and the paused time shows 10:00.
3. **Given** the lifter enters a finish time before the start, or a pause outside the workout or overlapping another pause, **When** they try to save, **Then** saving is refused with an explanation and nothing changes.

---

### User Story 4 - Add or remove sets and exercises after the fact (Priority: P2)

The lifter forgot to log a final set, or logged an exercise they didn't do. They add or remove sets and exercises in the completed workout (D4).

**Why this priority**: A common correction, built on the same editor as Story 1.

**Independent Test**: Add a set to an exercise in a completed workout and remove another exercise; verify History and Progress reflect both changes.

**Acceptance Scenarios**:

1. **Given** a completed workout, **When** the lifter adds a set with values to one of its exercises and saves, **Then** the set appears as completed and counts according to its kind.
2. **Given** a completed workout with two exercises, **When** the lifter removes one and saves, **Then** that exercise no longer appears in the workout or in Progress for that date.

---

### Edge Cases

- An edit would leave the workout with no completed sets: saving is refused, with a suggestion to delete the workout instead (finishing already requires a completed set).
- An edited value is invalid for the exercise's performed measure, or a note exceeds its length limit: the same validation and messages as logging apply.
- The workout is deleted, or the data is replaced by a restore, while the editor is open: saving fails with a clear message and changes nothing; it never applies stale edits to replacement data.
- The app is terminated or the device locks mid-save: after relaunch the workout is either fully as before or fully as saved, never partially changed.
- The app is terminated with unsaved changes in the editor: the stored workout is unchanged (see Assumptions).
- The workout's exercise was later archived, merged, or renamed: the workout still opens and edits with the exercise as it was recorded.
- A start time edit moves the workout's date: History order and Progress placement follow the new date.
- A finish time in the future: refused.
- A workout is active while the lifter edits history: the edit is allowed and the active workout is unchanged (D3).
- A workout that has been edited and then restored from an older backup shows the state, including any "Edited" mark, from that backup.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Users MUST be able to open any completed workout from History and edit it, then save or cancel the changes as a whole.
- **FR-002**: Users MUST be able to edit each completed set's values for the exercise's performed measure (load, reps, time, distance), the unit each value was entered in, its set kind, its effort, and its note.
- **FR-003**: Users MUST be able to edit the workout note and each exercise's note in the workout.
- **FR-004**: Users MUST be able to edit the workout's start time, finish time, and paused intervals (add, change, remove).
- **FR-005**: Users MUST be able to add and remove sets, add exercises (from the same picker as logging) and remove exercises, and reorder exercises and sets in a completed workout (D4). An exercise's performed measure can't be changed in place.
- **FR-006**: Edits MUST pass the same validation as logging (measure-appropriate values, effort ranges, note limits), plus timing rules: finish after start and not in the future; pauses inside the workout, ordered, and non-overlapping; at least one completed set remains.
- **FR-007**: Saving an edit MUST be all-or-nothing: an interrupted or failed save leaves the workout exactly as it was before.
- **FR-008**: After a saved edit or delete, everything derived from history MUST reflect it: completed sets, working volume, duration and paused time, Progress charts, and previous-performance values offered in later workouts. Derived values are computed from stored history, never stored separately (ADR 0007).
- **FR-009**: Values MUST read back in the unit they were entered in after editing (ADR 0005, R-10).
- **FR-010**: Editing or deleting a completed workout MUST NOT change any routine, and editing a routine MUST continue never to change a completed workout.
- **FR-011**: Deleting a completed workout MUST require an explicit confirmation that states what is removed, that routines are unaffected, and that earlier backups still contain the workout. There is no undo once confirmed (D1, D3).
- **FR-012**: After a saved edit, the workout detail MUST show that it was edited and the date of the last edit; previous values are not kept (D2). Workouts never edited show no mark, and the mark survives backup and restore.
- **FR-013**: If the workout no longer exists or the stored data was replaced (for example by restore) since the editor opened, saving MUST fail with an actionable message and change nothing.
- **FR-014**: Only completed workouts are editable through this feature; the active workout continues to use the logging screen. Editing or deleting history MUST be possible while a workout is active, without changing the active workout or values it already filled in; only workouts started afterwards see corrected previous performance (D3).
- **FR-015**: Edited and deleted workouts MUST appear as edited, or be absent, in any backup or export made afterwards, and restoring an earlier backup MUST restore workouts as they were in that backup.
- **FR-016**: Cancelling an editor with unsaved changes MUST ask for confirmation before discarding them.

### Key Entities

- **Completed workout**: a finished session kept as a historical snapshot: title, start and finish time, paused intervals, notes, and its exercises as performed. Independent of the routine it came from.
- **Performed exercise**: an exercise within a completed workout, with the measure it was performed with, its note, and its sets.
- **Set**: values for the performed measure, the unit each was entered in, kind (warm-up, working, drop, failure), optional effort and note, and whether it was completed.
- **Edit mark** (D2): an indication that a completed workout was changed after it was finished, and when.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A lifter can correct one wrong set value in a past workout, from opening History to saved, in under 30 seconds and with no more than 5 taps plus value entry.
- **SC-002**: After any saved edit or delete, 100% of the derived views (workout summary, History row, Progress for affected exercises, previous performance) show the corrected data the next time they're displayed, with no relaunch.
- **SC-003**: In interruption tests at every save boundary, 100% of relaunches show the workout either entirely before or entirely after the edit.
- **SC-004**: 0 routines change as a result of any history edit or delete, across every scenario in this spec.
- **SC-005**: 0 workouts are deleted without an explicit confirmation step.
- **SC-006**: Every value entered in lb or kg reads back exactly as entered after editing, in both unit settings.

## Assumptions

- Edits are saved explicitly with Save; unlike the active workout, a completed workout's in-progress edits are not autosaved, and termination before Save leaves the stored workout unchanged.
- Sets stored as not completed in a finished workout stay hidden and uncounted, as History shows them today; removing a set removes it.
- An exercise's performed measure (for example weight × reps versus duration) isn't changeable on a completed workout; history keeps the measure as performed. A wrong measure is corrected by removing the exercise and adding the right one, if D4 allows it.
- Personal records don't exist yet; #29 (R-19) adds them and depends on this feature. Because records are derived from stored history (ADR 0007), they'll reflect edits without further work here. This spec verifies the charts and summaries that exist today.
- "Save as routine" from an edited workout uses the edited values.
- Adding or removing exercises and sets in a completed workout uses the same validation, exercise picker, and note limits as logging.
- Editing is available on iPhone only; the macOS app (1.0) is out of scope.

## Traceability *(mandatory)*

- **Release requirements**: R-16 (primary). Related: R-19 and R-20 (records and charts recompute after edits), R-10 (values read back as entered), R-15 (duration excludes pauses), R-11 (previous performance), N-02 (encrypted storage), N-04 (versioned, data-preserving changes).
- **Issue**: #26 (depends on #19, done)
- **Related ADRs**: [ADR 0005](../../docs/adr/0005-set-model-and-measures.md) (set kinds, effort, measures, entered units), [ADR 0007](../../docs/adr/0007-derived-metrics-and-records.md) (metrics derived from stored sets, recomputed after edits)

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Delete from History | Swipe action, then an alert "Delete this workout?" with Cancel and a destructive "Delete workout"; message says routines remain. No undo. | [`HistoryView`](../../apple/Rook/HistoryProgress.swift) (lines 32–46) |
| Delete in the store | Deletes only a finished workout by ID; errors if it no longer exists. | [`delete_workout`](../../crates/rook-db/src/lib.rs) (line 828), [FFI](../../crates/rook-ffi/src/lib.rs) (line 1075) |
| Delete test coverage | No Rust, Swift, or UI test exercises deleting a workout. | Searched `crates/rook-db/tests`, `apple/RookUITests`, `apple/RookKit/Tests`, `apple/RookRecoveryTests` |
| Editing history | Not possible. Every set, note, and timing change targets the active workout only; the detail view says "This is the record as it was saved." | [`update_set` / `active_in`](../../crates/rook-db/src/lib.rs) (lines 588–650), [`WorkoutHistoryDetail`](../../apple/Rook/HistoryProgress.swift) (lines 50–120) |
| Workout record | One stored snapshot per workout: title, routine link, start/finish, pauses, notes, exercises with performed measure, sets with kind, entered unit, effort, note, completed flag. | [`Workout`, `WorkoutExercise`, `WorkoutSet`](../../crates/rook-core/src/lib.rs) (lines 376–471) |
| Saving a workout | The whole workout is validated and written as one row. | [`store_workout`](../../crates/rook-db/src/lib.rs) (line 601) |
| Duration | Derived from start, finish, and pauses; pauses must be ordered and only the active workout's last pause may be open. | [`session.rs`](../../crates/rook-core/src/session.rs) (`active_ms`, `validate_session`) |
| Progress charts | Computed on demand from the History snapshot, excluding warm-ups and incomplete sets; nothing is stored. | [`ProgressViewPage`](../../apple/Rook/HistoryProgress.swift) (lines 183–240) |
| Records | Not implemented (#29). | Release contract R-19 |
| One active workout | The store allows at most one unfinished workout. | [schema](../../crates/rook-db/src/lib.rs) (`one_active_workout`, line 140) |
| Routine independence | Workouts keep their own title, exercise names, and measures; routine edits don't rewrite them. | [`WorkoutHistoryDetail`](../../apple/Rook/HistoryProgress.swift) footer; [`changing_an_exercise_measure_resets_its_routine_targets_and_keeps_history`](../../crates/rook-db/src/lib.rs) |
| Backups | Backups contain the full archive, including all workouts; restore replaces everything. | [`archive` / `export_backup`](../../crates/rook-db/src/lib.rs) (lines 294, 855) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Workout records gain an optional "last edited" date (D2). This needs a versioned schema and archive change that still reads older stores and backups, which have no mark (N-04). No routine data changes.
- **Encryption, keys, and secrets**: Edits and deletes happen inside the existing encrypted store; no copy of a workout is written outside it while editing. Deleting a workout removes it from the store; earlier backups still contain it, and the delete confirmation says so (FR-011).
- **Interruption and recovery**: A save or delete is a single all-or-nothing change (FR-007). Unsaved editor changes are lost on termination (Assumptions). Saving against data replaced by restore fails safely (FR-013).
- **Privacy**: No workout content appears in logs, notifications, or network requests; editing adds no new export or sharing path.

## Out of scope

- Editing the active workout (already covered by logging).
- Full revision history or reverting to an earlier version of a workout (D2).
- Undo after a confirmed delete, or a recently-deleted area (D1).
- Replacing an exercise in place with another exercise or measure (D4).
- Backup prompts or reminders tied to edits (D3; reminders are #35).
- Bulk edit or bulk delete of several workouts.
- Changing the performed measure of an exercise in place.
- Personal records themselves (#29) and per-exercise history screens (#30).
- Import batch removal (#33, #34).
- Editing on the macOS app.

## Decisions

### D1: Undo versus confirmation-only delete

- **Options**: A: confirmation only, as today. B: confirmation plus a brief "Undo" after deleting (for example 5 seconds). C: a "Recently deleted" area that keeps workouts for a period before removing them.
- **Recommendation**: A. It already exists, matches R-16, and keeps delete meaning delete. B adds a window where a deleted workout must survive termination and restore, which complicates recovery for little gain over an explicit confirmation; C retains data the user asked to remove and needs its own retention rules. Encrypted backups remain the recovery path.
- **Status**: Resolved 2026-12-11 by the maintainer: **A**, confirmation only.

### D2: Whether edits leave a trace

- **Options**: A: no trace; the edited workout looks as if it had been logged that way. B: an "Edited" mark with the date of the last edit, shown in the workout detail, without keeping old values. C: full revision history with previous values.
- **Recommendation**: B. Honest records are a product principle, and a record set by an edited workout (#29) should be distinguishable without judging it. It adds one small field (archive version increment) but stores no old values, so no extra data to protect. C adds substantial data and UI for a personal log.
- **Status**: Resolved 2026-12-11 by the maintainer: **B**, an "Edited" mark with the date of the last edit.

### D3: Interaction with an active workout and with backups

- **Options**: Active workout: A: allow editing and deleting history while a workout is active; B: block it until the active workout is finished or discarded. Backups: A: no special handling; B: recommend making a backup before deleting (as exercise merge does); C: remind after a number of edits (belongs to #35).
- **Recommendation**: Active workout A: history edits don't touch the active workout, and the active workout's already-filled values stay as they are; only workouts started later see corrected previous performance. Backups A, with the delete confirmation mentioning that earlier backups still contain the workout; backup reminders are #35's job.
- **Status**: Resolved 2026-12-11 by the maintainer: recommendation approved (active workout **A**, backups **A**).

### D4: Structural edit scope

- **Options**: A: values only: edit fields of existing sets, notes, and times; remove sets. B: A plus adding sets, adding and removing exercises, and reordering. C: B plus replacing an exercise in place with another exercise or measure.
- **Recommendation**: B. Issue #26 asks to "edit any field", and forgotten final sets or wrongly logged exercises are common; it reuses the logging screen's validation and exercise picker. C conflicts with keeping the performed measure and is covered by remove-then-add.
- **Status**: Resolved 2026-12-11 by the maintainer: **B**, values plus adding sets, adding and removing exercises, and reordering.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-11 | Spec decisions | Maintainer chose D1 = A, D2 = B, D4 = B, and approved the D3 recommendation. |
| 2026-12-11 | Spec | Maintainer accepted this spec (numbered 001 when accepted; renumbered 002 the same day when the restore spec moved to 001). Planning and implementation are not yet authorized. |
