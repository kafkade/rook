# Research: Import Hevy CSV

Spec: [spec.md](spec.md) (accepted 2027-01-01; D1 = A, D2 = A). This feature adds a second
reader to spec 012's import; every decision there holds unless a section below changes it
([spec 012 research](../012-strong-csv-import/research.md)). Facts with only one public
source are marked **(one source)** and are checked against a real Hevy export in quickstart 6
when one is available; the repository holds only synthetic fixtures.

## R1: Hevy's layout

**Decision**: Recognize Hevy's workout export by its header, case-insensitively and in any
order: `title`, `start_time`, `end_time`, `exercise_title` and `set_type` are required, with at
least one of `weight_kg`, `weight_lbs`, `reps`, `distance_km`, `distance_miles` or
`duration_seconds`. `description`, `superset_id`, `exercise_notes`, `set_index` and `rpe` are
optional. Other columns are listed as unknown and ignored. Values are separated by `,` only.

**Rationale**: Three independent descriptions give the same 14 columns, in this order:
`title, start_time, end_time, description, exercise_title, superset_id, exercise_notes,
set_index, set_type, weight_kg|weight_lbs, reps, distance_km|distance_miles,
duration_seconds, rpe` ([Taper's guide](https://thetaperapp.com/articles/how-to-export-hevy-data/),
"the real header, from an actual export"; [Gym Log's guide](https://gymlog.info/analyze/hevy-workout-data/);
[openweight's converter issue](https://github.com/radupana/openweight/issues/74)). The file is
`workout_data.csv`, one row per set. Routines and body measurements aren't in it
(measurements are a separate `measurement_data.csv`, out of scope). Strong's required columns
(`Date`, `Workout Name`, `Exercise Name`, `Set Order`) share no name with Hevy's, so a header
can't match both.

**Alternatives considered**: Requiring all 14 columns: refuses a file with a column missing
for no benefit. Recognizing by column count or position: breaks if Hevy adds or reorders a
column.

## R2: Units

**Decision**: Read weights in the unit the weight column names (`weight_kg` kilograms,
`weight_lbs` pounds) and distances in the unit the distance column names (`distance_km`
kilometres, `distance_miles` miles), independently. Never ask. A file with both `weight_kg`
and `weight_lbs` reads the first and lists the second as unknown.

**Rationale**: Gym Log says the columns follow the app's unit settings, set independently for
weight and distance; Taper says weights are always in `weight_lbs` **(sources disagree)**.
Reading the unit from the header is right in both cases. Each value keeps the unit it was read
in as its entered unit (spec 012, FR-004), so a lifter who logged pounds in Hevy sees pounds.

**Alternatives considered**: Asking the lifter, as for Strong's no-unit layout: needless,
since the header states it.

## R3: Dates and times

**Decision**: Read `start_time` and `end_time` in the form `15 Jul 2026, 09:52`: a day of one
or two digits, an English month abbreviation (`Jan` … `Dec`, also `Sept`, any case), a
four-digit year, a comma, and a 24-hour `HH:MM`. Also read that form with `:SS`, with a
12-hour time ending in `AM` or `PM`, and the ISO-like `YYYY-MM-DD HH:MM[:SS]` Strong uses,
since each has one certain meaning. Anything else rejects the row with "The start time isn't
in a recognized form." The workout key uses the start time normalized to
`YYYY-MM-DD HH:MM`, plus seconds only when the file has them. Times are local, with no zone,
converted through the export's time-zone spans exactly as for Strong (spec 012, R4).

**Rationale**: Taper ("quoted timestamps like "15 Jul 2026, 09:52", with a comma inside the
quotes") and Gym Log ("5 Jan 2026, 17:00") agree. Neither says whether the times are local or
UTC; they're shown as the app shows them, so local is assumed **(unverified)**. If a real
export shows UTC, reading changes in one place and the quickstart says so. Localized month
names (Hevy in another language) aren't documented; such rows are listed as unreadable,
never guessed.

**Alternatives considered**: A date library: rook has none and needs none for fixed forms
(spec 012, R4). Reading numeric day/month orders such as `05/01/2026`: ambiguous, so refused.

## R4: Workout length

**Decision**: A workout lasts `end_time − start_time`, rounded to whole seconds and at least
one minute. A missing or unreadable end, or an end at or before the start, gives one minute
with a warning. Over 24 hours rejects the workout; before 1970 or in the future rejects it,
as for Strong. The first row of a workout decides its end, as Strong's duration does.

**Rationale**: Spec Edge Cases, "Workout length"; the times are minutes, so a minute floor
matches Strong's rule.

## R5: Workouts, exercises and sets from rows

**Decision**:

- Rows with the same start time (normalized) and `title` (normalized as Strong's) are one
  workout, in file order.
- A new exercise starts when `exercise_title` changes, or when `set_index` goes back to `0`
  within the same title. Hevy numbers sets from 0 within each exercise **(one source:
  Gym Log)**, so this keeps the same exercise done twice in a row as two exercises.
- Rows that share a non-empty `superset_id` in a workout are gathered by exercise, each
  exercise keeping its sets in file order and the exercises in first-appearance order. This
  gives the same result whether Hevy writes a superset exercise by exercise or round by
  round **(how Hevy orders superset rows is unverified)**. The preview warns once per file
  that supersets weren't kept (spec Edge Cases).
- `set_type`: `warmup` → warm-up, `dropset` → drop, `failure` → failure, `normal` → working;
  any other value → working, with a warning, as Strong's unknown markers are. Three sources
  list exactly these four values.
- `set_index` + 1 is the set number used for repeats: a row repeating an earlier row's number
  within one exercise is kept once and listed, as for Strong (spec 012, FR-011). An exercise
  block repeating an earlier one exactly is kept once.
- `exercise_notes` becomes the workout exercise's note (up to 1,000 characters); the first
  non-empty value in the block is used. `description` becomes the workout note. Hevy's CSV
  has no set notes.
- `weight_*`, `reps`, `distance_*`, `duration_seconds` and `rpe` read with Strong's value rules
  (spec 012, R3 and R8): `.` decimals, empty is zero, RPE rounded to half steps in 1–10, a row
  with no value skipped. The workout's default name when `title` is empty is "Hevy workout".

**Rationale**: Reusing spec 012's row, block and repeat model means the matcher, builder,
fingerprint and validation stay one implementation. The set-index rule is the only extra
boundary Hevy needs.

**Alternatives considered**: Grouping rows by `set_index` order instead of file order: changes
the lifter's order when Hevy's differs. Recording supersets: rook has none (#39).

## R6: Recognizing workouts imported before (FR-009)

**Decision**: As for Strong: a Hevy workout's `key` is its normalized start time and
normalized title; its `digest` is the SHA-256 of its rows in SI units. Hevy's digest adds the
exercise notes; Strong's digest stays exactly as it is, so Strong workouts already imported
don't become "changed". Keys are compared within a source, so the same key from the other
app is R7's case, not a repeat.

**Rationale**: Spec 012, R6 and ADR 0006 as amended 2026-12-31. Leaving Strong's digest
untouched needs only that the exercise-note part is written when present; Strong rows never
have one.

## R7: Workouts imported from both apps (FR-010, D2 = A)

**Decision**: Before building, each candidate workout is compared with every workout key in
the other source's batches by **start minute and normalized name**: the first 16 characters
of the normalized time (`YYYY-MM-DD HH:MM`) and the name part of the key. A match is skipped,
counted and listed on the preview as "already imported from Strong" (or Hevy). Keys of
workouts deleted in rook since still count, as for same-source imports. Removing the batch
that holds the first copy removes its keys, so importing the other file again then adds the
workout.

**Rationale**: Hevy imports Strong CSVs, so a lifter who moved from Strong to Hevy has their
Strong workouts in their Hevy export ([Taper's guide](https://thetaperapp.com/articles/how-to-export-hevy-data/),
"it imports Strong's CSV"). Strong writes seconds; Hevy writes minutes, so comparing to the
minute lets the two copies meet. Whether Hevy keeps Strong's workout name and local start
time when it imports a Strong file is **unverified**; if it doesn't, the copies don't match
and both are imported, which the lifter can undo by removing a batch (quickstart 6 checks
it). Digests aren't compared across sources: the two apps' rows differ in form (Hevy's
`set_type`, Strong's markers), so only identity is compared.

**Alternatives considered**: Comparing digests across sources: would rarely match. Comparing
against workouts logged in rook: changes the import's rule that it never merges with the
lifter's own workouts (spec 012, FR-005; spec Out of scope).

## R8: One entry, one recognizer (D1 = A)

**Decision**: The core's entry point becomes `plan_import`, which tries Strong's header (`,`
then `;`, as today), then Hevy's (`,`), and plans with the matching reader. The preview
gains the file's `source`. The engine's preview and import methods drop "Strong" from their
names (contracts). Refusal: "This isn't a Strong or Hevy export: its first line isn't a
header rook recognizes."

**Rationale**: D1 = A removes the choice of reader; the recognizer already exists (spec 012,
R1). One method pair keeps the binding narrow.

**Alternatives considered**: Keeping `preview_strong_import` and adding
`preview_hevy_import`: two entry points for one screen.

## R9: Archive and library versions

**Decision**: `ImportSource` gains `hevy`. Archive version 12 admits only `strong`, so the
archive moves to version 13; a version 12 archive reads unchanged as 13. The database keeps
each batch as a JSON body (table `imports`, step 2), so no table changes. Plan decision P1
chooses whether a migration step 3 marks libraries so older builds refuse them cleanly
(plan, Architecture decisions).

**Rationale**: Spec Data section; N-04. An older rook refuses a version 13 backup with its
existing "created by a newer rook version" message. Without step 3, an older build would
open a library holding a Hevy batch and fail to read its `imports` body, reporting a storage
error rather than asking for an update; nothing is changed either way (verified from
`crates/rook-db/src/lib.rs`, `read_bodies` of `imports`, and kafkade-store v0.4.0's runner,
which accepts a step whose SQL only reads).

## R10: Matching Hevy's exercise names (FR-008, SC-006)

**Decision**: Match with spec 012's matcher unchanged (user exercise by exact normalized name
first, then library names and aliases, ignoring case, spacing and punctuation). Build a
fixture of Hevy's names for library movements, sourced from Hevy's public exercise library
([hevyapp.com/exercises](https://www.hevyapp.com/exercises/)), in
`crates/rook-core/tests/fixtures/hevy/names.txt`; add an alias, written for rook, wherever a
sourced Hevy name doesn't already match. SC-006 is measured on that fixture.

**Rationale**: Hevy's library uses the same `Movement (Equipment)` pattern as Strong
("Incline Bench Press (Barbell)", "Lat Pulldown (Cable)"), which spec 012's 103 aliases
already cover; differences (for example "Lat Pulldown (Machine)") become aliases. The
fixture holds only names, as Strong's `names.txt` does.

**Alternatives considered**: A separate Hevy alias table: duplicates the library's lookup.

## R11: Reading safely and performance

**Decision**: Unchanged from spec 012 (R2, R13): the same reader, limits (32 MiB, 250,000
rows, 32 columns, 4,096 bytes a field), fixed issue sentences, the fuzz test extended with
Hevy seeds, and the scale test run on a Hevy file of 1,000 workouts and 30,000 sets.

**Rationale**: FR-013, SC-002, SC-008. Hevy's header has 14 columns, well under 32.
