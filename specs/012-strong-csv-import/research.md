# Research: Import Strong CSV

Phase 0 for [plan.md](plan.md). Each item: decision, rationale, alternatives. Facts from
outside this repository cite their source; anything resting on one source is marked
**(one source)** and has a check in [quickstart.md](quickstart.md) step 6 against a real
Strong export, if one becomes available. The repository holds only synthetic fixtures.

## R1: Strong's layouts

**Decision**: Recognize three layouts by their header, by column name rather than
position, case-insensitively and ignoring surrounding spaces:

| Layout | Recognized by | Delimiter | Duration | Weight | Distance |
| --- | --- | --- | --- | --- | --- |
| No-unit | `Weight` and no `Weight Unit` | `,` | `Duration`: `45m`, `1h 5m`, `2h` | `Weight`, unit unstated | `Distance`, unit unstated |
| Metric | `Weight (kg)` | `;` (every value quoted) | `Duration (sec)`: whole seconds | kilograms | `Distance (meters)`: metres |
| Per-row unit | `Weight Unit` | `,` | `Workout Duration`: `58m` style | `Weight` with `Weight Unit` (`kg`/`lbs`) per row | `Distance` with `Distance Unit` per row |

Every layout needs `Date`, `Workout Name`, `Exercise Name` and `Set Order`; the value
columns (`Weight…`, `Reps`, `Distance…`, `Seconds`) are each optional, `Notes`,
`Workout Notes`, `RPE` and `Workout #` are optional, and unknown columns are ignored and
named once in the preview. The delimiter is the one that splits the header into a
recognized layout: `,` first, then `;`. The no-unit layout is the one rook exports
([docs/csv-export.md](../../docs/csv-export.md)), so a rook file imports (SC-007).

**Rationale**: The spec revision of 2026-12-31 (maintainer: import all three, ask units only
for the no-unit layout). [Gym Log's Strong guide](https://gymlog.info/analyze/strong-workout-data/)
describes the three layouts and says the header identifies them; the no-unit header and
values match [sugarwod-to-hevy's STRONG_FORMAT.md](https://github.com/smyrick/sugarwod-to-hevy/blob/main/docs/STRONG_FORMAT.md)
and spec 011's research. Matching by name tolerates the column order differing between
versions. Exact metric column order, the `Distance Unit` values (`km`, `mi`, `m`?), and
whether metric numbers ever use a decimal comma are **(one source)**.

**Alternatives considered**: position-based parsing (breaks on each Strong version);
detecting layout from the app version (not in the file); refusing unknown columns
(Strong adds columns between versions).

## R2: Reading the file safely

**Decision**: A small hand-written RFC 4180 reader in `rook-core`, over bytes, with
fixed limits checked as it goes:

| Limit | Value | Over the limit |
| --- | --- | --- |
| File size | 32 MiB, checked in Swift before reading and again in Rust | refused |
| Data rows | 250,000 | refused |
| Columns per row | 32 | the row is rejected |
| Field length | 4,096 bytes (notes are cut to rook's note limits afterwards, R8) | the row is rejected |
| Listed problems | the first 500 with line numbers, plus a total | the rest are counted |

UTF-8 is required, with an optional byte-order mark; `\n`, `\r\n` and `\r` all end a
record outside quotes; a quote inside an unquoted field, or an unclosed quote at the end
of file, rejects that record (and, for an unclosed quote, everything after it, reported
on the line where the quote opened). Line numbers count physical lines, so a quoted
line break moves later rows' numbers as an editor shows them.

**Rationale**: The parser is about 120 lines and its rules are exactly those of the
writer rook already has (R4 of spec 011), with explicit limits that a fuzz test can
probe (SC-008). The `csv` crate (MIT/Unlicense) is solid but adds a dependency for a
job this size, and its limits aren't the ones FR-015 needs; either would pass
`deny.toml`.

**Alternatives considered**: the `csv` crate; reading line by line (breaks quoted line
breaks, which Strong notes contain).

## R3: Values

**Decision**:

- **Date**: `YYYY-MM-DD HH:MM:SS`, also accepting `YYYY-MM-DD HH:MM` and a `T`
  separator; anything else rejects the row. Local time, converted with R4.
- **Duration**: the `45m` / `1h 5m` / `2h` tokens (also `30s`, `1h 5m 10s`), or whole
  seconds for `Duration (sec)`. Missing, empty or zero gives one minute (spec edge case).
  Over 24 hours rejects the workout.
- **Numbers**: `.` decimal; `,` decimal accepted only in the semicolon layout; empty
  means 0. Negative reps, distances or times, non-finite numbers, and weights over
  2,000 kg reject the row.
- **Set Order**: digits are working sets; `W`, `D`, `F` are warm-up, drop and failure;
  `Rest Timer` rows are skipped and counted; any other value is a working set, listed
  once as a warning.
- **RPE**: 1–10 in half steps, rounded to the nearest half step; outside that, the set
  is imported without effort and a warning is listed.
- **Notes**: the `Notes` value becomes the set's note; `Workout Notes` (the first
  non-empty value in the workout) becomes the workout note.
- **Spreadsheet guard**: a text value starting with `'` followed by `=`, `+`, `-`, `@`, a
  tab or a carriage return loses the `'`, undoing the guard rook's export adds (spec 011
  R4), so a rook file round-trips.
- **Exercise names** keep the file's spelling as the name as performed (ADR 0004); the
  matched exercise keeps its own name.
- **Units**: a weight in pounds is stored as kilograms with `weight_unit: Lb`; a
  distance as metres with `distance_unit` `km`, `mi` or `m`. Metric files give `Kg` and
  `km` for distances over 0, matching how rook enters them.

**Rationale**: Mirrors the export (spec 011 R1–R3) so a rook file round-trips, and keeps
every rejection specific enough to list with a reason.

## R4: Local time to instants

**Decision**: Reuse the export's `ZoneSpan` list (spec 011 R5) in reverse: Swift passes
the device's spans, and Rust finds the instant whose local time is the file's. When a
local time occurs twice (clocks go back), take the earlier instant; when it doesn't
exist (clocks go forward), use the offset in force before the change, giving an instant
just after it. Workouts starting in the future, or before 1970, are rejected.

**Rationale**: Strong's dates have no zone (spec assumption), the history screens use
the device zone, and the export already validates and tests these spans. No time-zone
crate is needed.

**Alternatives considered**: UTC (an hours-off history); a tz database crate (new
dependency, as spec 011 R5 found).

## R5: Workouts, exercises and sets from rows

**Decision**: Rows group into workouts by their key (R6). Within a workout, a new
workout exercise starts whenever the exercise name differs from the previous row's.
Each workout exercise gets new IDs, the rest default rook uses for that exercise
(`rest_defaults`, else 90 s), and the measure of its matched exercise; sets are
complete, with values placed per that measure (data model). A repeated exercise block
identical to an earlier one in the same workout, and a numbered set repeated within
one block, are repeats: kept once and listed (FR-011). A workout with more than 50
exercises, or an exercise with more than 100 sets, is rejected whole, with the line of
its first row. A workout with no set left isn't created.

**Rationale**: Strong writes an exercise's sets together, and supersets alternate names,
which this keeps in order. Rejecting an oversized workout whole avoids importing half a
session.

## R6: Recognizing workouts imported before (FR-011, D3 = A)

**Decision**: A workout's **key** is its `Date` text as written in the file (normalized
to `YYYY-MM-DD HH:MM:SS`) plus its normalized workout name. Its **digest** is SHA-256 of
its rows' parsed values in a fixed text form. Each batch keeps the key and digest of
every workout it imported. On preview: a key in any batch of the same source is
**already imported** (skipped) when its digest matches, or **changed since import**
(skipped, listed) when it doesn't.

**Rationale**:

- Using the file's local `Date` text, not the instant, means a lifter who changed time
  zone between imports still matches.
- Keeping keys in the batch, not only on the workouts, means a workout deleted in rook
  after import doesn't come back on the next import, which is what "re-importing adds
  nothing" (SC-004) needs; removing the batch forgets them, so reimporting works.
- ADR 0006's "start time, exercise, and set order" is per row; with D3 = A the unit of
  "already imported" is the workout, and the digest covers its rows, so the ADR's intent
  holds. The plan records this as an ADR 0006 amendment (plan, Architecture decisions).
- `sha2` is already built for kafkade-core and age (`Cargo.lock`), so a direct
  dependency adds no new code to the build; the digest has to be stable across app
  versions, which `DefaultHasher` isn't.

**Alternatives considered**: per-row fingerprints (can't tell a changed workout from a
partly new one, which D3 decided); the start instant (moves with time zone); marks
only on workouts (deleted workouts would come back).

## R7: Matching exercise names (FR-008, FR-009)

**Decision**: Normalize names as the library's search does: lowercase words with every
punctuation mark as a space, so `Pull Up` finds `Pull-up` and `Shoulder Press (Machine)`
finds the alias `Shoulder press machine`. It is the same rule the library uses to keep
names and aliases unique, so no entry can hide another. A Strong
name matches, in order: a user exercise with that name (active first, then archived);
then a library exercise whose name or alias it is. Strong's names for library movements
are added to `exercises.json` as aliases written for rook in Strong's "Movement
(Equipment)" pattern (for example `Bench Press (Barbell)` → `rook:barbell-bench-press`,
`Lat Pulldown (Cable)` → `rook:lat-pulldown`); the library's uniqueness check covers them.
Only two Strong names were found in public sources, so the maintainer chose on 2026-12-31
to add pattern aliases for the library's movements (option B): a wrong guess doesn't match
and falls back to a new exercise. Unmatched
names default to a new user exercise named as in the file, with a measure inferred from
that name's rows: distance and time → distance and time; distance → distance; time
only → time (`duration`); reps with a non-zero weight → weight × reps; reps without
weight → reps. A name whose rows don't fit the matched exercise's measure (data model)
is flagged, and its rows aren't imported until the lifter picks a fitting exercise or
**Create new**.

Strong's `(Assisted)` exercises record assistance as a positive weight
**(one source, unverified)**, while rook stores assistance as a negative load on a
bodyweight-reps exercise. Until a real export confirms how Strong writes them, the alias
list leaves `(Assisted)` names out, so they default to user exercises with positive
loads, and a name containing `(Assisted)` with a non-zero weight doesn't fit a
bodyweight-reps exercise (data model), so the lifter can't map it there and store
assistance as added load by mistake.

**Alias sources**: Strong's names come from public sources that show Strong exports or
import them (the guides and importers cited in R1), recorded with their source in
`crates/rook-core/tests/fixtures/strong/names.txt`. That list is the test input for
SC-006 and is kept apart from `exercises.json`, so the test measures the aliases rather
than restating them; names not yet seen in a source aren't guessed.

**Rationale**: ADR 0004 names the alias table for this. Aliases keep matching
deterministic and testable (SC-006) and also help search. The user-exercise-first rule
is the same as for typed names. Exercises an import creates carry the file's name, so
the next import matches them by name (spec assumption).

**Alternatives considered**: parsing `Name (Equipment)` and searching (guesses wrong
between variants); fuzzy matching (unpredictable; the lifter reviews every name anyway).

## R8: Values rook would refuse

**Decision**: Notes over rook's limits (set 500, workout 2,000 characters) are cut at the
limit and listed as warnings; the import never fails a set for its note. Workout names
over 120 characters are cut; an empty name becomes "Strong workout". Exercise names over
120 characters, or empty, reject the row. Every built workout is checked with
`Workout::validate`, and the final archive with `Archive::validate`, before anything is
written.

## R9: Where batches live (D1 = A)

**Decision**: Archive version 12 adds a top-level `imports` list and an `import_batch`
field on workouts and exercises (data model). The database gets migration step 2, which
adds an `imports` table (one JSON body per batch); marks live in the existing workout and
exercise bodies. Restore reads versions 1–11 as having no imports.

**Rationale**: D1 = A. A table mirrors how exercises and routines are stored, and the
store migration runner (kafkade-store) runs step 2 on existing libraries. A library at
step 2 is refused by older rook builds (`NewerBuild`), and a version 12 backup by older
restores, which the release notes call out (AGENTS.md release policy).

## R10: Preview, then commit (FR-002, FR-003, FR-014)

**Decision**: Stateless engine calls. `preview_strong_import(file, choices, zone)` parses,
matches, and builds the whole import in memory, writing nothing, and returns the
preview with a fingerprint of the planned records and of the library records they
depend on. `import_strong(file, choices, zone, fingerprint)` repeats the same work
inside one immediate write transaction, refuses with `Conflict` if the fingerprint
differs (the library changed since the preview), validates, writes the batch, exercises
and workouts, and commits. Removal works the same way with its own preview.

**Rationale**: Merging exercises already uses a preview fingerprint checked in the
transaction (`manage.rs`), and rebuilding is fast (SC-002). Nothing holds parsed state
across calls or across a suspension. The file bytes cross the boundary twice; at
32 MiB at most this is acceptable.

**Alternatives considered**: a UniFFI object holding the parsed file (state to invalidate
when the library changes, and to lose on suspension); writing a draft batch then
"activating" it (a write before confirmation, against FR-003).

## R11: Removing a batch (D2 = A)

**Decision**: In one transaction: delete every workout with that `import_batch`, edited
or not; delete every exercise with that `import_batch` that nothing outside the batch
references (routines, other workouts including an active one, other batches' workouts,
`rest_defaults`, plate bar choices); clear the mark on the ones kept; delete the batch,
and with it its keys. The removal preview counts workouts, edited workouts
(`edited_ms` set), exercises removed and exercises kept.

**Rationale**: D2 = A. Anything referencing a created exercise outside the batch is the
lifter's own work, which removal mustn't break; `Archive::validate` would refuse a
dangling reference anyway.

## R12: Choosing the file in the app

**Decision**: `fileImporter` with `.commaSeparatedText` and `.plainText` (and `.data`, as
Strong's file is sometimes shared without a type), read under security-scoped access,
refusing over 32 MiB before reading. Bytes stay in memory for the preview's life; no
copy is written. UI tests use a Debug-only `ROOK_TEST_IMPORT_FILE` path instead of the
system picker, which runs in another process; the name matches the `ROOK_TEST` pattern
`scripts/check-apple.sh` already refuses in the Release binary.

## R13: Performance

**Decision**: Measure with a synthetic 1,000-workout, 30,000-set file in a release-mode
ignored test (`import_scale`), as `export_scale` does for spec 011. The archive is read
once per call; matching uses hash maps keyed by normalized name.
