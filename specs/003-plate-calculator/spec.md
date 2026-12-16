# Feature Specification: Plate calculator with bar and plate inventory

**Feature Branch**: Not used (Spec Kit's Git extension is not installed; see `AGENTS.md`)

**Created**: 2026-12-15

**Status**: Accepted 2026-12-15. Planning and implementation are not yet authorized.

**Input**: User description: "#27": issue "Plate calculator with bar and plate inventory" (release requirement R-17). Loading the bar quickly matters more than arithmetic between sets. Configurable bars and plate inventory in kg and lb; show plates per side for any target weight from the set row, flagging unreachable loads. Acceptance: greedy-with-inventory algorithm in Rust with tests; kg and lb inventories; opens from a set row in one tap.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See what to load for this set (Priority: P1)

Between sets, the lifter has a target weight in a set row (typed, autofilled from previous performance, or from the routine). With one tap from that row they see which plates go on each side of the bar, heaviest first, and the bar the calculation assumes. They load the bar without doing arithmetic.

**Why this priority**: This is the whole point of R-17. It works with sensible default inventories before the lifter configures anything, so it delivers value alone.

**Independent Test**: With default inventories, put 100 kg in a barbell set row, open the calculator with one tap, and confirm it shows a 20 kg bar and 25 + 15 kg per side (40 kg per side); repeat with 225 lb and confirm a 45 lb bar and 45 + 45 lb per side.

**Acceptance Scenarios**:

1. **Given** a set row showing 100 kg and the default kg inventory, **When** the lifter opens the calculator from the row, **Then** it shows a 20 kg bar, 25 and 15 kg per side, and a loaded total of 100 kg.
2. **Given** a set row showing 225 lb entered in lb while the unit setting is kg, **When** the lifter opens the calculator, **Then** it calculates in lb with the lb inventory, because the set's entered unit wins (ADR 0005).
3. **Given** a set row whose weight equals the bar, **When** the lifter opens the calculator, **Then** it says the bar alone makes the weight and lists no plates.
4. **Given** a set row with no weight entered yet, **When** the lifter opens the calculator, **Then** it asks for a target weight instead of showing a loading, and entering one shows the plates.
5. **Given** the calculator is open, **When** the lifter dismisses it, **Then** the set is unchanged: not completed, and its values as before.
6. **Given** an eligible row with 100 kg, **When** the workout is shown, **Then** the row shows its per-side summary without any tap (D5).

---

### User Story 2 - Know when a load can't be made (Priority: P1)

The lifter asks for a weight their bar and plates can't make exactly: 101 kg with no plate smaller than 1.25 kg, a load heavier than all their plates, or a weight below the bar. The calculator says so plainly and shows the nearest loads it can make below and above, so the lifter can pick one.

**Why this priority**: A wrong loading shown as correct is worse than none. Flagging unreachable loads is in the issue's proposed change, and R-18 warm-up rounding depends on the same answer.

**Independent Test**: With the default kg inventory, ask for 101 kg, 20.5 kg, 10 kg, and a load above the inventory's maximum; each is flagged as unreachable with the nearest reachable alternatives, or with the reason when there is none.

**Acceptance Scenarios**:

1. **Given** the default kg inventory, **When** the target is 101 kg, **Then** the calculator flags that 101 kg can't be made and offers 100 kg and 102.5 kg, each with its plates per side.
2. **Given** a 20 kg bar, **When** the target is 10 kg, **Then** the calculator says the target is lighter than the bar and offers the bar alone (20 kg) as the nearest load.
3. **Given** an inventory whose heaviest total is 180 kg, **When** the target is 200 kg, **Then** the calculator says it exceeds the available plates and offers 180 kg as the nearest load.
4. **Given** an odd count of a plate (for example three 20 kg plates), **When** the loading needs them, **Then** only pairs are used, so both sides always match.
5. **Given** 101 kg is flagged, **When** the lifter chooses "Use this weight" on 102.5 kg, **Then** the set's weight becomes 102.5 kg in its entered unit, and the set is not completed (D4).

---

### User Story 3 - Set up my own bars and plates (Priority: P2)

The lifter's gym, or home rack, isn't standard: a 15 kg women's bar, a 35 lb bar, no 25 kg plates, two pairs of 1.25 kg change plates, or fractional 0.5 kg plates. They edit their kg and lb inventories, add bars, and choose which bar an exercise uses, and the calculator uses that from then on.

**Why this priority**: Defaults cover common commercial gyms, so the calculator is useful without this; but R-17 requires configurable inventories in both kg and lb, and wrong inventories give wrong answers.

**Independent Test**: Remove 25 kg plates from the kg inventory, add a 15 kg bar, and select it for an exercise; open the calculator for 75 kg on that exercise and confirm it uses the 15 kg bar and no 25 kg plates; relaunch and confirm the inventory persisted.

**Acceptance Scenarios**:

1. **Given** the kg inventory, **When** the lifter changes how many of a plate they own, adds a new plate weight, or removes one, **Then** the change persists across relaunch and the next calculation uses it.
2. **Given** the lifter adds a 15 kg bar, **When** they choose it for front squat in the calculator, **Then** front squat uses 15 kg from then on, including after relaunch, and other exercises keep their bar (D2).
3. **Given** an inventory edit with an invalid value (zero or negative weight, a non-whole count, a duplicate plate weight, or a value outside the limits), **When** the lifter tries to save, **Then** saving is refused with an explanation and the previous inventory remains.
4. **Given** the lifter changes the kg inventory, **When** they open the calculator for a set entered in lb, **Then** the lb inventory is used and is unaffected.
5. **Given** a customized inventory, **When** the lifter makes a backup and restores it on a replacement device, **Then** the bars, plates, and bar choices come back with it.

---

### Edge Cases

- **Target below the bar, equal to the bar, or zero**: below is unreachable with the bar offered as nearest; equal shows the bar alone; zero or empty asks for a target.
- **Fractional and sub-increment targets**: values are compared at the precision of the entered unit, so 102.5 kg and 0.5 kg plates add up exactly, with no drift from conversions between kg and lb.
- **Odd plate counts**: only pairs are usable; a single leftover plate is ignored for loading.
- **Empty inventory**: only the bar is reachable; the calculator says no plates are configured and links to the inventory.
- **No bar configured for a unit**: not allowed; each unit always keeps at least one bar.
- **Multiple valid loadings**: the calculator shows one, deterministically (heaviest plates first, then fewest plates), so the same target always shows the same plates.
- **Greedy misses an exact loading**: for example per-side 20 kg with one pair of 15 kg and two pairs of 10 kg; heaviest-first takes 15 and then can't make 5, but the calculator finds and shows 10 + 10 (D3).
- **Set entered in lb, unit setting kg (or the reverse)**: the set's entered unit decides the inventory and bar.
- **Signed or optional load measures** (weighted or assisted bodyweight), exercises with no equipment set, and **dumbbell, machine, cable, kettlebell, band** exercises: no calculator (D1).
- **Large text**: the calculator and inventory screens remain usable at accessibility text sizes, and plate lists read sensibly to VoiceOver (for example "Per side: 25 kilograms, 15 kilograms").
- **History editor**: the history editor's set rows (spec 002) don't offer the calculator; it serves loading a bar, not correcting history.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Eligible set rows in the active workout are weight × reps rows of exercises whose equipment is barbell or Smith machine (D1). Each eligible row with a weight MUST show a compact per-side plate summary (or an unreachable flag) under the row without any tap, and tapping it MUST open the full calculator (D5). Rows without a weight MUST still offer the calculator in one tap.
- **FR-002**: The calculator MUST use the set's current weight as the target, in the set's entered unit, and MUST let the lifter change the target inside the calculator without changing the set.
- **FR-003**: For a reachable target, the calculator MUST show the bar used, the plates per side in descending weight, and the loaded total; both sides MUST be identical.
- **FR-004**: The calculation MUST be deterministic: the same target, bar, and inventory always give the same plates. It MUST use heaviest-first selection limited by the inventory and, when that fails, search for any exact loading, preferring heavier plates and then fewer plates; a target is reported unreachable only when no exact loading exists (D3).
- **FR-005**: The calculation MUST never use more plates of a weight than the inventory has, and MUST use plates only in pairs.
- **FR-006**: For an unreachable target, the calculator MUST say so, state why (below the bar, beyond the available plates, or not a multiple the plates can make), and show the nearest reachable load below and above when they exist, each with its plates.
- **FR-007**: The calculator MUST NOT mark a set completed, change its kind, or change its values unless the lifter explicitly applies a weight. Each shown loading (requested or nearest) MUST offer a "Use this weight" action that sets the set's weight in its entered unit through the normal set edit, without completing it (D4).
- **FR-008**: The lifter MUST be able to keep a kg inventory and an lb inventory independently: plate weights and the count owned of each, and one or more named bars with their weights.
- **FR-009**: Each unit MUST have a default bar and a default inventory available before any configuration: a 20 kg bar with 25, 20, 15, 10, 5, 2.5, and 1.25 kg plates; a 45 lb bar with 45, 35, 25, 10, 5, and 2.5 lb plates; with counts large enough to reach common loads (see Assumptions).
- **FR-010**: Each unit MUST hold one or more named bars, one of them the default. The bar used for an exercise MUST be the bar last chosen for that exercise in that unit, otherwise the unit's default (D2). The calculator MUST show which bar it assumed and let the lifter switch; switching MUST be remembered for that exercise. Removing a bar MUST make exercises that used it fall back to the default.
- **FR-011**: Inventory and bar edits MUST be validated by shared rules (not in the view): positive weights within limits, whole non-negative counts within limits, no duplicate plate weights within a unit, at least one bar per unit, and bar names within the length limit. Invalid edits MUST be refused with an explanation and change nothing.
- **FR-012**: Inventory, bars, and bar choices MUST persist across relaunch, be included in encrypted backups, and restore with them; stores and backups from before this feature MUST open and restore with the default inventories.
- **FR-013**: The calculation MUST be exact for values the lifter can enter: no rounding drift for kg or lb plates, including 0.25, 0.5, 1.25, and 2.5 increments.
- **FR-014**: The calculation MUST be available to the warm-up generator (#28, R-18) for rounding, so both features agree on what is reachable.
- **FR-015**: The calculator and inventory screens MUST use native accessible controls, support Dynamic Type including accessibility sizes, and give VoiceOver a spoken summary of the loading or the unreachable flag (N-08).
- **FR-016**: The calculator MUST work fully offline with the phone's existing data and MUST NOT add network access, telemetry, or notifications.

### Key Entities

- **Plate inventory**: for one unit (kg or lb), the plate weights the lifter owns and how many of each. Plates are used in pairs.
- **Bar**: a named bar with its weight, belonging to one unit (for example "Olympic bar", 20 kg; "Technique bar", 15 kg). Each unit has a default bar.
- **Bar choice** (D2): which bar an exercise uses for calculations, when it differs from the unit's default.
- **Loading**: the result for a target: the bar, plates per side, and loaded total; or an unreachable flag with its reason and the nearest reachable loadings below and above.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From an eligible set row with a weight, the lifter sees the plates per side with zero taps, and the full calculator after one.
- **SC-002**: For a fixture table of at least 50 targets across default and customized kg and lb inventories, including fractional plates and odd counts, 100% of results match the expected loading or unreachable flag.
- **SC-003**: 100% of unreachable targets in that table are flagged, and none is shown as a valid loading; when a nearest load exists below or above, it is offered.
- **SC-004**: A lifter can change one plate count and choose a different bar for an exercise in under 1 minute.
- **SC-005**: 0 sets are completed or changed by opening and dismissing the calculator.
- **SC-006**: Customized inventories survive relaunch and backup → restore on a replacement device in 100% of tested cases; older stores and backups open with the defaults.

## Assumptions

- Default counts: for each default plate weight, enough pairs that standard loads up to at least 300 kg or 660 lb are reachable at the smallest default increment (2.5 kg or 5 lb total). Exact counts are set in the plan.
- Counts are entered as the number of plates owned (not pairs); an odd count leaves one plate unused.
- Collars and clips are treated as weightless; competition collars (2.5 kg each) can be modelled by the lifter as part of a bar's weight.
- kg and lb inventories are never mixed in one calculation; a gym with kg plates and lb bars is out of scope.
- Calculations use the set's entered unit; the unit setting only decides the unit for a new target typed into an empty set, consistent with set rows today.
- The calculator is offered in the active workout. Routine editing and the history editor don't need it for this release.
- The inventory is edited from Settings. Placement inside Settings follows the existing Settings structure.
- The calculator is iPhone-only for the Alpha; the macOS app (1.0) and Apple Watch are out of scope.
- No inventory, bar, or weight content appears in notifications, Live Activities, or logs.

## Traceability *(mandatory)*

- **Release requirements**: R-17 (primary). Related: R-18 (warm-up rounding uses the plate inventory; FR-014), R-10 (entered units display back exactly as entered), R-02 (kg and lb), N-01 (offline), N-04 (versioned, data-preserving change), N-05 (rules live in Rust and are checked from Swift), N-08 (accessible native controls).
- **Issue**: #27 (no dependencies). #28 depends on this feature's inventory.
- **Related ADRs**: [ADR 0005](../../docs/adr/0005-set-model-and-measures.md) (canonical storage plus the entered unit), [ADR 0006](../../docs/adr/0006-data-interchange-formats.md) (archive versioning), [ADR 0009](../../docs/adr/0009-on-device-training-rules.md) (training rules computed on device). D3 refines R-17's algorithm wording within the same scope; the maintainer approved the updated wording on 2026-12-15, so no ADR is needed.

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Plate calculation | None. No plate, bar, or inventory concept exists in Rust, Swift, or the archive. | Searched `crates/` and `apple/` for "plate" |
| Settings | One JSON settings record: weight unit, rest alerts, effort scale, rest auto-start, Live Activity, Lock Screen detail, and per-exercise rest defaults. Optional fields use serde defaults, so older records read. | [`Settings`](../../crates/rook-core/src/lib.rs) (line 58) |
| Settings screen | A "Weight unit" picker and other preferences in Settings. | [`SettingsView`](../../apple/Rook/BackupsSettings.swift) (line 23) |
| Weight units | kg and lb; 1 lb = 0.45359237 kg; sets store canonical kg plus the entered unit, and display back as entered. | [`WeightUnit`, `KG_PER_POUND`](../../crates/rook-core/src/lib.rs) (lines 22, 35); ADR 0005 |
| Exercise equipment | Catalog exercises may carry one equipment value: barbell, dumbbell, kettlebell, machine, cable, Smith machine, bodyweight, band, other; custom exercises may have none. | [`Equipment`](../../crates/rook-core/src/lib.rs) (line 237) |
| Set row | One row per set: a set-kind menu (kind, effort, note, move) on the set marker, the previous value, measure-specific fields, and a complete button. The entered unit is shown as a suffix when it differs from the setting. Space is tight; no free slot for another control at default width. | [`SetRow`](../../apple/Rook/WorkoutView.swift) (lines 444–620) |
| Per-exercise preferences | Rest defaults are remembered per exercise ID in settings, a precedent for a per-exercise bar choice. | `rest_defaults` in [`Settings`](../../crates/rook-core/src/lib.rs) (line 75) |
| Versions | Store schema 9; archive version 8. | [`SCHEMA_VERSION`](../../crates/rook-db/src/lib.rs) (line 29), [`ARCHIVE_VERSION`](../../crates/rook-core/src/lib.rs) (line 23) |
| Warm-up generator | Not implemented (#28); needs the reachable-load answer for rounding. | Release contract R-18 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Settings gain the kg and lb inventories, bars, and bar choices. Absent values read as the defaults, so older stores and backups need no data rewrite; whether this needs a schema or archive version increment is decided in the plan under N-04 and ADR 0006, including what an older build does with a newer backup. No workout or routine data changes.
- **Encryption, keys, and secrets**: The inventory lives in the existing encrypted store and in encrypted backups like other settings. No keys or secrets involved.
- **Interruption and recovery**: Each inventory save is all-or-nothing; an interrupted save leaves the previous inventory. The calculator itself writes nothing, except that "Use this weight" (D4) and a remembered bar choice (D2) save through the existing set-edit and settings paths, which are already all-or-nothing and persist across termination.
- **Privacy**: Inventory contents are equipment, not workout data, but still stay on-device and out of logs, notifications, and Live Activities. A plaintext archive export (#32) would include them along with other settings.

## Out of scope

- Dumbbell, kettlebell, machine-stack, cable, and band loading.
- Mixed-unit setups (kg plates on an lb bar) and conversion between inventories.
- Collar weights as a separate concept, bumper versus iron plates, plate colors, and plate thickness or sleeve-length limits.
- Asymmetric or single-side loading (landmine, single-sided machines).
- Showing plates in History, routine editing, or the history editor.
- Generating warm-up sets (#28) and any progression suggestions (ADR 0009 rules beyond this calculation).
- Apple Watch, macOS, widgets, and Shortcuts.

## Decisions

### D1: Which set rows offer the calculator

- **Options**: A: weight × reps rows of exercises whose equipment is barbell or Smith machine. B: every weight × reps row, whatever the equipment. C: A, plus custom exercises with no equipment set, plus a per-exercise "uses a bar" switch.
- **Recommendation**: A for catalog exercises plus custom exercises with no equipment (part of C without the switch). Barbell and Smith machine are the loads plates serve; offering it on dumbbell or cable rows adds noise; custom exercises usually lack equipment, and hiding the calculator there would surprise the lifter. Signed and optional load measures (weighted dips) stay out for the Alpha.
- **Status**: Resolved 2026-12-15 by the maintainer: **A**, weight × reps rows of exercises whose equipment is barbell or Smith machine. Custom exercises qualify by setting their equipment in the exercise editor; exercises with no equipment don't offer the calculator.

### D2: How the bar is chosen

- **Options**: A: one bar per unit, no choice. B: several named bars per unit; one is the default and the calculator can switch for one calculation. C: B, plus the chosen bar is remembered per exercise (like rest defaults).
- **Recommendation**: C. Squat and bench on a 20 kg bar, technique work on a 15 kg bar, and a Smith machine with its own effective weight are common; remembering per exercise keeps the one-tap promise and gives the warm-up generator (#28) the right bar without asking.
- **Status**: Resolved 2026-12-15 by the maintainer: **C**, several named bars per unit with the choice remembered per exercise.

### D3: Algorithm when heaviest-first fails but a loading exists

- **Options**: A: pure greedy with inventory, as R-17 is worded: heaviest plate first, limited by count; report unreachable if that fails. B: heaviest-first with backtracking: return the greedy result whenever greedy succeeds, otherwise search for any exact loading (preferring heavier plates, then fewer plates); report unreachable only when none exists.
- **Recommendation**: B. It gives the same answer as greedy for standard inventories, so R-17's tests still hold, and never tells the lifter a load is impossible when their plates can make it (for example 10 + 10 when a single pair of 15s is tempting). Inventories are small, so the search is instant. Choosing B means updating R-17's wording to "greedy-with-inventory, with backtracking when greedy fails", which needs maintainer approval under ADR 0003.
- **Status**: Resolved 2026-12-15 by the maintainer: **B**, heaviest-first with backtracking. The maintainer approved the matching R-17 wording in `docs/release-alpha.md`.

### D4: Applying a nearest reachable load to the set

- **Options**: A: read-only: the calculator only shows loadings; the lifter types any change. B: each loading (requested or nearest) has an explicit "Use this weight" action that sets the set's weight in its entered unit, without completing the set.
- **Recommendation**: B. Choosing 102.5 kg after seeing 101 kg is unreachable is the natural next step, and a separate typed edit between sets is the arithmetic the feature removes. It uses the existing set-edit path, so it persists like any typed value and never completes the set (FR-007).
- **Status**: Resolved 2026-12-15 by the maintainer: **B**, an explicit "Use this weight" action that never completes the set.

### D5: Where the one-tap entry lives in the set row

- **Options**: A: a "Plates" item in the set-marker menu (two taps: menu, then item; fails "one tap"). B: a plates button in the keyboard toolbar while the weight field is focused (one tap after focusing). C: a compact per-side summary line under eligible rows (for example "20 + 10 + 2.5 / side"), visible without tapping; tapping it opens the full calculator. D: a small plates icon beside the weight field.
- **Recommendation**: C, subject to mockups. It shows the answer with zero taps for the common case, opens the calculator in one, and needs no new column in an already tight row; B is a good secondary entry while typing. Per the maintainer's preference, decide from rendered mockups of each option in light, dark, and accessibility sizes before accepting this spec.
- **Status**: Resolved 2026-12-15 by the maintainer: **C**, a per-side summary line under eligible rows that opens the calculator in one tap. On 2026-12-15 the maintainer chose visual treatment **B, drawn sleeve**, from rendered mockups (light, dark, accessibility XXXL) over a text line, plate chips, and a line shown only where the load changes: a small side view of the sleeve with plates sized by weight, followed by the plate numerals; the line is in the interaction tint on upcoming sets and secondary on completed ones, and an unreachable load shows a warning line with the nearest loads.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-15 | Spec decisions | Maintainer chose D1 = A, D2 = C, D3 = B, D4 = B, D5 = C. |
| 2026-12-15 | Spec | Maintainer accepted this spec. Planning and implementation are not yet authorized. |
| 2026-12-15 | D5 visual treatment | Maintainer chose mockup B (drawn sleeve) for the row summary. |
| 2026-12-15 | Calculator sheet mockup | Maintainer approved the calculator sheet mockup: target and bar picker, drawn sleeve with per-side and loaded totals, unreachable flag with nearest loads and "Use this weight", bar menu, and the kg/lb plates-and-bars settings. |
