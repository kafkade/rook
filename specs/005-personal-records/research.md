# Research: Estimated 1RM and personal records

Decisions for [plan.md](plan.md), from the accepted [spec](spec.md) (D1 = C, D2 = B, D3 = B, D4 = A, D5 = C with treatment A) and the code on `main` at `0dcb021`. Each entry gives the decision, the rationale, and the alternatives considered.

## R1: Where records are computed

- **Decision**: A new platform-free module `crates/rook-core/src/records.rs` computes a `RecordBook` from the archive's workouts in one chronological pass. `rook-ffi` builds it alongside every snapshot. The book holds each set's record types (the markers) and each exercise and measure's current records (the list). Nothing is stored (FR-001).
- **Rationale**:
  - ADR 0007 puts derived metrics in `rook-core`, computed on demand; N-05 keeps rules out of Swift.
  - The snapshot is already rebuilt after every change, from the same archive, so markers and lists can't drift from the stored sets after an edit, deletion, merge, restore, or import (FR-012).
  - One pass over all sets is linear. A few thousand sets cost well under a millisecond in release builds (R9).
- **Alternatives**:
  - An engine query per exercise for the list, like `merge_preview`: it needs a second code path and epoch handling for one screen.
  - Computing in Swift: duplicates rules across languages, which is forbidden.
  - Persisting records: against ADR 0007.

## R2: What counts, and in what order

- **Decision**:
  - **What counts:** a set counts when `counts_as_work()` is true (completed and not a warm-up; generated warm-ups are warm-ups) and its row's performed measure is the series' measure. A series is the pair (exercise ID, measure).
  - **Finished workouts** are ordered by `started_ms`, then workout ID. Within a workout, by row position, then set position. A merge can leave two rows of one exercise in a workout; both count, in row order.
  - **Active workout:** its counted sets come after every finished workout, in the same row and set order.
- **Rationale**:
  - The counting rule is FR-002 and ADR 0007. Splitting by measure matches FR-006 and how Progress already splits series.
  - The order is FR-007. Sets carry no completion time, so position is the only stable order within a workout.
  - Treating the active workout as latest is what "when it happens" means (FR-008), even if an edited finished workout now starts later.
- **Alternatives**:
  - Completion order (no timestamp exists).
  - Interleaving the active workout by its start time: a corrected older workout could then appear "after" the one being logged.

## R3: Record types per measure (D1 = C, D2 = B)

- **Decision**:

  | Measure | Record types | Set value |
  | --- | --- | --- |
  | Weight × reps | heaviest weight; estimated 1RM; best set volume; most reps at a weight; best session volume (list only) | weight > 0; Epley for 1–12 reps; weight × reps > 0; see below; sum of the workout's counted weight × reps |
  | Bodyweight reps | most reps; heaviest added load | reps; weight > 0 (assisted, negative, never) |
  | Reps only | most reps | reps |
  | Duration | longest time | seconds |
  | Distance, distance × duration | longest distance | metres |

- **Most reps at a weight** (D2 = B): a weight × reps set with weight > 0 is a rep record when no earlier counted set in the series had weight ≥ its weight *and* reps ≥ its reps. The list shows the Pareto frontier: for each weight, the most reps at that weight, keeping only weights no heavier weight matches or beats on reps, heaviest first, each held by its earliest set.
- **Markers**: a set's marker names every type it sets, except that "most reps at a weight" is left off when the same set also sets heaviest weight. A first lift at a new top weight is trivially a rep record, and naming both says the same thing twice. Best session volume belongs to a workout, not a set, so it appears only in the list (FR-010) and never as a marker.
- **Rationale**: This follows ADR 0007's types and D1 = C's per-measure records, values compare on canonical units (kg, metres, seconds), and the marker stays one honest line (D5 treatment A).
- **Alternatives**:
  - Marking session volume on the workout's last set (misleading).
  - Showing a rep record together with heaviest weight (redundant).

## R4: Estimated 1RM

- **Decision**: `e1rm(weight_kg, reps) = weight_kg × (1 + reps / 30)` for 1–12 reps; a single equals its weight; reps above 12 or a weight ≤ 0 give none. Comparisons use the exact `f64` value, and ties (exact equality) keep the earlier set. The display rounds to one decimal in the record set's entered unit (`display_load` then one decimal), as in the approved mockup (169.2 kg).
- **Rationale**: FR-003 and ADR 0007. One decimal is what a lifter reads, while comparisons stay exact.
- **Alternatives**: Two-decimal display (169.17, false precision); rounding before comparing (would create artificial ties).

## R5: The first session (D3 = B) and history markers (D4 = A)

- **Decision**:
  - **First session:** the first workout, in R2 order, containing a counted set of a series is its baseline. Its sets update the bests but get no markers. Every later set that beats the bests so far gets a marker, in a finished workout (History, D4) or the active one (FR-008).
  - **Fixed in place:** markers are computed in order once per snapshot, so a historical marker stays even after a later workout beats it, and moves only when an earlier set is corrected.
  - **First set ever:** if the active workout is the series' first-ever session, it is the baseline, and its sets show no markers (D3).
- **Rationale**: This is a direct statement of D3 and D4, and one ordered pass gives both.
- **Alternatives**: none; D3 and D4 fixed these.

## R6: Ties and the list's "held by"

- **Decision**: A value must be strictly greater to set a record. The list's holder is the earliest set, or workout for session volume, that reached the current best. Equal later sets don't take it.
- **Rationale**: Spec edge cases and FR-007.
- **Alternatives**: the latest equal set holds (contradicts "the earlier set keeps the record").

## R7: Units in the list and markers

- **Decision**:
  - **Load-type values** (heaviest weight, e1RM, set volume, rep-record weights) display in the record set's entered unit (`weight_unit`, else the settings unit), as rows already read back (R-10, FR-011).
  - **Best session volume** displays in the settings unit, like working volume in History.
  - **Distance** displays in the record set's entered distance unit.
  - **Time** uses `MeasureText.time`.

  Rust returns canonical values plus the holder set's entered units, and Swift formats them as it does today.
- **Rationale**: A record entered as 225 lb reads 225 lb, never 102.06 kg. Comparison stays on canonical values.
- **Alternatives**: always the settings unit (rewrites what the lifter entered).

## R8: How Swift shows it (D5 = C, treatment A)

- **Decision**:
  - **Record line** (new, `apple/Rook/Records.swift`): a summit shape (drawn like the plate sleeve and sized with `@ScaledMetric`), **Record**, and the record type names in `RookColor.secondary`, one line wrapping at large sizes. It isn't tappable, so it never uses the tint.
  - **Where it shows:**
    - under the plate line in `SetRow`, at both layouts, for completed sets with records;
    - on History detail set rows (D4).
  - **VoiceOver:** "Record: heaviest weight, estimated 1RM" (FR-008, FR-015).
  - **Progress:** a **Records** section after the existing chart and its rows, for the chosen series. It has a "Most reps at a weight" section and footers naming Epley and the counting rule, per `records-list.png`. Each row opens that workout's History detail.
- **Rationale**: This follows the chosen mockup and keeps all display in Swift and all rules in Rust.
- **Approval**: the maintainer chose the line (treatment A) and, with the plan on 2026-12-23, approved the records list mockup.
- **Alternatives**: an SF Symbol such as `mountain.2` (its look differs from the approved mockup's mark).

## R9: Performance (SC-004)

- **Decision**: One pass per snapshot over every set, grouped by series in a `HashMap`, with no per-series rescans. A Rust test builds 1,000 synthetic workouts of 20 sets, runs the book, and checks the result. The timing check runs in `cargo test --release` (`#[ignore]` by default, run in the verification step) with a 50 ms budget.
- **Rationale**: The snapshot is rebuilt after every set completion, so the book must stay cheap. A linear pass with small per-series state meets that, and the release-mode check measures what ships.
- **Alternatives**: caching the book between snapshots (invalidation risk after edits and restores, for no needed gain).

## R10: Tests and fixtures

- **Decision**:
  - **`rook-core`:** a table of at least 50 synthetic sets covering every measure, warm-ups (hand-marked and generated), ties, 12- and 13-rep sets, kg and lb, drop and failure sets, assisted load, merges (two rows), and the first-session baseline. Plus recompute tests after a history edit, a deletion, and a merge.
  - **`rook-db`:** a restore test.
  - **Swift:** a transport test.
  - **UI:** `testRecordIsMarkedWhenSetAndListedInProgress`, on a new Debug-only fixture `records-history`: one finished baseline session of back squats (140 kg × 5 and 100 kg × 12), and an active workout from the same routine with 140 × 5 and 145 × 5 not completed. Today's 145 × 5 then sets heaviest weight and e1RM but not set or session volume. It covers the marker on completion, its VoiceOver label, the History marker, and the Progress records.
  - **Accessibility audit:** covers the workout with a record line, History detail, and Progress records at both text sizes.
- **Rationale**: Rust tests carry the rules; one UI test of about 20 s with no relaunch respects the CI budget (#126, #130).
- **Alternatives**: UI tests per record type (slow; the rules are in Rust).
