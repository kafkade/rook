# Feature Specification: Import Hevy CSV

**Feature Branch**: `014-hevy-csv-import`

**Created**: 2027-01-01

**Status**: Accepted 2027-01-01; implemented 2027-01-01 (#181); quickstart 3, 5 and 6 deferred to kafkade/kafkade-core#64

**Input**: User description: issue #34 "Import Hevy CSV" (Alpha step 21, release requirement R-24). Switching from Hevy should be as painless as switching from Strong: add a Hevy CSV reader to the same import pipeline (spec 012), with the same offline, privacy and recovery behavior. Acceptance: fixture-based parser tests; the same preview, mapping, and batch removal as the Strong import.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Bring my Hevy history into rook (Priority: P1)

The lifter exports their workouts from Hevy as a CSV and opens it in rook. Before anything is saved, rook shows what it found, exactly as it does for a Strong file: how many workouts and sets, the date range, which exercises it recognized, which it didn't, and any rows it can't read, each with its line number. Hevy's file states its units, so rook doesn't ask. The lifter checks the exercises and confirms. Their Hevy workouts appear in History, and their progress, previous performance and records include them.

**Why this priority**: Hevy is the other tracker the Alpha release contract names (J5). Without this, a Hevy user starts from zero and loses their history.

**Independent Test**: With a synthetic Hevy CSV covering every set type, weight and distance unit, timed and distance sets, RPE, workout and exercise notes, a superset, quoted text with commas and line breaks, and a few invalid rows, open the import, check the preview's counts and listed errors against the file, confirm, and compare History, progress charts and records with the file's contents.

**Acceptance Scenarios**:

1. **Given** a Hevy CSV, **When** the lifter opens it, **Then** rook shows the same preview as for a Strong file (workouts, sets, date range, recognized and unrecognized exercises, rows it can't read with line numbers and a reason, workouts already imported) and nothing in rook's data has changed.
2. **Given** the preview, **When** the lifter cancels at any point before confirming, **Then** rook's data is exactly as before.
3. **Given** a Hevy file, **When** the preview opens, **Then** it shows the weight and distance units the file's header states (kilograms or pounds; kilometres or miles, which Hevy sets independently) and doesn't ask for units.
4. **Given** the lifter confirms, **When** the import finishes, **Then** each Hevy workout is a finished workout in History with its title, start and end time, description as its workout note, exercises in order with their exercise notes, and sets in order with their kind, values and RPE; and rook reports how many workouts and sets it added.
5. **Given** imported workouts, **When** the lifter opens progress, previous performance, or records for an exercise, **Then** the imported sets count exactly as if they had been logged in rook.
6. **Given** a file with rows rook can't read, **When** the lifter confirms, **Then** the readable rows are imported, and the skipped rows are the ones the preview listed. A workout whose every row was rejected is not created.
7. **Given** a file that is neither a Hevy nor a Strong CSV (wrong header, not text, or too large), **When** the lifter opens it, **Then** rook says why it can't import it and changes nothing.

---

### User Story 2 - Match Hevy's exercises to rook's (Priority: P1)

Hevy names exercises in the same "Name (Equipment)" style as Strong ("Bench Press (Barbell)"). rook matches each name it knows to the same exercise in its library, so imported history joins what the lifter logs in rook from then on. For each name it doesn't know, the lifter can pick an existing exercise or let rook create one, exactly as in the Strong import.

**Why this priority**: Without matching, imported history sits under different exercises from new workouts, and progress, previous performance and records split in two.

**Independent Test**: With a synthetic file using Hevy's names for common built-in exercises, one name matching a user exercise, and two unknown names, check that the preview matches each known name to the right exercise, lets the lifter change any match, and creates new exercises only for names left unmatched.

**Acceptance Scenarios**:

1. **Given** a Hevy exercise name for a movement in rook's library, **When** the preview lists it, **Then** it is matched to that exercise.
2. **Given** a name that exactly matches an exercise the lifter created in rook, **When** the preview lists it, **Then** it is matched to that exercise, ahead of any library match.
3. **Given** a name rook doesn't recognize, **When** the preview lists it, **Then** it is marked unmatched, and by default the import creates an exercise with that name and a measure that fits the file's values for it.
4. **Given** any listed name, **When** the lifter picks a different exercise or chooses to create one, **Then** the preview and the import follow that choice, with the same measure-fit checks as the Strong import.
5. **Given** a second import later from a newer Hevy export, **When** names were matched or created in the first import, **Then** they match the same exercises again.

---

### User Story 3 - Import again without duplicates (Priority: P1)

Hevy exports the full history each time. The lifter imports a newer export months later, or opens the same file twice. rook adds only the workouts it hasn't imported before. A lifter who moved from Strong to Hevy may have their Strong workouts inside their Hevy export too; D2 decides how rook treats those when the Strong file was imported as well.

**Why this priority**: Duplicate history would corrupt progress, records and previous performance.

**Independent Test**: Import a synthetic Hevy file; import it again and check the preview reports everything as already imported and that confirming adds nothing. Then import a longer file that contains the first plus new workouts, and check only the new ones are added. Then import a Strong file and a Hevy file that share some workouts, in both orders, and check the outcome D2 chose.

**Acceptance Scenarios**:

1. **Given** a Hevy file already imported, **When** the lifter opens it again, **Then** the preview says every workout was already imported, and confirming adds nothing.
2. **Given** a newer export that contains earlier imported workouts plus new ones, **When** the lifter imports it, **Then** only the new workouts are added, and the preview counts the skipped ones.
3. **Given** a workout already imported that was changed in Hevy afterwards, **When** the newer export is imported, **Then** it is skipped and listed as changed since import, as for Strong (spec 012, D3).
4. **Given** the lifter restored an encrypted backup made after an import, **When** they import the same file again, **Then** nothing is duplicated.
5. **Given** a Hevy workout that is the same session as a workout already imported from Strong (or the reverse), **When** the file is previewed, **Then** the outcome follows D2, and the preview says which workouts it affects.

---

### User Story 4 - Undo a Hevy import (Priority: P2)

The lifter matched exercises badly or changed their mind. They open the list of imports, see each one's date, source (Strong or Hevy), and how many workouts it added, and remove it. rook returns to how it was before that import, as spec 012 defines.

**Why this priority**: It makes a wrong import cheap to fix. The acceptance criteria require the same batch removal as the Strong import.

**Independent Test**: Record a synthetic library's archive, import a Hevy file, remove the import, and check the archive matches the recorded one (apart from the import list itself), including exercises the import created. Then import a Strong file and a Hevy file and remove one, checking the other is unchanged.

**Acceptance Scenarios**:

1. **Given** past imports from both sources, **When** the lifter opens the import list, **Then** each shows its source, when it was made, and how many workouts and exercises it added.
2. **Given** a Hevy import, **When** the lifter removes it after confirming, **Then** its workouts and created exercises are removed exactly as for a Strong import (spec 012, D2), and imports from either source are otherwise unchanged.

### Edge Cases

- **Untrusted file**: the same as Strong: a huge, binary or non-UTF-8 file, a byte-order mark, mixed line endings, unbalanced quotes, a row with too many or too few values, or an extremely long value. rook reads it within the same fixed limits, reports a bad row by its line number, refuses an unreadable file with a reason, and never crashes or freezes.
- **Units**: Hevy names the unit in each column's header (`weight_kg` or `weight_lbs`; `distance_km` or `distance_miles`), and the two can differ in one file (pounds with kilometres). rook reads each column in its own unit and stores each value with the unit it was read in.
- **Dates**: Hevy writes start and end times with an English month name and no time zone (for example `5 Jan 2026, 17:00`). rook reads them as local times in the phone's time zone, as for Strong. Other date forms found in Hevy exports (research in the plan) are read when their meaning is certain; otherwise the row is listed as unreadable.
- **Workout length**: a workout lasts from its start to its end time. A missing end, or an end at or before the start, gives a workout lasting one minute; a workout over 24 hours, in the future, or before 1970 is rejected and listed, as for Strong.
- **Set types**: `warmup`, `dropset` and `failure` become warm-up, drop and failure sets; `normal` becomes a working set; any other value becomes a working set with a warning.
- **Supersets**: rook doesn't have supersets yet (#39). Exercises in a Hevy superset are imported in file order as separate exercises, and the preview says supersets weren't kept.
- **Notes**: `description` becomes the workout note and `exercise_notes` the exercise's note in that workout; Hevy's CSV has no set notes. Notes and names longer than rook allows are shortened, and the preview says so.
- **Values rook can't store**: negative reps, a weight or RPE out of range, a set with no weight, reps, distance or time, a workout over rook's limits (50 exercises, 100 sets per exercise). The row or workout is listed with its reason, as for Strong.
- **A file from either app**: the one **Import workouts** row recognizes the file by its header (D1 = A), so a file is never read with the other app's rules.
- **Overlap with rook's own workouts**: an imported workout overlapping a workout the lifter logged in rook is still imported; the import never changes or merges existing workouts.
- **Workout in progress**: importing leaves a workout in progress untouched.
- **Large history**: ten years of daily training. The preview and import finish within SC-002, with progress shown and the app responsive.
- **Interruption and full storage**: as for Strong: each import and removal is all-or-nothing, and a full disk changes nothing.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST let the lifter choose a Hevy workout CSV on the phone and import its completed sets as finished workouts, offline, with no account or network.
- **FR-002**: The Hevy import MUST use the Strong import's preview, confirmation, exercise matching, batch and removal (spec 012, FR-002, FR-003, FR-005, FR-008 to FR-014, FR-017 to FR-021), so everything that holds for a Strong import holds for a Hevy import unless this spec says otherwise.
- **FR-003**: rook MUST recognize Hevy's workout export by its header: `title`, `start_time`, `end_time`, `exercise_title`, `set_type`, and at least one of the weight, reps, distance or duration columns, in any order and ignoring case. Other Hevy columns are optional; columns rook doesn't read are listed on the preview and ignored.
- **FR-004**: rook MUST read weights in the unit named in the weight column's header and distances in the unit named in the distance column's header, independently, without asking, and MUST store each value with the unit it was read in as its entered unit. The preview MUST show the file's units.
- **FR-005**: Rows with the same `start_time` and `title` MUST form one finished workout, starting at `start_time` and finishing at `end_time` (see Edge Cases, "Workout length"), with `description` as its note and its exercises and sets in file order.
- **FR-006**: Consecutive rows with the same `exercise_title` in a workout MUST form one exercise in that workout, keeping the name as written and taking `exercise_notes` as its note.
- **FR-007**: Each set MUST keep its kind from `set_type` (see Edge Cases), its weight, reps, distance and time as the exercise's measure allows, and its RPE as RPE effort. Imported sets MUST be marked complete.
- **FR-008**: rook MUST match Hevy's exercise names to rook's library as well as it matches Strong's. Where Hevy's name for a library movement differs from Strong's, the library MUST recognize Hevy's name too.
- **FR-009**: rook MUST recognize a Hevy workout it imported before by its start time as written in the file and its title, with a digest of its rows to tell whether it changed, as spec 012 does for Strong (ADR 0006, as amended 2026-12-31). A Hevy workout already imported MUST NOT be added again, including after a restore or after it was deleted in rook; one changed since is skipped and listed.
- **FR-010**: Workouts that appear in both a Strong import and a Hevy import MUST be handled as D2 decides.
- **FR-011**: Every Hevy import MUST be recorded as a batch whose source is Hevy. The import list MUST show each batch's source, and removing a batch from either source MUST leave the other source's batches unchanged.
- **FR-012**: rook MUST refuse, with a reason, a file whose header isn't a recognized Hevy or Strong layout, and a file with no importable rows. A file MUST be read as the layout its header shows, never as another.
- **FR-013**: The Hevy reader MUST be tested against synthetic fixture files covering every column, unit combination, set type and edge case listed above, and MUST be fuzzed like the Strong reader.
- **FR-014**: The lifter MUST be able to reach the Hevy import from **Settings › Your data**, as D1 decides, with accessible native controls, every step possible with VoiceOver and Dynamic Type.
- **FR-015**: Reading, validating, matching, fingerprinting and building workouts from a Hevy file MUST happen in rook's shared core, so the app only picks the file, presents the preview, and passes the lifter's choices.
- **FR-016**: The documentation of importing ([CSV import](../../docs/csv-import.md)) MUST describe the Hevy layout, how each column is read, and what isn't imported.

### Key Entities

- **Hevy CSV**: Hevy's workout export: one row per set, with the columns `title`, `start_time`, `end_time`, `description`, `exercise_title`, `superset_id`, `exercise_notes`, `set_index`, `set_type`, `weight_kg` or `weight_lbs`, `reps`, `distance_km` or `distance_miles`, `duration_seconds`, `rpe`; times without a time zone. Untrusted input. The plan's research confirms the exact value formats.
- **Import source**: where an import came from: Strong, or now Hevy. Shown in the import list and kept with each batch.
- **Import preview, exercise match, import batch, import fingerprint**: as spec 012 defines them, unchanged apart from the source.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A lifter can go from Settings to a confirmed import of a typical Hevy export in under two minutes, if every exercise name is matched automatically.
- **SC-002**: For a synthetic Hevy file of 1,000 workouts and 30,000 sets, the preview appears in under 5 seconds and the import completes in under 10 seconds in a release build on the CI Mac (Apple Silicon), with the app responsive.
- **SC-003**: In tests, 100% of cancelled imports and 100% of interrupted Hevy imports and removals leave rook's data identical to before.
- **SC-004**: Importing the same Hevy file a second time adds 0 workouts and 0 sets in 100% of tests.
- **SC-005**: Removing a Hevy batch restores the archive to its state before that import, apart from records spec 012's D2 keeps, in 100% of tests.
- **SC-006**: Hevy's names for at least 90% of the library movements Hevy also offers match automatically, in a fixture of Hevy's exercise names.
- **SC-007**: Every value in the synthetic Hevy fixtures (each column, unit combination and set type) appears in rook after import exactly as the fixture states it, converted only where rook stores a different unit.
- **SC-008**: Fuzzed and malformed inputs never crash rook or exceed the fixed limits; each is refused with a reason or previewed with its bad rows listed.

## Assumptions

- Hevy's workout export layout (see Key Entities) rests on public descriptions and other apps' importers: [Gym Log's guide](https://gymlog.info/analyze/hevy-workout-data/) and [openweight's converter issue](https://github.com/radupana/openweight/issues/74) list the same 14 columns. The plan's research confirms value formats (dates, decimals, set types, RPE, empty values) and is checked against a real Hevy export when one is available; the repository holds only synthetic fixtures.
- Hevy's times hold no time zone; they are read as local times in the phone's time zone at import, the same rule as for Strong.
- `end_time` minus `start_time` is the workout's length, with no pauses.
- `set_index` only numbers sets within an exercise; rook keeps file order, as for Strong.
- Hevy's names for library movements largely match Strong's "Name (Equipment)" names that spec 012 added as aliases; any that differ are added as aliases written for rook.
- Hevy's CSV holds only performed workouts: routines, folders, body measurements and settings aren't in it.
- The Hevy import reuses the Strong import's screens, limits (32 MB, 250,000 rows) and rules; only reading the file and the source differ.
- rook doesn't export Hevy's layout, so there is no round trip to test; rook's Strong CSV export stays the format other apps, Hevy included, read.
- kafkade-core doesn't specify importing app data; this is rook's own feature and isn't paused for it.

## Traceability *(mandatory)*

- **Release requirements**: R-24 (this feature); R-23 (the Strong import it reuses); R-19 (records recompute after imports); N-01 (works offline); N-03 (privacy); N-04 (versioned, data-preserving archive change); N-05 (rules in Rust); N-08 (accessible native controls).
- **Issue**: #34 (depends on #33, closed by spec 012)
- **Related ADRs**: [ADR 0006](../../docs/adr/0006-data-interchange-formats.md) (import: Strong first, then Hevy; additive, previewed, mapping, source tag and batch ID, fingerprint); [ADR 0004](../../docs/adr/0004-exercise-catalog-and-identity.md) (aliases map external names to library exercises).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Settings › Your data | **Import from Strong** and **Imported history**; no Hevy import. | `apple/Rook/BackupsSettings.swift` (`import-strong`), `apple/Rook/ImportStrong.swift` |
| Import reader | Reads Strong's three layouts by header; any other header is refused: "This isn't a Strong export: its first line isn't a Strong header." | `crates/rook-core/src/import.rs` (`plan_strong_import`), [docs/csv-import.md](../../docs/csv-import.md) |
| Import source | One source, Strong: "Only Strong exists in archive version 12." Duplicates are checked against batches of the same source. | `crates/rook-core/src/lib.rs` (`ImportSource`), `crates/rook-core/src/import.rs` (batches filtered by `ImportSource::Strong`) |
| Archive | Version 12 holds `imports` with `source: "strong"` and `import_batch` on workouts and exercises; unknown values are refused. | [docs/archive-format.md](../../docs/archive-format.md) (Import batch, version history) |
| Exercise library | Includes aliases in Strong's `Name (Equipment)` style; matching ignores case, spacing and punctuation. | `crates/rook-core/data/exercises.json`, `crates/rook-core/src/import.rs` (`strong_pattern_names_match_library_movements`) |
| Workout model | A workout note (2,000), an exercise note per workout exercise (1,000), a set note (500); no supersets (#39). | [docs/archive-format.md](../../docs/archive-format.md) (Workout, Workout exercise, Set) |
| kafkade-core | Covers storage, keys, backup and sync; nothing on importing app data. | kafkade-core `docs/` (as spec 012 found, 2026-12-31) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: A new import source value, Hevy, on import batches. Archive version 12 admits only Strong, so the archive moves to version 13, with a migration from 12 that changes nothing else, round-trip tests, and a version-history entry in `docs/archive-format.md`. The library gains migration step 3, which changes no structure but marks the library, so an older rook refuses it as made by a newer version instead of failing to read a Hevy import (plan decision P1). Existing data is unchanged. A backup or library holding a Hevy import can't be opened by an older rook; the release notes must call this out.
- **Encryption, keys, and secrets**: Imported data is stored in the encrypted database like any other. The chosen file is plaintext the lifter already has; rook reads it in memory, writes nothing from it outside the database, and keeps no copy. No keys are involved.
- **Interruption and recovery**: As for Strong: the preview writes nothing; import and batch removal are each one transaction; a wrong import is undone by removing its batch.
- **Privacy**: Workout contents, exercise names, the file name, and row values never appear in logs or diagnostics. Error messages show line numbers and reasons, on screen only. No network is used.

## Out of scope

- Supersets (#39): Hevy's superset groups aren't kept.
- Hevy's measurements export, routines, folders and settings; JSON archive import; GPX/TCX/FIT (#79); Apple Health (#86); other apps' formats.
- Exporting in Hevy's layout.
- Matching imported workouts against workouts logged in rook, merging them, or updating a workout changed in Hevy since import (spec 012, D3).
- Changes to the Strong import's behavior, other than what D1 and D2 decide.
- Changing the encrypted backup format or kafkade-core.

## Decisions

### D1: How the lifter starts a Hevy import

Today **Settings › Your data** has **Import from Strong**. Hevy needs a way in, and its instructions differ (where to find the export in each app).

- **Options**: A: one **Import workouts** row that opens the file picker and recognizes a Strong or Hevy file by its header, with export instructions for both apps on the screen; the preview names the file's app. Nothing to pick, and a file can't be opened in the wrong import. B: a second row, **Import from Hevy**, beside **Import from Strong**, each with its own instructions, each refusing the other app's file with a message naming the right row. Clearest for someone following one app's steps, at the cost of another row and a wrong-row failure. C: B's two rows, but each accepts either app's file and says which it found.
- **Recommendation**: A. It removes a choice the lifter could get wrong, and the same one row takes further formats later. Rendered mockups of A and B were shown to the maintainer with this spec.
- **Status**: Decided 2027-01-01: A (the recommendation)

### D2: Workouts imported from both Strong and Hevy

Hevy imports Strong's CSV, so a lifter who moved from Strong to Hevy has their Strong workouts in their Hevy export too. If they import both files into rook, each workout would appear twice, splitting progress, records and previous performance. Spec 012's duplicate check only compares imports of the same source.

- **Options**: A: compare sources too: skip a workout whose start time (to the minute) and name match a workout already imported from the other source, and list it on the preview as "already imported from Strong" (or Hevy). Protects history by default; two different sessions sharing a name and start minute can't happen in practice. B: compare only within a source, as today; the preview says nothing, and the lifter removes one batch if both were imported. Simplest, but duplicates are likely for exactly the lifters this feature serves. C: A's matching, but the preview lists them and lets the lifter choose to import them anyway.
- **Recommendation**: A. It keeps imports additive and duplicate-free without a new choice on the preview. Removing the batch that holds a workout's first copy doesn't bring back the skipped copy; re-importing the other file then adds it.
- **Status**: Decided 2027-01-01: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Spec | Maintainer accepted the spec and chose D1 = A, D2 = A. |
| 2027-01-01 | Spec revision | After `/speckit-analyze`, the maintainer approved aligning the spec with the approved plan: the data section names migration step 3 (plan decision P1), the file-from-either-app edge case states D1 = A's outcome, and unknown set types warn. Scope unchanged. |
