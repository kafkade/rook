# Feature Specification: Warm-up set generator

**Feature Branch**: Not used (Spec Kit's Git extension is not installed; see `AGENTS.md`)

**Created**: 2026-12-21

**Status**: Accepted 2026-12-22. Implemented 2026-12-22 (merged in #139).

**Input**: User description: "#28": issue "Warm-up set generator" (release requirement R-18). Lifters want sensible warm-ups toward a heavy working set. Generate warm-up sets from a configurable scheme (percentages and reps) rounded to available plates; inserted as warm-up kind. Acceptance: scheme configurable; rounding uses the plate inventory; generated sets are marked warm-up and excluded from records. Reuse the plate calculation from spec 003 (the inventory loading and the per-exercise bar, FR-014 of spec 003).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Add warm-ups toward today's working weight (Priority: P1)

In the active workout, the lifter is about to squat 140 kg for their working sets. With one action on the exercise, rook adds warm-up sets before the first working set: the empty bar for 10, then 55 kg for 5, 85 kg for 3, and 112.5 kg for 2. Each weight is one their bar and plates can make, so the plate line under each row shows exactly what to load. The lifter completes the warm-ups like any other set.

**Why this priority**: This is the whole of R-18's user value. It works with the default scheme and the default inventories from spec 003, before the lifter configures anything.

**Independent Test**: With the default scheme and default kg inventory, put 140 kg in a back squat working set, add warm-ups, and confirm four warm-up rows appear before the working sets: bar × 10, 55 kg × 5, 85 kg × 3, and 112.5 kg × 2, each marked W and none completed. Repeat with 225 lb and confirm bar × 10, 90 lb × 5, 135 lb × 3, and 180 lb × 2.

**Acceptance Scenarios**:

1. **Given** a barbell exercise whose heaviest working set is 100 kg and the default scheme, **When** the lifter adds warm-ups, **Then** rook inserts bar (20 kg) × 10, 40 kg × 5, 60 kg × 3, and 80 kg × 2 before the first working set, marked warm-up and not completed.
2. **Given** a target of 140 kg, **When** a step's percentage gives a weight the plates can't make (56 kg, 84 kg, 112 kg), **Then** each is rounded to the nearest load the inventory can make (55 kg, 85 kg, 112.5 kg), using the bar chosen for that exercise.
3. **Given** a working set entered as 225 lb while the unit setting is kg, **When** the lifter adds warm-ups, **Then** they are calculated with the lb bar and inventory and entered in lb, because the set's entered unit wins (ADR 0005).
4. **Given** a light target of 30 kg on a 20 kg bar, **When** steps round to the same load (40% and 60% both round to the bar), **Then** only one set per load is added, so the lifter sees bar × 10 and 25 kg × 2.
5. **Given** a target that equals the bar, or an exercise with no working weight yet, **When** the lifter asks for warm-ups, **Then** none are added and rook explains why (nothing lighter than the target, or enter a working weight first).
6. **Given** generated warm-ups that are not yet completed, **When** the lifter changes the working weight and adds warm-ups again, **Then** the incomplete generated warm-ups are replaced by ones for the new target; completed warm-ups are kept.

---

### User Story 2 - Warm-ups never count as work (Priority: P1)

The lifter completes warm-ups and working sets and finishes the workout. Working volume, Progress, exercise usage counts, and (when #29 ships) personal records count only the working sets; the 112.5 kg warm-up double never appears as a best set.

**Why this priority**: R-18's acceptance requires it, and ADR 0007's "honest records" depends on it. A warm-up counted as work would inflate volume and could hide real records.

**Independent Test**: Complete four generated warm-ups and three working sets at 140 kg × 5, finish the workout, and confirm the workout's volume is 3 × 140 × 5 = 2,100 kg, that Progress shows 140 kg as the session's best, and that the warm-ups appear in History marked W.

**Acceptance Scenarios**:

1. **Given** completed generated warm-ups, **When** the workout's volume, Progress values, and exercise usage are computed, **Then** the warm-ups are excluded, exactly as manually marked warm-ups are today.
2. **Given** a completed generated warm-up, **When** the workout is finished, **Then** it still counts as a completed set for finishing the workout and appears in History marked W.
3. **Given** a generated warm-up, **When** the lifter changes its kind to working through the set menu, **Then** it counts as work from then on; rook doesn't override the lifter's own record of what they did.

---

### User Story 3 - My own warm-up scheme (Priority: P2)

The lifter warms up differently: two bar sets, then 50%, 70%, and 85% for 5, 3, and 1. They edit the scheme once in Settings, and every warm-up rook generates afterwards follows it.

**Why this priority**: R-18 requires a configurable scheme, but the default is useful without it.

**Independent Test**: Change the scheme to bar × 5, bar × 5, 50% × 5, 70% × 3, 85% × 1; relaunch; add warm-ups for 100 kg and confirm bar × 5, bar × 5, 50 kg × 5, 70 kg × 3, and 85 kg × 1.

**Acceptance Scenarios**:

1. **Given** the scheme editor, **When** the lifter adds, removes, reorders, or edits steps (empty bar, or a percentage of the target, each with reps), **Then** the change persists across relaunch and the next generation uses it.
2. **Given** an invalid scheme (no steps, a percentage outside the limits, reps outside the limits, too many steps, an empty-bar step after a percentage step, or percentages that don't rise from step to step), **When** the lifter tries to save, **Then** saving is refused with an explanation and the previous scheme remains.
3. **Given** a customized scheme, **When** the lifter makes a backup and restores it on a replacement device, **Then** the scheme comes back with it.
4. **Given** the lifter has never changed the scheme, **When** they open the editor, **Then** it shows the default scheme and offers a way back to it after changes.

---

### Edge Cases

- **Which weight is the target**: the heaviest weight among the exercise's sets that aren't warm-ups, completed or not, in that set's entered unit (see Assumptions).
- **Rounding ties**: a step exactly between two reachable loads rounds to the lighter one.
- **Rounding up to the target**: a step never produces a load equal to or heavier than the target; such a step is dropped.
- **Rounding below the bar**: any step lighter than the bar becomes the bar.
- **Duplicate loads**: when a percentage step rounds to the same load as the step before it, it is dropped; empty-bar steps the lifter configured are always kept, so bar × 5, bar × 5 stays two sets.
- **Empty inventory**: only the bar is reachable, so percentage steps become the bar and are dropped as duplicates of the bar step before them.
- **Unreachable target**: the working weight itself doesn't need to be reachable; warm-ups are rounded to reachable loads below it.
- **Mixed units in one exercise**: the target set's entered unit decides the unit, bar, and inventory for every generated set.
- **Sets already marked warm-up by hand**: they are kept and left alone; generated warm-ups go before the first set that isn't a warm-up.
- **Set limit**: if adding warm-ups would exceed the 100-set limit for an exercise, nothing is added and rook says so.
- **Rest**: completing a warm-up starts the exercise's rest like any set (existing behavior); warm-up-specific rest is out of scope.
- **Paused workout**: adding warm-ups doesn't resume or change the pause.
- **History editor**: completed workouts don't offer the generator; it serves preparing a lift, not correcting history.
- **Large text and VoiceOver**: the action, any preview, and the scheme editor remain usable at accessibility text sizes; generated rows read like other warm-up rows.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: In the active workout, the generator MUST be offered for exercises that offer the plate calculator: weight × reps rows of barbell or Smith machine exercises (spec 003 D1; D1 here). It MUST be an item in the exercise's actions menu that adds the warm-ups at once, without a preview; the item MUST show the target it will use and MUST read "Redo warm-ups" while the exercise has generated warm-ups (D4).
- **FR-002**: The target MUST default to the heaviest weight among the exercise's non-warm-up sets, in that set's entered unit. With no such weight, the generator MUST add nothing and ask for a working weight.
- **FR-003**: Each scheme step MUST be either "empty bar" or a percentage of the target, with a rep count. A percentage step's raw weight is the target × percentage.
- **FR-004**: Each raw weight MUST be rounded to the nearest total the exercise's bar and plate inventory can make, in the target's unit, using the same calculation as the plate calculator (spec 003 FR-004, FR-014) and the bar chosen for that exercise (spec 003 D2). Ties MUST round to the lighter load. Results lighter than the bar MUST become the bar; results equal to or heavier than the target MUST be dropped; a percentage step whose result equals the previous kept step's load MUST be dropped. Empty-bar steps MUST always be kept.
- **FR-005**: Generated sets MUST be inserted, in ascending load, immediately before the exercise's first set that isn't a warm-up. They MUST have kind warm-up, the step's reps, the rounded weight entered in the target's unit, and no effort or note, and MUST NOT be completed.
- **FR-006**: Generating again MUST replace the exercise's incomplete generated warm-ups and MUST keep completed ones and any set the lifter marked warm-up by hand.
- **FR-007**: Generation MUST be all-or-nothing: if it can't add all its sets (set limit, invalid target), nothing changes and rook explains why.
- **FR-008**: Generated warm-ups MUST be excluded from working volume, Progress, exercise usage counts, and personal records exactly as other warm-ups are (ADR 0005, ADR 0007), and MUST still count as completed sets for finishing a workout.
- **FR-009**: The lifter MUST be able to edit, delete, reorder, complete, and change the kind of a generated set like any set. A generated set whose kind is changed MUST be treated as an ordinary set of its new kind.
- **FR-010**: Generated warm-ups MUST NOT change how the exercise's other sets are prefilled, which kind they repeat, or the Previous values they show, in this or the next workout (D2).
- **FR-011**: The lifter MUST be able to view and edit the warm-up scheme. Scheme edits MUST be validated by shared rules (not in the view): 1 or more steps up to a limit, empty-bar steps only before percentage steps, percentages within limits and rising from one percentage step to the next, and whole reps within limits. Invalid edits MUST be refused with an explanation and change nothing.
- **FR-012**: A default scheme MUST be available before any configuration: empty bar × 10, 40% × 5, 60% × 3, 80% × 2. The lifter MUST be able to restore it.
- **FR-013**: The scheme and whether each set was generated MUST persist across relaunch, be included in encrypted backups, and restore with them. Stores and backups from before this feature MUST open and restore with the default scheme and their sets unchanged.
- **FR-014**: The generator, any preview, and the scheme editor MUST use native accessible controls, support Dynamic Type including accessibility sizes, and give VoiceOver a spoken result (for example "Added 4 warm-up sets") (N-08).
- **FR-015**: The generator MUST work fully offline and MUST NOT add network access, telemetry, or notifications.

### Key Entities

- **Warm-up scheme**: an ordered list of steps the lifter configures once. Each step is "empty bar" or a percentage of the target, with reps.
- **Target**: the working weight warm-ups lead to, with its entered unit.
- **Generated warm-up**: a warm-up set rook added from the scheme, distinguishable from sets the lifter marked warm-up by hand, so it can be replaced (FR-006) and kept out of set matching (FR-010).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From the active workout, the lifter adds a full warm-up for an exercise in two taps (the exercise menu, then its warm-up item), with no typing.
- **SC-002**: For a fixture table of at least 40 targets across default and customized kg and lb inventories, schemes, and bars, 100% of generated loads match the expected sets, and 100% are loads the inventory can make.
- **SC-003**: 0 generated warm-ups count toward volume, Progress, usage counts, or records in any tested workout.
- **SC-004**: After a workout with generated warm-ups, the next workout from the same routine prefills 100% of its working sets with the previous working values and kinds, not warm-up values.
- **SC-005**: A lifter can change one scheme step in under 1 minute.
- **SC-006**: Customized schemes survive relaunch and backup → restore on a replacement device in 100% of tested cases; older stores and backups open with the default scheme.

## Assumptions

- The default scheme is a common linear ramp; lifters with other habits change it once (User Story 3).
- One scheme applies to every eligible exercise (D3).
- Percentages are of the total target weight, including the bar.
- The target is the exercise's heaviest non-warm-up weight because warm-ups lead to the top set; when back-off or drop sets follow, they are lighter and don't change it.
- Limits (number of steps, percentage range and step, reps range) are set in the plan, sized for real schemes (for example up to 8 steps, 5–95%, 1–30 reps).
- Rounding uses spec 003's inventory and bar choice unchanged; this feature adds no inventory settings.
- Generated warm-ups are added in the active workout. Routines keep their sets × reps × weight plans; routine editing and the history editor don't offer the generator in this release.
- The generator is iPhone-only for the Alpha; the macOS app (1.0) and Apple Watch are out of scope.

## Traceability *(mandatory)*

- **Release requirements**: R-18 (primary). Related: R-17 (rounding reuses the plate calculation; spec 003 FR-014), R-19 (warm-ups never produce records), R-10 (entered units display back exactly as entered), R-02 (kg and lb), N-01 (offline), N-04 (versioned, data-preserving change), N-05 (rules live in Rust and are checked from Swift), N-08 (accessible native controls).
- **Issue**: #28. Depends on #19 (set kinds, implemented) and #27 (plate calculator, implemented in spec 003).
- **Related ADRs**: [ADR 0005](../../docs/adr/0005-set-model-and-measures.md) (set kinds; warm-ups excluded from records and working volume; entered units), [ADR 0007](../../docs/adr/0007-derived-metrics-and-records.md) (only working, drop, and failure sets count), [ADR 0006](../../docs/adr/0006-data-interchange-formats.md) (archive versioning), [ADR 0009](../../docs/adr/0009-on-device-training-rules.md) (training rules computed on device).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Warm-up generation | None. Warm-ups exist only when the lifter marks a set's kind by hand. | Searched `crates/` and `apple/` |
| Set kinds | Warm-up, working (default), drop, failure. The set-number menu changes kind; warm-ups show W. | [`SetKind`](../../crates/rook-core/src/lib.rs) (line 163); `PROJECT-BRIEF.md` (line 85) |
| Warm-up exclusion | `counts_as_work` (completed and not warm-up) filters working volume and exercise usage; Progress skips warm-ups. Warm-ups still count as completed sets for finishing. Personal records (#29, R-19) aren't implemented yet. | [`counts_as_work`](../../crates/rook-core/src/lib.rs) (line 424), `volume_kg` (line 776), [`manage.rs`](../../crates/rook-core/src/manage.rs) (lines 164, 214), [`HistoryProgress.swift`](../../apple/Rook/HistoryProgress.swift) (line 249) |
| Plate rounding | `PlateInventory::loading` / `plate_loading` return either a reachable loading or the nearest loads below and above with a reason; `PlateSettings::bar_for` gives the exercise's remembered bar or the unit's default. | [`plates.rs`](../../crates/rook-core/src/plates.rs) (lines 211, 266, 374, 556) |
| Eligible exercises | `offers_plate_calculator`: weight × reps with barbell or Smith machine equipment. | [`plates.rs`](../../crates/rook-core/src/plates.rs) (line 348) |
| Default inventories | 20 kg bar with 25, 20, 15, 10, 5, 2.5, 1.25 kg plates (every 2.5 kg step to 405 kg); 45 lb bar with 45, 35, 25, 10, 5, 2.5 lb plates (every 5 lb step to 735 lb). | [`default_kg`, `default_lb`](../../crates/rook-core/src/plates.rs) (lines 117, 139) |
| Adding sets | Add set appends a copy of the last set, including its kind; sets can be moved and swiped away. 100 sets per exercise at most. | [`add_set`](../../crates/rook-db/src/lib.rs) (line 670); [`MAX_SETS`](../../crates/rook-core/src/lib.rs) (line 22) |
| Next workout from a routine | The routine plans N sets per exercise. Set *i* repeats the kind of set *i* in that routine slot's last session, and prefills values from set *i* of the exercise's previous session. Inserting warm-ups before working sets therefore shifts which kinds and values the next workout takes: with 3 planned sets after a session of 3 warm-ups + 3 working sets, all 3 would start as warm-ups with warm-up weights. | [`Workout::from_routine`](../../crates/rook-core/src/lib.rs) (lines 669–750), [`PreviousSessions::set`](../../crates/rook-core/src/lib.rs) |
| Previous column | Each active set shows set *i* of the exercise's previous session, by index. | [`rook-ffi` `resolve`](../../crates/rook-ffi/src/lib.rs) (line 776) |
| Exercise actions | Each exercise header has a note button and an actions menu: Rest timer, Move up, Move down, Remove exercise. | [`ExerciseHeader`](../../apple/Rook/WorkoutView.swift) (line 333) |
| Settings | One JSON settings record; optional fields use serde defaults, so older records read (spec 003 added `plates` this way). | [`Settings`](../../crates/rook-core/src/lib.rs) (line 60) |
| Versions | Store schema 10; archive version 9. | [`SCHEMA_VERSION`](../../crates/rook-db/src/lib.rs) (line 30), [`ARCHIVE_VERSION`](../../crates/rook-core/src/lib.rs) (line 25) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Settings gain the warm-up scheme; an absent value reads as the default, so older stores and backups need no rewrite. Sets record whether rook generated them, so regeneration replaces only those (FR-006) and set matching skips them (FR-010, D2); absent, a set reads as not generated. Whether either needs a schema or archive version increment, and what an older build does with a newer backup, is decided in the plan under N-04 and ADR 0006. Existing sets are never rewritten.
- **Encryption, keys, and secrets**: The scheme and generated sets live in the existing encrypted store and in encrypted backups like other settings and sets. No keys or secrets involved.
- **Interruption and recovery**: Generation and scheme saves are each all-or-nothing; an interrupted one leaves the previous sets or scheme. Generated sets persist across termination like any set in the active workout.
- **Privacy**: The scheme and generated sets stay on-device and out of logs, notifications, and Live Activities. A plaintext archive export (#32) would include them along with other settings and sets.

## Out of scope

- Warm-ups for dumbbell, machine, cable, kettlebell, band, bodyweight, timed, and distance exercises (D1).
- Per-exercise schemes (D3), warm-ups stored in routines, and warm-up-specific rest times.
- Automatic warm-ups without a lifter action, including regenerating them in the next workout (D2 C, a possible follow-up).
- Progression suggestions or changing the working weight (ADR 0009 rules beyond this calculation).
- Generating warm-ups in the history editor or for completed workouts.
- Apple Watch, macOS, widgets, and Shortcuts.

## Decisions

### D1: Which exercises offer the generator

- **Options**: A: exercises that offer the plate calculator (weight × reps, barbell or Smith machine). B: every weight × reps exercise; exercises without a bar round to a fixed step per unit (for example 2.5 kg or 5 lb). C: A, plus dumbbells rounded to a configurable dumbbell set.
- **Recommendation**: A. R-18 says rounding uses the plate inventory, which only exists for bar exercises; B and C need a new rounding rule and settings with no inventory behind them. Keeping the same eligibility as the plate calculator also means every generated row shows its plate line.
- **Status**: Resolved 2026-12-21 by the maintainer: **A**, the exercises that offer the plate calculator.

### D2: What the next workout does with generated warm-ups

- **Options**: A: nothing special; generated warm-ups are ordinary rows, so the existing index rules shift the next workout's kinds and prefilled values (see Current behavior). B: generated warm-ups are recorded as generated and left out when matching sets for kinds, prefill, and Previous; the next workout starts with the routine's working sets only, and the lifter generates warm-ups again with one action. C: as B, and the next workout also regenerates warm-ups automatically, from that day's target, for exercises that had generated warm-ups last time.
- **Recommendation**: B. A makes the next workout wrong in a way the lifter has to fix by hand (SC-004). B keeps working sets aligned and leaves hand-marked warm-ups behaving exactly as today. C is convenient but adds sets without a lifter action and needs a rule for when the lifter stops wanting them; it can follow later on top of B without a format change.
- **Status**: Resolved 2026-12-21 by the maintainer: **B**, generated warm-ups are recorded as generated, left out of set matching, and not carried into the next workout.

### D3: One scheme or per-exercise schemes

- **Options**: A: one scheme for every eligible exercise. B: one default scheme, plus an optional per-exercise scheme (like remembered rest and bar choices).
- **Recommendation**: A for the Alpha. A single editable ramp covers squat, bench, deadlift, and press for most lifters, and keeps the editor to one screen. B can be added later without changing generated sets.
- **Status**: Resolved 2026-12-21 by the maintainer: **A**, one scheme for every eligible exercise.

### D4: Where the lifter adds warm-ups (visual; decide from mockups)

- **Options**: A: an "Add warm-ups" item in the exercise actions menu that inserts the sets immediately (two taps). B: the same menu item opens a short preview of the warm-up sets with their loads and plates, the target (editable), and Add (three taps). C: an inline "Add warm-ups" action above the first working set of eligible exercises that have no warm-ups yet, inserting immediately (one tap); the menu item stays for regenerating.
- **Recommendation**: A or C, subject to mockups. Generated rows already show their loads and plate lines in place, and they can be deleted or regenerated, so a preview mostly adds a tap; C is the most discoverable but adds a row to every eligible exercise. Per the maintainer's preference, decide from rendered mockups of each option in light, dark, and accessibility sizes before accepting this spec.
- **Status**: Resolved 2026-12-22 by the maintainer: **A**, an exercise-menu item that adds the warm-ups at once. Following the recommendation that accompanied the choice, the item shows its target as a subtitle (for example "Add warm-ups · to 140 kg", like Rest timer's "2:00") and reads "Redo warm-ups" when generated warm-ups exist. If A proves hard to find in use, C's inline row can be added later without a data change. History: on 2026-12-21 the maintainer asked for rendered mockups of A, B, and C before deciding. Mockups of each option (light, dark, and accessibility XXXL), plus the scheme editor, were rendered the same day as local, illustrative browser renderings in `.impeccable/mocks/decision/warmups-*.png`.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-21 | Spec decisions | Maintainer chose D1 = A, D2 = B, D3 = A; D4 waits for rendered mockups. |
| 2026-12-21 | Spec | Maintainer approved this spec with those decisions. D4 remains open; planning and implementation are not yet authorized. |
| 2026-12-22 | D4 | Maintainer chose **A** (menu item, adds at once) from the rendered mockups, as recommended with the target shown in the item. Planning and implementation are not yet authorized. |
| 2026-12-22 | Scheme editor mockup | Maintainer approved the Settings › Warm-ups mockup (`warmups-scheme.png`). |
