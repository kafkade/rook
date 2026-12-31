# Architecture

rook is a local-first iPhone application, not a server or shared cross-platform
UI. Extensions should preserve the offline workout loop and data ownership.

## Boundaries

| Layer | Responsibility |
| --- | --- |
| `rook-core` | Models, units, validation, stable IDs, historical snapshots, and workout rules; no platform I/O |
| `rook-db` | SQLCipher opening, migrations, persistence/transactions, and age archive operations |
| `rook-ffi` | Narrow typed throwing UniFFI API; mutex-protected engine ownership |
| `RookKit` | Generated Swift/C transport and a real Rust-backed integration test |
| `RookRepository` | Serial Swift actor; Keychain, protected store generations, bounded backup reads, epoch-checked engine operations |
| `RecoveryFiles` | Bounded metadata, protected paths, atomic selector writes, synchronization, and provenance-checked cleanup |
| `RookModel` | Main-actor presentation, pending edits, sequencing, lifecycle, error presentation, rest notifications and Live Activity |
| SwiftUI views | Native presentation, accessible controls, Charts, and explicit user actions |

Planned, not built: storage opening and keys move to kafkade-core's shared
code, and backups to its shared backup file
([ADR 0017](adr/0017-adopt-shared-kafkade-vault-format.md)). This document
describes current code.

Generated Swift comes from Rust metadata and `crates/rook-ffi/uniffi.toml`.
The build script stages only static archives for app linking; the host dylib
is used for generation, not loaded into the app.

## Persistence and recovery

The engine allows one active workout. Completed history contains snapshots
independent of later routine changes. Exercises form a catalog with one ID
per movement (ADR 0004): routine entries reference an exercise ID, and workout
snapshots keep the exercise ID plus the name as performed. Exercise histories
in Progress key on exercise ID.

The catalog has two sources. The bundled starter library is a versioned data
file (`crates/rook-core/data/exercises.json`) compiled into `rook-core`, with
stable `rook:` IDs, aliases, equipment, muscles, and measure type. Entries are
never removed: a retired entry gains `replaced_by` and stays resolvable, and
`data/exercise-ids.txt` freezes every shipped ID under test. User exercises
have UUIDs and live in the encrypted database; backups contain only user
exercises. Search and filtering run in Rust: every query word must appear in
the name or one alias, and the muscle filter matches primary muscles.

The routine editor's picker links an entry to a catalog ID. A typed name still
links to the first active exercise with the same case- and
whitespace-insensitive name, preferring user exercises over bundled ones, or
creates a user exercise. Aliases never link typed names. Editing a name
relinks the entry and never renames the exercise. Canonical weights are kilograms; display/edit conversion
preserves values rather than resaving rounded display text on completion.

Valid draft inputs debounce-save and explicit actions flush pending edits.
Incomplete invalid input remains a visible edit, not a fabricated successful
save. A session epoch rejects stale commands before storage mutation; a monotonic
sequence orders snapshots within that epoch. Restore quarantines edits until
replacement or non-replacement is established.

User exercises are managed in Rust (#18). Library entries are read-only.
Creating, renaming, or restoring an exercise rejects a name another active
user exercise already has (case- and whitespace-insensitive); stored
archives may still contain equal names from before. Archiving hides an
exercise from picker search and typed-name linking; routines that use it keep
working, and a slot may keep an archived exercise but never newly choose one.
Merging moves routine entries and logged exercise rows from one or more user
exercises to a kept user or library exercise and deletes the merged records.
Rows, template IDs, set IDs, and performed names are unchanged, so a workout
can hold two rows for the kept exercise and Progress aggregates them. A merge
preview carries a fingerprint of the affected records; the merge re-checks it
inside its write transaction, and the app also binds it to the store session
the preview came from.

Sets have a kind (warm-up, working, drop, failure), optional effort, and an
optional note; workout exercises and workouts have optional notes (ADR 0005).
Effort stores its own scale (RPE 1–10 in half steps or RIR 0–10), so changing
the effort setting never reinterprets history; it is never inferred. Notes are
trimmed, blank notes are removed, and Rust enforces 500/1,000/2,000 characters.
Warm-ups count toward completed sets and finishing a workout but are excluded
from working volume, Progress records, and exercise usage. A new workout
repeats each set's kind from the same routine slot's last session (effort and
notes are not copied), and Add set copies the previous set's kind. Schema 5
and archive version 4 add no tables: absent fields read as working sets
without effort or notes, and default values are not written.

Exercises have one measure type (ADR 0005): weight × reps, bodyweight reps
(signed added or assisted load), reps only, duration, distance, or distance ×
time. Duration and distance accept optional added load. `rook-core/src/measure.rs`
owns the validation matrix, set patches, rounding, and duration parsing; Swift
only formats and sends changed fields. Values are canonical (kg, m, s) with
the entered weight or distance unit per set (m, km, mi, yd), so sets read back
as entered. Each routine entry records the measure its targets were written
for; when an exercise's measure changes (an edit or a merge), its routine
targets reset to that measure's defaults while sets and rest are kept. Routine
changes and live logging never rewrite history; a completed workout changes
only through a saved history edit (below). Volume counts only weight × reps; Progress charts
each measure's own metrics, keyed by exercise and measure. Schema 6 and archive version 5 add the
entered units; earlier stores and archives fill them from their settings.

Previous performance follows the exercise, not the routine (ADR 0004, #21).
An exercise's previous session is the newest finished workout (by start time,
then ID) with a completed set of it, from any routine. Its Nth row of the
exercise answers the Nth row in the new workout, counting every row. Each set
shows that row's completed set at the same position, and a new workout
prefills values and entered units from it; positions the session lacks, did
not complete, or performed in another measure show "—" and take the routine
plan's values. Older sessions are never mixed in. Prefilled sets start
incomplete and stay editable; set kinds still repeat per routine slot (a
routine with no finished workout of its own takes the prefilling set's kind),
and effort and notes are never copied. `PreviousSessions` in
`rook-core/src/measure.rs` serves both the prefill and the Previous column.

A workout may start empty, without a routine (#22): `routine_id` is then
absent and `routine_name` holds the title the app chose (a time-of-day name).
Only an active workout may have no exercises; finishing still needs a
completed set. While a workout is active, exercises can be added, removed,
and reordered, and sets reordered; `rook-core/src/live.rs` owns these rules
and IDs never change on a move. An added exercise takes the set count of the
same row (by occurrence) in its previous session, in any measure; positions
completed there in the same measure prefill values and kind, others repeat
the set before them, and rest comes from that row or 90 seconds. Every edit
is one validated read-modify-write committed before the call returns, so it
survives termination. Saving a finished workout as a routine builds a new
routine from the rows with completed sets (every completed set, warm-ups
included; targets from the first completed working set; linked by exercise
ID); it writes only the routine and never links or rewrites the workout. A
routine never performed takes each set's kind from the previous set that
prefills it, so warm-ups keep their marks; values still come from each
exercise's latest session, which need not be the saved one. Schema 7 and
archive version 6 add no tables and change no existing records; they mark
data that older binaries must refuse. Version 5 archives read unchanged.

Rest and pause rules live in `rook-core/src/session.rs` (#23, #25). Completing a
set records it as the rest trigger (`rest_set_id`), resumes a paused workout,
and, when the `auto_start_rest` setting is on, starts its row's rest:
`rest_start_ms` and `rest_end_ms`. Unchecking or deleting the trigger set ends
that rest; other sets do not. ±15 adjusts only a running rest and ends it when
the new deadline has passed; a manual start uses the trigger row's rest.
Pausing appends an open `Pause { start_ms, end_ms }` and ends rest; Resume,
completing a set, or Finish closes it. Every new boundary is clamped to the
latest stored one, so a clock set backwards cannot produce an invalid record.
`active_ms` (exposed to Swift) is the one duration rule for the live clock and
History. Changing a row's rest in a workout also stores it in
`settings.rest_defaults` by exercise ID, used for ad-hoc adds and new routine
entries; merges move a source's default to the target unless it has its own
(smallest source ID wins). Preferences change field by field
(`PreferencesPatch`), so concurrent toggles never overwrite each other.
Schema 8 and archive version 7 add these optional fields without tables;
version 6 archives read unchanged, and their rest deadlines without a start or
trigger stay valid.

Completed workouts are corrected through a history edit (ADR 0015, spec 002).
`HistoryEdit` in `rook-core` holds the workout as read and an in-memory draft;
each change (values, units, kind, effort, notes, timing, sets, exercises,
order) reuses the logging rules and keeps the draft only if the whole workout
stays valid. Added exercises prefill only from sessions that started earlier.
Saving runs in one transaction: the stored workout must still equal the copy
the edit started from, or it fails with a typed conflict and changes nothing;
the finish can't be in the future; and Rust stamps `edited_ms`. Swift calls
the draft through the repository actor and saves through the restore epoch, so
a restore also invalidates an open edit. Records, volume, Progress, and
previous performance are derived from stored sets, so they follow saved
edits. Schema 9 and archive version 8 add the optional `edited_ms` without
tables; version 5–7 archives read unchanged. Deleting a finished workout
still needs confirmation and doesn't change earlier backups.

Plate inventories (spec 003) are settings: kg and lb inventories of plates
(counted individually, loaded in pairs) and named bars, plus the bar
remembered per exercise ID and unit. `rook-core`'s `plates` module owns the
defaults, validation, and the calculation, which works in integer hundredths
of one unit and never converts between kg and lb. Per-suffix reachability
bitsets give the heaviest-first loading (greedy's answer whenever greedy
succeeds, backtracking otherwise) and, for an unreachable target, the
nearest makeable totals below and above. The calculation and the bar lookup
are stateless UniFFI exports that Swift calls directly, like exercise search,
so a row's plate line follows typing; inventory changes and bar choices are
engine methods, each one transaction that validates the whole archive.
Exercise merge carries bar choices like remembered rests. Schema 10 and
archive version 9 add the optional `settings.plates` without tables; it is
omitted while it equals the defaults, and version 5–8 archives read with
the defaults.

Warm-ups (spec 004) live in `rook-core`'s `warmups` module. One scheme in
settings lists steps (the empty bar or a percentage of the target, with
reps). The target is the heaviest set that isn't a warm-up, in its entered
unit; each step rounds to the nearest load the exercise's bar and plate
inventory make, through the plate calculation, with ties to the lighter.
`Workout::add_warmups` replaces a row's incomplete generated warm-ups with
new ones before its first working set, in one transaction. Generated sets
carry `generated` (only ever on warm-ups; a kind change clears it), and set
matching between sessions skips them (`WorkoutExercise::matched_sets`):
`PreviousSessions`, the next workout's kinds and prefill, an added
exercise's set count, Previous values, and saving a workout as a routine.
Hand-marked warm-ups still match by position. Swift labels the menu item with
a pure `warmup_target` export given the row's displayed values, so the label
matches what the command uses after drafts are saved. Schema 11 and archive
version 10 add the optional `settings.warmups` and set `generated` without
tables; version 5–9 archives read with the default scheme.

Personal records (spec 005) live in `rook-core`'s `records` module and are
derived, never stored: no schema or archive change. `RecordBook::build` walks
finished workouts by start time then ID, then the active workout, in row and
set order, considering only completed working, drop, and failure sets
(`counts_as_work`). Records are kept per exercise ID and measure, compared in
canonical units (kg, metres, seconds) and shown in the unit entered; the first session of a series is its baseline and marks
nothing, and only a strictly better value marks a set. `MostRepsAtWeight` is
a frontier of reps at or above each weight and is suppressed on a set that
also sets `HeaviestWeight`. Estimated 1RM is Epley for 1–12 reps (a single is
its weight). Every snapshot builds the book: `WorkoutSet.records` carries a
set's markers and `Snapshot.records` the Progress list, so edits, deletions,
merges, and restores are reflected on the next snapshot. A 1,000-workout
history builds in under 50 ms in release (ignored timing test).

Exercise histories (spec 006) live in `rook-core`'s `progress` module and are
also derived with every snapshot, never stored. `exercise_histories` groups
the same counted sets by exercise ID and measure, for finished workouts only,
into one entry per workout with a canonical value per `ChartMetric`. Values
come from the record rules, so a chart's peak equals the matching record
unless the active workout holds it. A metric with no value (such as estimated
1RM above 12 reps) is left out, never zero. `Snapshot.histories` drives the
Progress list and the exercise page, and `WorkoutSet.counts` tells Swift which
sets to list. Swift only formats: `ChartText` words the axis, points, list,
and VoiceOver summary from one function. On 1,000 workouts of 20 sets,
histories add about 1 ms to a snapshot whose archive read takes about 17 ms.

The routine arrangement (spec 007, ADR 0016) lives in `rook-core`'s
`organize` module: one `RoutineLayout` document holds the folders in order,
each with its routine IDs in order, then the IDs of routines in no folder. List
order is display order, and validation requires every routine exactly once, so
each path that adds or removes a routine updates the document in the same
transaction (`Database::arrange`). Routine edits and exercise merges never
touch it. `Snapshot.routines` follows it, `Routine.folder_id` names the folder,
and `Snapshot.folders` includes empty ones. The engine can move, group, and
duplicate routines. In the app, Routines shows each folder as a collapsible
group, and the Organize sheet is one flat list of folder headings and routines
in which `OrganizeRow.command(rows:from:to:)` turns a drag into one engine
command, or none; it holds no rule beyond mapping positions. Which folders are
collapsed is a display preference in `UserDefaults`, by folder identifier only,
and isn't backed up. Schema 12 adds the
single-row `routine_layout` table, and archive version 11 the top-level
`layout`. Every archive field and version is described in
[archive-format.md](archive-format.md). Older stores and backups start with no folders and routines by
lowercased name, then ID, the order shown before. Migration steps before
schema 12 read records without the table, and each targets its own version
constant rather than `SCHEMA_VERSION`, so a later step is never skipped.

Unencrypted exports (spec 011) read the archive and change nothing.
`rook-core::export` builds the Strong-compatible CSV ([csv-export.md](csv-export.md))
from it, taking the units and the device's time-zone spans from Swift so dates are
local, and `Database::export_archive_json` pretty-prints the archive. Swift shows the
warning, writes the bytes to a protected temporary file for the share sheet
(`ExportSession`), and deletes it when sharing ends.

Schema 4 adds no tables: it marks stores whose routines and workouts may
reference bundled `rook:` IDs, so older binaries refuse them as newer instead
of failing validation. Archive version 3 does the same for backups; version 2
archives parse unchanged.

Schema 3 adds the exercise catalog. Its migration runs in one transaction
through the same pure `migrate_v1` conversion used for version 1 backups: each
routine entry and historical template becomes a user exercise whose ID is the
template ID, so repeated conversion of the same data yields identical records.
Equal names are not merged automatically.

Schema 2 adds an encrypted local restore receipt. Open-store restore commits
it with the imported archive; closed-store recovery prepares a separate
generation and activates a selector referencing its database and Keychain
account. A write-ahead operation record describes intent, not completion.
Selected-store receipt/snapshot verification precedes original release.
Malformed metadata never authorizes deletion or blank-store initialization.

Rest is a persisted UTC deadline. The app does not rely on continuous background
execution. Optional local notifications and the rest Live Activity are
separate from database/key availability while locked: the unlocked app hands
them the deadline and, only with the Lock Screen detail setting, the exercise
name. The `RookRestActivity` widget extension renders system timer views and
reads no store, Keychain, or App Group. `RookModel` drives both surfaces from
every committed store update (ordered by epoch and sequence, even when a
privacy cover withholds it from the UI) on one serialized task chain, with
independent per-surface state. Finish and Discard end them before the write;
each activation reconciles them with force; while covered rook may update or
end an activity but not start one. A rest that expires while rook is
suspended shows "Rest finished" until rook runs again. Notification
scheduling is ordered and drained before restore; its failures are warnings
rather than data failures; Live Activity failures are silent because the
in-app timer remains.

See [SECURITY.md](../SECURITY.md) for Keychain accessibility, file protection,
backup format/limits, replacement semantics, and loss boundaries. Do not
describe local encryption as authentication or future encrypted sync.

## Extensions and decisions

Do not introduce cloud services or telemetry. Add catalogs, Watch targets,
HealthKit, or browser adapters only through their roadmap issue and the
governing ADR (0004–0011). A shared Rust domain does not make native storage,
Keychain, or SwiftUI portable to the web.

Use a short ADR in `docs/adr/` for an approved material change to architecture,
schema, security, or recovery. Do not turn a proposal into an approved decision
or retroactively claim a formal ADR was reviewed.

The first accepted feature specification is
[`Interrupted encrypted restore`](../specs/001-interrupted-encrypted-restore/spec.md).
It separates the observable recovery contract from implementation decisions
and records approval gates; it is not a claim of implemented behavior.

Its [technical plan](../specs/001-interrupted-encrypted-restore/plan.md) and
[store-generation ADR](adr/0001-select-encrypted-store-generations.md) /
[lifecycle-outcome ADR](adr/0002-isolate-restore-lifecycle-and-outcomes.md)
were accepted on 2026-10-11 and implemented. The plan records verification
evidence and the remaining physical-device gate.
