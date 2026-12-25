# Feature Specification: Per-exercise history and progress charts

**Feature Branch**: Not used (Spec Kit's Git extension is not installed; see `AGENTS.md`)

**Created**: 2026-12-24

**Status**: Accepted 2026-12-24. Implemented 2026-12-24, awaiting review and hosted CI.

**Input**: User description: issue #30 "Per-exercise history and progress charts" (Alpha step 16, release requirement R-20). Progress should be visible per movement across all routines: an exercise detail screen with history, e1RM, best set, and volume charts keyed by exercise. Acceptance: charts combine history from every routine; accessible VoiceOver chart descriptions; kg/lb display; ADR 0007. Reuse the record rules from spec 005 and the existing Progress series, and keep rules in the shared core.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See how one exercise is going (Priority: P1)

The lifter squats in two routines, Leg day and Full body. They open Progress and choose the barbell back squat. One screen shows its estimated 1RM per workout, from both routines in one line, and they can switch to heaviest weight, best set volume, or session volume.

**Why this priority**: This is the core of R-20. The numbers already exist in history; today only heaviest weight and total reps are charted.

**Independent Test**: With a synthetic history of one exercise in two routines, open the exercise and confirm that each chart has one point per workout with a value, from both routines in date order, and that every value matches a hand-computed table.

**Acceptance Scenarios**:

1. **Given** finished workouts from different routines and one started empty, all with the same exercise, **When** the lifter opens the exercise, **Then** each chart combines them in one series, ordered by workout start.
2. **Given** a workout with 140 kg × 5, 145 kg × 5, and 140 kg × 5 completed, **When** the charts are shown, **Then** that workout reads 169.2 kg estimated 1RM, 145 kg heaviest weight, 725 kg best set volume, and 2,125 kg session volume.
3. **Given** a workout whose sets were all above 12 reps, **When** the estimated 1RM chart is shown, **Then** it has no point for that workout, the workout stays in the workouts list marked "No estimate", and the other charts include it.
4. **Given** an estimated 1RM chart, **When** it's shown, **Then** the Epley formula and its 1–12 rep range are named on the same screen.
5. **Given** only one workout with the exercise, **When** it's opened, **Then** the chart shows that single value and claims no trend.

---

### User Story 2 - Read the workouts behind the chart (Priority: P1)

Looking at a dip in the chart, the lifter wants to know what they did that day. Below the chart, each workout with the exercise is listed newest first, with its date, workout name, sets, and the charted value. They tap one and reach the full workout in History.

**Why this priority**: The issue asks for history as well as charts. The list explains every point and is the exact text equivalent of the chart.

**Independent Test**: With the same history, confirm that every workout containing counted sets of the exercise is listed once with its sets as entered, and that tapping it opens that workout.

**Acceptance Scenarios**:

1. **Given** an exercise with history, **When** its screen is open, **Then** its workouts are listed newest first, each with date, workout name, counted sets as entered, and the value for the selected chart.
2. **Given** a listed workout, **When** the lifter taps it, **Then** they reach that workout's detail, and going back returns to the same exercise and chart.
3. **Given** warm-up or incomplete sets in a workout, **When** it's listed, **Then** those sets are left out, and a workout with no counted sets of the exercise isn't listed.
4. **Given** a charted workout, **When** the lifter corrects or deletes it from History, **Then** the chart, list, and records show the result without restarting the app.

---

### User Story 3 - Use the charts with VoiceOver (Priority: P1)

A VoiceOver user opens the exercise. The chart announces what it shows, for example "Estimated 1RM per workout, kilograms. 6 workouts, November 5 to December 23. Latest 169.2, highest 169.2." They can then step through its points, each read as a date and a value with its unit.

**Why this priority**: Accessible chart descriptions are an acceptance criterion of the issue and R-20. Today's chart is labelled only with the metric's name.

**Independent Test**: With VoiceOver's accessibility information inspected on a known history, confirm the summary's figures and that every point's date and value can be reached.

**Acceptance Scenarios**:

1. **Given** any chart, **When** VoiceOver focuses it, **Then** it reads the metric, unit, number of workouts with a value, date range, latest value, and highest value.
2. **Given** a chart, **When** the user moves through its points, **Then** each reads its date and value with the unit.
3. **Given** a different chart or unit setting, **When** it changes, **Then** the description matches what is shown.
4. **Given** the largest accessibility text size, **When** the screen is open, **Then** no name or value is truncated and the same information is reachable by scrolling.

---

### User Story 4 - Switch between kg and lb (Priority: P2)

The lifter logged one session in lb while travelling. The chart uses the unit in Settings for every point, so the line is comparable; the workout's own sets still read "285 lb × 6".

**Why this priority**: Required by R-20, but it affects only lifters who mix or change units.

**Independent Test**: With kg and lb sets of one exercise, view the charts under each unit setting and compare values, axis, and set text with a hand-computed table.

**Acceptance Scenarios**:

1. **Given** history in both units, **When** a weight-based chart is shown, **Then** every point, the axis, the list's charted values, and the spoken description use the unit setting.
2. **Given** a set entered in lb, **When** its workout is listed under a kg setting, **Then** the set reads back in lb exactly as entered, and records keep the entered unit as spec 005 defines.
3. **Given** the unit setting changes, **When** the lifter returns to the exercise, **Then** charts and values use the new unit with no stored value changed.

---

### Edge Cases

- **No history**: Progress keeps its current first-use message, with no empty chart or sample data.
- **Only warm-up or incomplete sets**: the exercise has no counted work, so it isn't offered in Progress. Today it is offered, with a "no records" message.
- **No value for one chart** (all sets above 12 reps, or assisted-only bodyweight sessions): the chart area says there is nothing to show for that measure; other charts still work.
- **Zero-weight sets**: they stay in the workouts list but add no weight-based point, matching the record rules. Today a zero-weight workout charts as 0.
- **Several measures**: an exercise logged with more than one measure keeps a separate series for each, never mixed, named by measure as today.
- **Same exercise twice in one workout** (for example after a merge): both rows count toward one point.
- **Two workouts on one day**: two separate points and two list rows.
- **Renamed, merged, and archived exercises**: history follows the exercise's identity and shows its current name; archived exercises stay available.
- **Exercise merged or its last workout deleted while its screen is reachable**: the screen follows the merge target or shows that nothing remains, without an error.
- **Active workout**: its sets don't appear in charts or the workouts list until it's finished, as today. Spec 005's records include it, so a record can be higher than the chart's highest point until then.
- **Backdated or edited start time**: points and rows follow the corrected start.
- **Long history**: every workout is charted (D5) and records stay reachable without scrolling past the whole workouts list.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Each exercise with counted work MUST have a screen showing its charts, its records from spec 005, and its workouts. Progress MUST list these exercises, each with its workout count and latest date, and open the screen from there (D1).
- **FR-002**: Charts and the workouts list MUST combine every finished workout containing the exercise, whatever routine it came from, by exercise identity, and MUST keep separate series per measure.
- **FR-003**: Only completed working, drop, and failure sets MUST count. Warm-ups and incomplete sets MUST never affect a chart or list value (ADR 0005, ADR 0007).
- **FR-004**: Weight × reps exercises MUST offer four charts, chosen from a menu with their full names, one shown at a time (D3, D4). Each chart covers the whole history (D5) and has at most one value per workout: the best estimated 1RM, heaviest weight, best set volume (weight × reps of one set), or session volume (the sum over counted sets).
- **FR-005**: Estimated 1RM MUST follow ADR 0007: Epley for 1–12 reps, a single equal to its weight, and none above 12 reps. A workout without an estimate MUST be left out of that chart, never shown as zero, and the formula MUST be named on the screen.
- **FR-006**: Other measures MUST keep today's charts: best set and added load (bodyweight reps); best set and total reps (reps); longest time (duration); longest distance (distance); longest distance and its time (distance and time).
- **FR-007**: Chart values MUST come from the same shared rules as records, defined once in the shared core. With no active workout, the highest point of a chart MUST equal the matching record.
- **FR-008**: Charts and workouts MUST be computed on demand from stored sets and never stored (ADR 0007), so edits, deletions, merges, restores, and future imports are reflected with no extra step.
- **FR-009**: The workouts list MUST show, newest first, each workout's date, name, counted sets in their entered units, and the selected chart's value or a plain statement that it has none. Each row MUST open that workout.
- **FR-010**: Weight-based chart values, axes, and descriptions MUST use the unit setting; distances MUST use the exercise's distance unit, as today. Changing the setting MUST NOT change stored data.
- **FR-011**: Every chart MUST have a spoken description naming the metric, unit, number of workouts with a value, date range, latest value, and highest value, and MUST expose each point's date and value.
- **FR-012**: Descriptions and copy MUST state recorded facts only: no judgment of improvement or decline, predictions, streaks, scores, or comparison with other people (ADR 0007).
- **FR-013**: The screen MUST use accessible native controls, support Dynamic Type including accessibility sizes, work in light and dark, and never rely on color alone (N-08).
- **FR-014**: The screen MUST be reachable from Progress and from the exercise's name in a finished workout's History detail (D2), and going back MUST return to where the lifter came from.
- **FR-015**: The feature MUST work fully offline and add no network access, telemetry, or notifications (N-01, N-03).

### Key Entities

- **Exercise series**: one exercise as performed with one measure, across every routine and finished workout. Derived, not stored.
- **Chart value**: a series' value for one metric in one workout, or none. Derived, not stored.
- **Workout entry**: a finished workout with counted sets of the exercise: date, name, sets as entered, and its chart values.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For a table of at least 12 synthetic workouts across at least two routines and an empty-started workout, including warm-ups, incomplete sets, 12- and 13-rep sets, drop and failure sets, kg and lb, and each measure, 100% of chart values match hand-computed values.
- **SC-002**: With no active workout, 100% of tested charts with a matching record type peak at exactly that record's value.
- **SC-003**: After a history edit, deletion, merge, or restore, 100% of tested chart values match a recomputation from scratch.
- **SC-004**: With a synthetic history of 1,000 workouts, an exercise's screen appears within 1 second, switching charts has no perceptible delay, and completing a set in a workout stays as fast as before.
- **SC-005**: From the Progress tab, a lifter reaches any exercise's estimated 1RM chart in at most two taps after finding its name.
- **SC-006**: 100% of tested charts have a spoken description whose figures match the displayed values under both kg and lb, and the accessibility audit of the new screens passes at default and largest text sizes.

## Assumptions

- "Best set" in the issue means best set volume, ADR 0007's name for it. Heaviest weight is charted today and stays (D3).
- Estimated 1RM is the chart shown first for weight × reps exercises.
- Values without an exact entered equivalent, such as an estimated 1RM, display with one decimal at most, as in spec 005.
- Chart axes start at zero, as today, so small changes aren't exaggerated. Lines join workouts that have a value; session and rep totals use bars.
- The screen's order is chart, records, then workouts. Exercises in Progress are sorted by name, as in today's picker.
- Progress keeps its totals of workouts and completed sets.
- Records keep spec 005's content and entered units; this feature may move them but not change their rules.
- Any added automated interface checks fit the current Apple CI limit; its time budget is tracked in #126 and #130.
- iPhone only for the Alpha. The macOS review app (#109) will reuse the same shared calculations.

## Traceability *(mandatory)*

- **Release requirements**: R-20 (primary). Related: R-03 (basic Progress, which this extends), R-10 (entered units read back), R-16 (edits update charts), R-19 (records and e1RM), R-23 (imports), N-01, N-03, N-05 (rules in the shared core, checked from both languages), N-08.
- **Issue**: #30. Depends on #29 (done, merged in #140). Needs a spec because it changes the interface between the shared core and the app, extends a user journey, and has open visual decisions.
- **Related ADRs**: [ADR 0007](../../docs/adr/0007-derived-metrics-and-records.md) (metrics, set inclusion, honest presentation), [ADR 0004](../../docs/adr/0004-exercise-catalog-and-identity.md) (exercise identity), [ADR 0005](../../docs/adr/0005-set-model-and-measures.md) (set kinds, measures, units), [ADR 0014](../../docs/adr/0014-brand-blue-interaction-tint.md) (chart mark color).

## Current behavior and evidence *(mandatory)*

Read from the code at `d26fcbb`; nothing was run for this spec.

| Surface | Current behavior | Source |
| --- | --- | --- |
| Progress | One page: totals, an exercise picker, a segmented measure picker, one chart, a date and value row per workout, then records. There is no per-exercise screen. | [`ProgressViewPage`](../../apple/Rook/HistoryProgress.swift) |
| Combining routines | Already works: series key on exercise ID and measure across finished workouts, and count both rows after a merge. | [`ProgressViewPage.points`](../../apple/Rook/HistoryProgress.swift) |
| Charted metrics | Weight × reps charts top weight and total reps. There is no e1RM, set volume, or per-exercise session volume chart. Values are computed in Swift, apart from the record rules. | [`ProgressMetric`](../../apple/Rook/HistoryProgress.swift) |
| Zero loads | Top weight includes zero-weight sets; records require a positive weight. The two can disagree. | `ProgressMetric.value`, [`records.rs`](../../crates/rook-core/src/records.rs) |
| Per-workout rows | Date and value only. They don't name the workout, list sets, or open it. | [`ProgressViewPage`](../../apple/Rook/HistoryProgress.swift) |
| Chart accessibility | The chart's label is the metric name and "per workout"; there is no summary of figures or custom point text. What VoiceOver reads for individual points is unverified. | [`ProgressViewPage`](../../apple/Rook/HistoryProgress.swift) |
| Units | Chart values and axis use the unit setting, or the exercise's distance unit. | `ProgressViewPage.shown`, `axisLabel` |
| Records | Derived in the shared core with every snapshot, including the active workout. Session volume is summed per workout there, but only the best is exposed. | [`RecordBook::build`](../../crates/rook-core/src/records.rs), [`Snapshot.records`](../../crates/rook-ffi/src/lib.rs) |
| Records list | Shown in Progress under the chosen exercise; rows open the workout. | [`RecordsSection`](../../apple/Rook/Records.swift) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. Every value is derived from stored sets, so there is no schema or archive change.
- **Encryption, keys, and secrets**: Unchanged. Values are computed in memory from the open encrypted store.
- **Interruption and recovery**: Unchanged. The feature writes nothing; after a relaunch or restore, values are computed again from stored sets.
- **Privacy**: History and charts stay on the device and out of logs, notifications, and Live Activities. Tests and mockups use synthetic workouts only.

## Out of scope

- Charts inside the active workout (deferred in `PRODUCT.md`).
- Goals, predictions, trend lines, coaching, and comparisons between exercises or with other people.
- Volume by muscle group, or charts across several exercises.
- Exporting or sharing charts.
- Pace, best efforts, and other endurance metrics (ADR 0010, 2.0).
- New record types or changes to spec 005's rules.
- The macOS app (#109), Apple Watch, and widgets.
- The full accessibility audit (#60) and CI time budget work (#126, #130).

## Decisions

The mockups named below are local, illustrative browser renderings in `.impeccable/mocks/decision/` (not in Git), made on 2026-12-24 from one synthetic history.

### D1: Where an exercise's progress lives (visual)

- **Options**: A: keep one Progress page with an exercise picker and add the charts and workouts there. Smallest change, but the totals and picker stay above every exercise and nothing else can link to it. B: Progress lists the exercises with their workout count and latest date, and each opens its own page. One more screen, but the page is only about that exercise and other screens can link to it.
- **Mockup**: `charts-layout.png` (A; B's list and page).
- **Recommendation**: B. It is the exercise detail screen the issue describes.
- **Status**: Resolved 2026-12-24 by the maintainer: **B**, Progress lists the exercises, and each opens its own page, as in the mockup.

### D2: Where the exercise page opens from

- **Options**: A: Progress only. B: Progress, and the exercise's name in a finished workout's History detail. C: B, and the exercise menu in the active workout.
- **Recommendation**: B. "How has this been going?" comes up while reading a past workout. C adds another item to a busy logging menu and can wait for evidence that it's needed. B and C need D1 = B.
- **Status**: Resolved 2026-12-24 by the maintainer: **B**, from Progress and from the exercise's name in a finished workout's History detail.

### D3: Charts for weight × reps exercises

- **Options**: A: the issue's three: estimated 1RM, best set volume, session volume. This drops today's top weight and total reps charts. B: four, matching the record names: estimated 1RM, heaviest weight, best set volume, session volume. This drops only total reps. C: B plus total reps.
- **Recommendation**: B. Each chart then matches a record in the list beside it. Total reps says little for weighted work, because it rises when the weight drops; session volume covers it.
- **Status**: Resolved 2026-12-24 by the maintainer: **B**, four charts: estimated 1RM, heaviest weight, best set volume, and session volume. The total reps chart is dropped for weight × reps.

### D4: How several charts are shown (visual)

- **Options**: A: one chart with a segmented control. One tap to switch, but four segments need shortened names that differ from the record names, and segments don't grow with text size. B: one chart with a Chart menu. Full names at every text size, at two taps to switch. C: all charts stacked. Nothing to switch, but the charts are smaller, and records and workouts start below four of them.
- **Mockups**: `charts-a.png`, `charts-b.png`, `charts-c.png` (light, dark, accessibility XXXL).
- **Recommendation**: B. It keeps the names consistent with records and works at the largest text sizes.
- **Status**: Resolved 2026-12-24 by the maintainer: **B**, one chart with a Chart menu using the full names, as in the mockup.

### D5: Time range

- **Options**: A: always chart the whole history. B: a range control (3 months, 1 year, all). C: a fixed recent window that scrolls back.
- **Recommendation**: A for this feature. The issue doesn't ask for ranges, and A never hides data. Reconsider once Strong import (#33) brings in years of workouts.
- **Status**: Resolved 2026-12-24 by the maintainer: **A**, always the whole history. Ranges can be reconsidered after #33.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-24 | Spec decisions | Maintainer chose the recommended options: D1 = B, D2 = B, D3 = B, D4 = B, D5 = A. |
| 2026-12-24 | Spec | Maintainer accepted this spec. Planning and implementation are not yet authorized. |
