# Feature Specification: Estimated 1RM and personal records

**Feature Branch**: Not used (Spec Kit's Git extension is not installed; see `AGENTS.md`)

**Created**: 2026-12-23

**Status**: Accepted 2026-12-23. Implemented 2026-12-23 (merged in #140).

**Input**: User description: "#29": issue "Estimated 1RM and personal records" (release requirement R-19). Lifters want to know when they set a record, without invented achievements. Compute Epley e1RM and per-exercise records per ADR 0007; show a record marker on the set that set it and a records list per exercise. Acceptance: formula and set inclusion rules match ADR 0007 with tests; warm-ups never produce records; records recompute after edits and imports. No streaks, badges, or social comparison.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See a record when I set it (Priority: P1)

The lifter's best squat so far is 140 kg × 5. Today they complete 145 kg × 5. When they tick the set, the row shows a quiet record marker naming what it beat: heaviest weight and best estimated 1RM (169.2 kg, Epley). Nothing else happens: no animation, badge, or sound.

**Why this priority**: This is the core of R-19 and of ADR 0007's "a record is shown when it happens". It uses data rook already stores, so it delivers value on the first workout after the update.

**Independent Test**: With a history whose best back squat is 140 kg × 5, complete 145 kg × 5 in a new workout. Confirm the set shows a record marker for heaviest weight and best e1RM, and that a following 140 kg × 5 set shows none.

**Acceptance Scenarios**:

1. **Given** earlier completed working sets of an exercise, **When** the lifter completes a set that beats all of them on a record type, **Then** that set shows a record marker, and its accessible description names each record type it set (for example "Record: heaviest weight, estimated 1RM").
2. **Given** a completed set that equals but doesn't beat the best, **When** it's completed, **Then** it shows no marker; the earlier set keeps the record.
3. **Given** a set marked warm-up, generated or by hand, **When** it's completed, **Then** it never shows a marker, whatever its load.
4. **Given** a record set, **When** the lifter un-completes it or changes its values, **Then** the marker updates at once, and a later set in the same workout may take the record instead.
5. **Given** the exercise's first ever session, **When** the lifter completes sets, **Then** markers follow D3.

---

### User Story 2 - See my records for an exercise (Priority: P1)

The lifter wants to know their bests for the bench press. They open the exercise's records and see each record type with its value, the set that set it, and its date: heaviest weight 100 kg (Dec 2), best e1RM 116.7 kg from 100 × 5 (Dec 2), best set volume 900 kg from 90 × 10 (Nov 28), best session volume 4,200 kg (Dec 9), and the most reps at each weight they've lifted. The Epley formula is named next to the e1RM.

**Why this priority**: The issue requires a records list per exercise. Without it, a record seen once is lost.

**Independent Test**: With a synthetic history for one exercise, open its records and confirm each value, set, and date matches a hand-computed table, including that a 13-rep set produces no e1RM.

**Acceptance Scenarios**:

1. **Given** completed working, drop, or failure sets of a weight × reps exercise, **When** the lifter opens its records, **Then** they see heaviest weight, best e1RM, best set volume, best session volume, and most reps at each weight (D2), each with the set or session that set it and its date.
2. **Given** an exercise logged in more than one measure (for example after a measure change), **When** the lifter opens records, **Then** each measure's records are shown separately, never mixed.
3. **Given** an exercise with no completed working sets, **When** the lifter opens its records, **Then** they see that there are no records yet, with no invented values.
4. **Given** a record set entered in lb while the unit setting is kg, **When** it's listed, **Then** its value reads back as entered (R-10), and comparisons with kg sets are made on the same canonical weight.
5. **Given** a record row, **When** the lifter taps it, **Then** they reach the workout that contains the set.

---

### User Story 3 - Records stay true after corrections (Priority: P2)

The lifter mistyped 1000 kg instead of 100 kg last week, and it shows as a record. They correct it in the history editor (spec 002), and the record goes back to the real best. Deleting a workout, merging two exercises, or restoring a backup gives the same result, and so will importing a Strong CSV (#33).

**Why this priority**: R-19 requires records to recompute after edits and imports. A record that can't be corrected would make the feature dishonest, the opposite of ADR 0007.

**Independent Test**: Record a 1000 kg × 5 squat, confirm it holds every squat record, correct it to 100 kg × 5 in the history editor, and confirm the records list and markers now show the true bests.

**Acceptance Scenarios**:

1. **Given** a record set, **When** the lifter edits its weight, reps, kind, or completion in the history editor and saves, **Then** records and markers recompute, both for that workout and for later workouts whose markers depended on it.
2. **Given** a workout holding records, **When** it's deleted, **Then** the next best sets become the records.
3. **Given** two exercises merged into one, **When** records are shown, **Then** they combine the merged history.
4. **Given** a backup restored on a replacement device, **When** records are shown, **Then** they match the original device's.

---

### Edge Cases

- **e1RM range**: Epley, `weight × (1 + reps / 30)`, for 1–12 reps; a single equals its weight; sets above 12 reps produce no e1RM (ADR 0007).
- **Ties**: an equal value is not a new record; the earliest set keeps it. Sets in the same workout are ordered by their position in it.
- **Same workout**: a later set beating an earlier set in the same workout takes the record; the earlier set's marker remains, because it was a record when it happened (D4).
- **Zero and empty loads**: sets with no weight never set weight-based records.
- **Assisted bodyweight sets** (negative load): never set added-load records; they may set rep records (D1).
- **Incomplete sets** never count, even if they hold heavier values.
- **Drop and failure sets** count, as ADR 0007 says.
- **Unit display**: values show in the unit the record set was entered in; best session volume shows in the unit setting.
- **Deleted, merged, and archived exercises**: merged history follows the target exercise; archived exercises keep their records visible from history.
- **Large history**: records stay quick to show with several years of workouts (SC-004).
- **Active workout resumed after relaunch**: markers recompute from stored sets and look the same.
- **Large text and VoiceOver**: markers have text equivalents and don't rely on color; record lists remain readable at accessibility sizes.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Records MUST be computed on the device from stored completed sets, on demand, and never stored as facts (ADR 0007), so edits, deletions, merges, restores, and imports update them with no extra step.
- **FR-002**: Only completed `working`, `drop`, and `failure` sets MUST count. Warm-ups, generated or marked by hand, and incomplete sets MUST never count (ADR 0005, ADR 0007).
- **FR-003**: Estimated 1RM MUST use Epley, `weight × (1 + reps / 30)`, for 1–12 reps; a single MUST equal its weight; sets above 12 reps MUST produce no e1RM. The formula MUST be named wherever an e1RM is shown.
- **FR-004**: For weight × reps exercises, the records MUST be: heaviest weight, best e1RM, best set volume (weight × reps), best session volume (sum of counted sets' weight × reps in one workout), and most reps at a given weight (D2).
- **FR-005**: Other measures MUST have the measure-appropriate records chosen in D1, and no others.
- **FR-006**: Records MUST be kept per exercise and per measure the exercise was performed in, following exercise identity across routines, renames, and merges, and never mixing measures.
- **FR-007**: A set MUST be a record set for a type when its value is greater than every earlier counted set of the same exercise and measure, ordered by workout start and then by position in the workout; ties MUST NOT create records.
- **FR-008**: In the active workout, a completed record set MUST show a record marker, updated when sets are completed, un-completed, or edited. The marker MUST have an accessible description naming each record type it set.
- **FR-009**: Completed workouts in History MUST show the same markers on the sets that were records when they were performed (D4).
- **FR-010**: Each exercise MUST offer a records list (D5 for placement) showing every record type's current best: value, the set or session that set it, and its date, with a way to open that workout.
- **FR-011**: Values MUST display in the set's entered unit, and comparisons MUST use canonical weights, so kg and lb history compare correctly and read back exactly as entered (R-10).
- **FR-012**: Records and markers MUST recompute after any change to history: a history edit, a deleted workout, a merge, a restore, and a future import (#33).
- **FR-013**: The first session of an exercise MUST follow D3.
- **FR-014**: There MUST be no streaks, badges, scores, sounds, notifications, or comparisons with other people (ADR 0007). A marker MUST NOT interrupt logging.
- **FR-015**: Markers and records lists MUST use accessible native controls, support Dynamic Type including accessibility sizes, and never convey a record by color alone (N-08).
- **FR-016**: The feature MUST work fully offline and add no network access, telemetry, or notifications (N-01, N-03).

### Key Entities

- **Record type**: what is compared, per measure: for example heaviest weight, best e1RM, best set volume, best session volume, most reps at a weight (FR-004, D1).
- **Record**: for one exercise, measure, and record type, the current best value and the set or session that holds it.
- **Record set**: a completed set that, when performed, beat every earlier counted set on at least one record type. It is derived, not stored.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For a fixture table of at least 50 synthetic sets across weight × reps and the other measures, including warm-ups, ties, 12- and 13-rep sets, kg and lb, and drop and failure sets, 100% of computed records and e1RM values match the expected values.
- **SC-002**: 0 warm-up sets (generated or hand-marked) produce a record or a marker in any tested history.
- **SC-003**: After a history edit, deletion, merge, or restore, 100% of tested records and markers match a recomputation from scratch.
- **SC-004**: With a synthetic history of 1,000 workouts, an exercise's records list appears within 1 second and completing a set updates its marker without a perceptible delay.
- **SC-005**: A record shows on the set at the moment it's completed, with no extra taps.
- **SC-006**: Every marker has a VoiceOver description naming the record types; the accessibility audit passes at default and largest text sizes.

## Assumptions

- Records compare sets of the same exercise ID and measure; history before a merge combines under the target exercise because merges rewrite references (spec 002 and the merge flow).
- "Earlier" means an earlier workout start, then an earlier position within a workout; for the active workout, completion is what makes a set count.
- Records shown in the active workout compare against finished workouts and earlier completed sets of the active one.
- Bodyweight is not recorded, so bodyweight-rep records use reps and added load only, never total load.
- Records list values for one record type use the record set's entered unit; best session volume uses the unit setting, like working volume today.
- The existing Progress chart keeps its per-workout bests; moving its calculation into the shared core or linking it to records belongs to #30.
- iPhone only for the Alpha; the macOS app's records view is #109.

## Traceability *(mandatory)*

- **Release requirements**: R-19 (primary). Related: R-16 (edits recompute records), R-23 (imports recompute records), R-20 (per-exercise history and charts, #30, which will build on these records), R-10 (entered units read back), N-01, N-03, N-05 (rules in Rust, checked from Swift), N-08.
- **Issue**: #29. Depends on #19 (set kinds, done) and #26 (history edits, done). #28 (warm-ups) is done; its generated warm-ups are excluded by kind.
- **Related ADRs**: [ADR 0007](../../docs/adr/0007-derived-metrics-and-records.md) (formula, set inclusion, records per exercise, no gamification), [ADR 0005](../../docs/adr/0005-set-model-and-measures.md) (set kinds, entered units), [ADR 0015](../../docs/adr/0015-edit-completed-workouts-by-validated-replacement.md) (history edits).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Records and e1RM | None. No e1RM, record, or marker logic exists in Rust or Swift. | Searched `crates/` and `apple/Rook` for "e1rm", "epley", "record" |
| Counting rule | `WorkoutSet::counts_as_work` (completed and not warm-up) already filters working volume and usage. | [`counts_as_work`](../../crates/rook-core/src/lib.rs) |
| Progress | A separate Progress tab charts one per-workout best per exercise and measure (top weight, reps, longest, distance, and so on), computed in Swift, leaving out warm-ups and incomplete sets. Series follow merges and split by measure. It shows no records or e1RM. | [`ProgressViewPage`, `ProgressMetric`](../../apple/Rook/HistoryProgress.swift) (lines 155–352) |
| History detail | Lists each exercise's completed sets with their summary, details, and notes; no markers. | [`WorkoutHistoryDetail`](../../apple/Rook/HistoryProgress.swift) (line 50) |
| Active workout set row | Shows the set marker, Previous, fields, the plate line, and the completion button; no record marker. | [`SetRow`](../../apple/Rook/WorkoutView.swift) |
| History edits and merges | Editing or deleting a completed workout replaces stored records (ADR 0015); merging moves every reference to the target exercise. Derived values recompute from stored sets. | [`history.rs`](../../crates/rook-core/src/history.rs), [`manage.rs`](../../crates/rook-core/src/manage.rs) |
| Imports | Not implemented (#33, #34). | Release contract R-23 |
| Versions | Store schema 11; archive version 10. | [`SCHEMA_VERSION`](../../crates/rook-db/src/lib.rs), [`ARCHIVE_VERSION`](../../crates/rook-core/src/lib.rs) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. Records are derived from stored sets on demand (ADR 0007, FR-001), so there is no schema or archive change and nothing to migrate.
- **Encryption, keys, and secrets**: Unchanged. Records are computed in memory from the encrypted store and shown on screen only.
- **Interruption and recovery**: Unchanged. Nothing is written, so termination can't leave records inconsistent; after relaunch they recompute from stored sets.
- **Privacy**: Records stay on the device and out of logs, notifications, and Live Activities. A future plaintext export (#32) carries the sets, not the derived records.

## Out of scope

- Streaks, badges, scores, sounds, notifications, celebrations, and comparisons with other people (ADR 0007).
- Records charts and per-exercise history pages (#30), and moving Progress's calculation into the shared core (#30).
- Other e1RM formulas or a formula setting.
- Records in the macOS app (#109), Apple Watch, widgets, and the Lock Screen.
- Endurance metrics such as best efforts and training load (ADR 0010, 2.0).
- Bodyweight tracking and total-load records for bodyweight exercises.

## Decisions

### D1: Records for measures other than weight × reps

- **Options**: A: weight × reps only for now; other measures get no records. B: one natural record per measure, matching Progress: bodyweight reps → most reps in a set and heaviest added load; reps only → most reps in a set; duration → longest time; distance → longest distance; distance × duration → longest distance and fastest pace for a distance band. C: B without pace (distance × duration → longest distance only).
- **Recommendation**: C. ADR 0007 asks for measure-appropriate records, and lifters doing pull-ups or planks expect them. Pace needs distance bands and belongs with 2.0's endurance metrics (ADR 0010), so C is honest without inventing comparisons.
- **Status**: Resolved 2026-12-23 by the maintainer: **C**, one natural record per measure (bodyweight reps: most reps in a set and heaviest added load; reps only: most reps in a set; duration: longest time; distance and distance × duration: longest distance), with no pace records.

### D2: "Most reps at a given weight"

- **Options**: A: exact weight: a set is a rep record if no earlier set at exactly that weight had as many reps; every new weight is a record. B: at-or-above: a set is a rep record if no earlier set at the same or a heavier weight had as many reps, so a first-ever light weight doesn't count. C: drop this record type and rely on e1RM.
- **Recommendation**: B. Exact weights make every unfamiliar load a "record" (141 kg × 1 the first time), which reads as invented achievement. At-or-above rewards real rep PRs, and the list shows one line per weight where a rep record stands.
- **Status**: Resolved 2026-12-23 by the maintainer: **B**, at-or-above: a set is a rep record when no earlier set at the same or a heavier weight had as many reps.

### D3: The first session of an exercise

- **Options**: A: every first-session set that beats earlier sets of that workout is marked, so the first workout shows many markers. B: the first session sets a baseline with no markers; records still appear in the list, and markers start from the second session.
- **Recommendation**: B. Marking everything on day one is noise and the kind of fabricated achievement the product avoids; the records list still shows the baseline honestly.
- **Status**: Resolved 2026-12-23 by the maintainer: **B**, the first session sets a baseline with no markers; markers start from the second session.

### D4: Markers in history

- **Options**: A: History shows markers on sets that were records when performed, even if later beaten (a record of when it happened). B: History marks only sets that are still the current best. C: No markers in history; records only in the list.
- **Recommendation**: A. ADR 0007 says a record is shown "when it happens and in history, with the set that set it". A historical marker is a true statement about that day, and it doesn't move when a later workout beats it, only when an earlier one is corrected.
- **Status**: Resolved 2026-12-23 by the maintainer: **A**, History marks sets that were records when performed.

### D5: Where markers look and where the records list lives (visual; decide from mockups)

- **Options**: A: a small marker glyph with the record type name under the set row (like the plate line), and a records section opened from the exercise's ••• menu in the workout and from History. B: a marker glyph beside the set number only, and a records list in the Progress tab under the chosen exercise. C: A's row marker, with B's Progress placement.
- **Recommendation**: C, subject to mockups. A line under the row names what was beaten, which a lone glyph can't, and VoiceOver reads it. Progress is already where an exercise's history lives and is where #30 will grow per-exercise pages. Per the maintainer's preference, decide from rendered mockups in light, dark, and accessibility sizes before accepting this spec.
- **Status**: Resolved 2026-12-23 by the maintainer: **C**, a line under the set row naming the record types, and the records list in the Progress tab under the chosen exercise. The visual treatment of the line and the list is still to be chosen from rendered mockups (light, dark, accessibility XXXL) before planning, as spec 003 did for its plate line. Mockups of three line treatments (A: "Record" and the record types; B: each record with the value it beat; C: neutral record-type tags) and the Progress records list were rendered on 2026-12-23 as local, illustrative browser renderings in `.impeccable/mocks/decision/records-*.png`. On 2026-12-23 the maintainer chose treatment **A**: a summit mark, "Record", and the record types in secondary text, on one line under the set row (wrapping at large text sizes), in plain text rather than the interaction tint because it isn't tappable. The same line marks record sets in History. The maintainer approved the Progress records list mockup (`records-list.png`) with the plan on 2026-12-23.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-23 | Spec decisions | Maintainer chose the recommended options: D1 = C, D2 = B, D3 = B, D4 = A, D5 = C. |
| 2026-12-23 | Spec | Maintainer accepted this spec. D5's visual treatment waits for mockups; planning and implementation are not yet authorized. |
| 2026-12-23 | D5 visual treatment | Maintainer chose mockup A (one quiet line: summit mark, "Record", record types). |
| 2026-12-23 | Records list mockup | Maintainer approved the Progress records list mockup. |
