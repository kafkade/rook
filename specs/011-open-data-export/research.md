# Research: Open data export

Phase 0 for [plan.md](plan.md). Each item: decision, rationale, alternatives. Sources are
listed where a fact comes from outside this repository; anything resting on one source is
marked **(one source)** and has a verification step in [quickstart.md](quickstart.md).

## R1: Strong's CSV layout and value formats

**Decision**: Write the 12 columns ADR 0006 and FR-007 fix, with these value formats:

| Column | Format | rook source |
| --- | --- | --- |
| Date | `YYYY-MM-DD HH:MM:SS`, 24-hour, local time (R5) | `Workout.started_ms` |
| Workout Name | text | `Workout.routine_name` |
| Duration | elapsed tokens `45m`, `1h 5m`, `2h`; nearest whole minute, at least `1m` | active time, excluding pauses (`active_ms`) |
| Exercise Name | text, as performed | `WorkoutExercise.name` |
| Set Order | working sets `1..N` per exercise; `W`, `D`, `F` for warm-up, drop and failure sets (R2) | `WorkoutSet.kind` |
| Weight | number in the chosen unit, `.` decimal, at least one decimal (`40.0`, `102.5`), `0` when unused; negative for assisted bodyweight | `weight_kg` through `display_load` |
| Reps | integer, `0` when unused | `reps` |
| Distance | number in km (kilogram file) or miles (pound file), at least one decimal, `0` when unused | `distance_m` through `display_distance` |
| Seconds | integer, `0` when unused | `seconds` |
| Notes | text (R3) | set and exercise notes |
| Workout Notes | text, repeated on every row of the workout | `Workout.note` |
| RPE | `8`, `8.5`; empty when none or when effort is RIR | `Effort::Rpe` |

File shape: UTF-8 without a byte-order mark, comma delimiter, RFC 4180 quoting (a field
with a comma, quote, CR or LF is double-quoted, and quotes inside are doubled), `\n` line
endings, header line first, rows in workout start order, then exercise order, then set
order.

**Rationale**: The header and order are fixed by ADR 0006 and the spec. Date, Duration,
the `0` default for unused numbers, one-decimal weights, comma delimiter and RFC 4180
quoting are documented with real Strong rows in
[sugarwod-to-hevy's STRONG_FORMAT.md](https://github.com/smyrick/sugarwod-to-hevy/blob/main/docs/STRONG_FORMAT.md),
which targets Hevy's "Import Strong CSV". Reusing `display_load` and `display_distance`
makes values match the history screens (FR-008). A byte-order mark is left out because
Hevy matches the header exactly.

**Alternatives considered**: `HH:MM:SS` durations (not Strong's style); CRLF line endings
(RFC 4180's suggestion; parsers accept both, and LF is what the sample files above use,
**(one source)**); a byte-order mark for Excel (would put three bytes before `Date` and
can break exact header matching).

**Not followed** **(one source)**: [Maintenea's guide](https://maintenea.com/export-strong-hevy-csv)
says recent Strong versions write the unit into the header (`Weight (kg)`) and that
Strong 6 adds `Rest Timer` rows. The spec fixes the bare `Weight` header (FR-007, from
ADR 0006), and rest rows aren't sets, which importers skip anyway. Changing the header
would need a spec revision.

## R2: Warm-up, drop and failure sets in Set Order

**Decision**: Mark warm-up, drop and failure sets with `W`, `D` and `F` in Set Order; number
working sets `1..N` within each exercise, skipping the marked sets. Generated warm-ups are
warm-ups.

**Rationale**: D3 = A says to follow Strong's conventions where it has them. Strong 6 marks
these sets this way, and Hevy reads `W` and `F` from Strong files
([Maintenea](https://maintenea.com/export-strong-hevy-csv); Hevy's own set types use the
same letters, [Hevy Help](https://help.hevyapp.com/hc/en-us/articles/34896293707927)).

**Alternatives considered**: integers for every set (the older Strong layout; loses the
kind, and an importer would count warm-ups as work); a marker in Notes (not a Strong
convention). Whether Strong 6 numbers working sets past the marked ones is **(one
source)**; quickstart step 5 checks a real export if one is available.

## R3: Data Strong's layout can't hold (D3 = A)

**Decision**:

- **Notes**: a set's note goes on its row. The exercise note goes on the exercise's first
  exported row. When a row has both, they are joined as `exercise note | set note`.
- **Effort as RIR**: left out (RPE empty). RIR isn't converted to RPE because the two
  scales aren't equivalent.
- **Entered units**: left out; every weight is in the chosen unit and every distance in
  km or miles.
- **Generated flag, rest, pauses, routine, folders, exercise IDs**: left out. Pauses only
  shorten Duration.
- **Workouts in progress** and incomplete sets: left out (spec).

**Rationale**: Strong's Notes column holds per-set or per-exercise text, and the pipe is
the separator other converters use. The JSON archive keeps everything (spec D3).

## R4: CSV values a spreadsheet could run as formulas

**Decision**: In the text columns (Workout Name, Exercise Name, Notes, Workout Notes),
prefix a value that starts with `=`, `+`, `-`, `@`, a tab, or a carriage return with a
single quote `'`, then quote as usual. Number columns are never prefixed, so assisted loads
stay `-20.0`.

**Rationale**: [OWASP: CSV Injection](https://owasp.org/www-community/attacks/CSV_Injection)
recommends this prefix. Numbers are generated by rook, never user text.

**Alternatives considered**: stripping the characters (changes names silently); quoting
alone (spreadsheets still evaluate quoted formulas).

## R5: Local time for the Date column

**Decision**: Swift passes the device's current time zone as a short list of spans, each
with a start instant and a UTC offset in seconds, covering 2000-01-01 to a day after now
(built from `TimeZone.current.nextDaylightSavingTimeTransition(after:)`). Rust picks each
workout's offset from the span containing its start; a start before the first span uses
the first span's offset.

**Rationale**: History screens show times in the device's time zone, and Strong's Date has
no zone. Rust has no time-zone database in the workspace; adding one (`jiff` with a
bundled tzdb, or `chrono-tz`) is a new dependency for a single column. Spans keep
formatting in Rust (FR-018), give one FFI call, and are easy to test with synthetic lists,
including daylight-saving changes.

**Alternatives considered**: UTC (doesn't match what the lifter saw); two FFI calls
(Rust lists start times, Swift returns offsets; racy and chattier); a time-zone crate
(needs `deny.toml` review and a few hundred KB of data).

## R6: The JSON export

**Decision**: Serialize `Database::archive()`, the archive the encrypted backup contains,
with `serde_json` pretty printing (two-space indent). Same records and field order; only
whitespace differs from the backup's compact form. It keeps the 64 MiB limit the backup
has.

**Rationale**: FR-006 asks for the same archive; pretty printing makes the file readable,
which is the point of an open export. Restore and any parser read both forms.

**Alternatives considered**: compact JSON (byte-identical to the backup's plaintext, hard
to read); a separate export schema (the spec rules it out).

## R7: Saving or sharing, and the temporary copy (D1 = A)

**Decision**: After confirmation, Rust returns the bytes; Swift writes them to
`tmp/Exports/<uuid>/<file name>` with complete file protection and presents the system
share sheet, which offers Save to Files, AirDrop, Mail and other apps. When the sheet
completes or is dismissed, Swift deletes the folder. At launch and whenever the export
screen appears, Swift deletes anything left in `tmp/Exports/`.

**Rationale**: The issue asks for the share sheet, and the kafkade-core design requires
removing the app's own temporary copy. The share sheet needs a file URL, so a temporary
copy is unavoidable; the launch sweep covers a crash or termination while it is open.
`tmp/` is already excluded from device backups.

**Alternatives considered**: `fileExporter`, as the encrypted backup uses (no temporary
file, but saves only to Files; the issue and spec ask for send options too).

## R8: Where each rule lives

**Decision**: Rust (`rook-core`): CSV rows and formatting, the time-zone span lookup, the
escaping rules, JSON serialization. Rust (`rook-db`/`rook-ffi`): reading the archive and
exposing two engine methods. Swift: the export screen, the warning, the unit choice, file
names, the temporary file and the share sheet.

**Rationale**: AGENTS.md and N-05 keep rules in Rust and leave Swift to presentation and
moving bytes; kafkade-core's design does the same ("Swift only moves bytes"). File names
are presentation, built like the backup's name.

## R9: Checking the documentation covers the archive (SC-004)

**Decision**: A Rust test builds an archive with every optional field set, serializes it,
collects every JSON key, and fails if `docs/archive-format.md` (read with `include_str!`)
doesn't mention one. A second test checks the CSV document lists the 12 header names.

**Rationale**: Turns "every field is documented" into a check that fails when a field is
added without documentation.
