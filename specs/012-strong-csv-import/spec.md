# Feature Specification: Import Strong CSV

**Feature Branch**: `012-strong-csv-import`

**Created**: 2026-12-31

**Status**: Accepted 2026-12-31; implemented 2026-12-31 (#175); quickstart 3–6 by hand deferred to kafkade/kafkade-core#64

**Input**: User description: issue #33 "Import Strong CSV" (Alpha step 20, release requirement R-23). Switching from Strong should not cost years of history. Additive import with dry-run preview, source-unit prompt, exercise mapping via aliases, per-row errors, duplicate fingerprinting, and import batches that can be removed. Treat files as untrusted; bounded size; no network. Acceptance: preview before any write; the unit prompt applies to all weights; re-importing the same file adds nothing; batch removal restores the prior state.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Bring my Strong history into rook (Priority: P1)

The lifter exports their history from Strong as a CSV and opens it in rook. Before anything is saved, rook shows what it found: how many workouts and sets, the date range, which exercises it recognized, which it didn't, and any rows it can't read, each with its line number. The lifter says which unit the file's weights are in, checks the exercises, and confirms. Their Strong workouts appear in History, and their progress, previous performance and records include them.

**Why this priority**: Switching apps is the most common barrier to adoption (ADR 0006). Without this, the lifter starts from zero and loses years of progress.

**Independent Test**: With a synthetic Strong CSV covering every set marker, measure, notes, RPE, a multi-hour workout, quoted text with commas and line breaks, and a few invalid rows, open the import, check the preview's counts and listed errors against the file, choose a unit, confirm, and compare History, progress charts and records with the file's contents.

**Acceptance Scenarios**:

1. **Given** a Strong CSV, **When** the lifter opens it, **Then** rook shows a preview (workouts, sets, date range, recognized and unrecognized exercises, rows it can't read with line numbers and a reason) and nothing in rook's data has changed.
2. **Given** the preview, **When** the lifter cancels at any point before confirming, **Then** rook's data is exactly as before.
3. **Given** a file that doesn't state its units, **When** the lifter chooses them (kilograms and km, or pounds and miles), **Then** every weight and distance in the import is read in that choice, and the preview shows values in it before they confirm. **Given** a file that states its units, **Then** the preview shows them and doesn't ask.
4. **Given** the lifter confirms, **When** the import finishes, **Then** each Strong workout is a finished workout in History with its name, start time, duration, exercises in order, sets with their kind, values, RPE and notes, and its workout note; and rook reports how many workouts and sets it added.
5. **Given** imported workouts, **When** the lifter opens progress, previous performance, or records for an exercise, **Then** the imported sets count exactly as if they had been logged in rook.
6. **Given** a file with rows rook can't read, **When** the lifter confirms, **Then** the readable rows are imported, and the skipped rows are the ones the preview listed. A workout whose every row was rejected is not created.
7. **Given** a file that isn't a Strong CSV (wrong header, not text, or too large), **When** the lifter opens it, **Then** rook says why it can't import it and changes nothing.

---

### User Story 2 - Match Strong's exercises to rook's (Priority: P1)

Strong names exercises its own way ("Bench Press (Barbell)"). rook matches each name it knows to the same exercise in its library, so imported history joins the history the lifter logs in rook from then on. For each name it doesn't know, the lifter can pick an existing exercise or let rook create one.

**Why this priority**: Without matching, imported history sits under different exercises from new workouts, and progress, previous performance and records split in two.

**Independent Test**: With a synthetic file using Strong's names for common built-in exercises, one name matching a user exercise, and two unknown names, check that the preview matches each known name to the right exercise, lets the lifter change any match, and creates new exercises only for names left unmatched.

**Acceptance Scenarios**:

1. **Given** a Strong exercise name for a movement in rook's library, **When** the preview lists it, **Then** it is matched to that exercise.
2. **Given** a name that exactly matches an exercise the lifter created in rook, **When** the preview lists it, **Then** it is matched to that exercise, ahead of any library match.
3. **Given** a name rook doesn't recognize, **When** the preview lists it, **Then** it is marked unmatched, and by default the import creates an exercise with that name and a measure that fits the file's values for it.
4. **Given** any listed name, matched or not, **When** the lifter picks a different exercise by searching rook's exercises, **Then** all that name's rows use the chosen exercise, and no exercise is created for it.
5. **Given** a chosen exercise whose measure can't hold the rows' values (for example, distance rows matched to a weight-and-reps exercise), **When** the preview updates, **Then** it shows that mismatch before the lifter confirms, and the lifter can choose another exercise.
6. **Given** a second import later from a newer Strong export, **When** names were matched or created in the first import, **Then** they match the same exercises again.

---

### User Story 3 - Import again without duplicates (Priority: P1)

Strong exports the full history each time. The lifter imports a newer export months later, or opens the same file twice by mistake. rook adds only the workouts it hasn't imported before.

**Why this priority**: The acceptance criteria require it, and duplicate history would corrupt progress, records and previous performance.

**Independent Test**: Import a synthetic file; import it again and check the preview reports everything as already imported and that confirming adds nothing. Then import a longer file that contains the first plus new workouts, and check only the new ones are added.

**Acceptance Scenarios**:

1. **Given** a file already imported, **When** the lifter opens it again, **Then** the preview says every workout was already imported, and confirming adds nothing.
2. **Given** a newer export that contains earlier imported workouts plus new ones, **When** the lifter imports it, **Then** only the new workouts are added, and the preview counts the skipped ones.
3. **Given** a workout already imported that was changed in Strong afterwards, **When** the newer export is imported, **Then** the outcome follows D3, and the preview says which workouts it affects.
4. **Given** the same row (same workout, exercise and set order) appears twice within one file, **When** it is imported, **Then** it is added once and the preview lists the repeat.
5. **Given** the lifter restored an encrypted backup made after an import, **When** they import the same file again, **Then** nothing is duplicated.

---

### User Story 4 - Undo an import (Priority: P2)

The lifter chose the wrong unit, matched exercises badly, or changed their mind. They open the list of imports, see each one's date, source, and how many workouts it added, and remove it. rook returns to how it was before that import.

**Why this priority**: It makes a wrong import cheap to fix, which makes importing safe to try. The acceptance criteria require it; it can ship after Stories 1–3 work.

**Independent Test**: Record a synthetic library's archive, import a file, remove the import, and check the archive matches the recorded one (apart from the import list itself), including exercises the import created.

**Acceptance Scenarios**:

1. **Given** past imports, **When** the lifter opens the import list, **Then** each shows when it was made, its source (Strong), and how many workouts and exercises it added.
2. **Given** an import, **When** the lifter chooses to remove it, **Then** rook asks for confirmation, stating how many workouts will be deleted.
3. **Given** they confirm, **When** removal finishes, **Then** every workout the import added is gone, and every exercise it created is gone unless D2 keeps it; progress, previous performance and records no longer include those workouts.
4. **Given** an import's workouts were edited in rook after import, **When** the lifter removes it, **Then** the outcome follows D2, and the confirmation says so before anything changes.
5. **Given** two imports, **When** the lifter removes the earlier one, **Then** the later one's workouts are unchanged.

### Edge Cases

- **Untrusted file**: a file that is huge, binary, not UTF-8, has a byte-order mark, mixed line endings, unbalanced quotes, a row with too many or too few columns, or a value that is extremely long. rook reads it within fixed limits of size and row count, reports a bad row by its line number, refuses an unreadable file with a reason, and never crashes or freezes.
- **Layouts**: Strong writes three layouts: no units (comma-separated, `Weight`, `Distance`, `Duration` such as `1h 5m`); metric (semicolon-separated and quoted, `Workout #`, `Duration (sec)`, `Weight (kg)`, `Distance (meters)`); and a unit on each row (`Weight Unit`, `Distance Unit`, `Workout Duration`). rook recognizes each by its header, asks for units only for the first, and skips `Rest Timer` rows, which aren't sets.
- **rook's own Strong CSV**: a file exported by rook (spec 011) imports with the same values it was exported with.
- **Locale**: dates are read in Strong's formats with no time zone; rook reads them as local time in the phone's current time zone. Numbers may use `.` or, where research confirms Strong writes them so, `,` for decimals.
- **Values rook can't store**: negative reps, a weight or RPE out of range, a set marker rook doesn't know, a workout over rook's limits (50 exercises, 100 sets per exercise), notes longer than rook's limits. The row or workout is listed in the preview with its reason; notes over the limit are shortened and listed as a warning rather than dropping the set.
- **Empty or useless rows**: a set with no weight, reps, distance or time; a workout with no sets left. Skipped and counted.
- **Overlap with rook's own workouts**: an imported workout overlapping a workout the lifter logged in rook is still imported; the import never changes or merges existing workouts.
- **Workout in progress**: importing while a workout is in progress leaves it untouched.
- **Large history**: ten years of daily training. The preview and import finish within SC-002, with progress shown and the app responsive.
- **Interruption**: the app is suspended, closed, or the phone dies during import or removal. Each is all-or-nothing: rook's data is either as before or fully updated, never partly.
- **Storage full**: rook says so and changes nothing.
- **Durations**: a missing or zero duration gives a workout that ends when it starts plus one minute; a duration over 24 hours rejects the workout, which is listed.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST let the lifter choose a Strong CSV file on the phone and import its completed sets as finished workouts, offline, with no account or network.
- **FR-002**: Before writing anything, rook MUST show a preview of the import: workouts and sets to add, the date range, workouts already imported and skipped, each distinct exercise name with its match, exercises to be created, and each rejected row or workout with its line number and a reason.
- **FR-003**: Nothing in rook's data MAY change until the lifter confirms the preview. Cancelling at any point MUST leave rook's data unchanged.
- **FR-004**: When the file doesn't state its units, the lifter MUST choose them before confirming: kilograms with kilometres, or pounds with miles, preselecting their display unit, and every weight and distance in the import MUST be read in that choice. When the file states its units (in its header or on each row), rook MUST read each value in the unit stated and show the file's units in the preview instead of asking. Every imported weight and distance MUST be stored with the unit it was read in as its entered unit.
- **FR-005**: The import MUST be additive: it MUST never change, merge with, or delete existing workouts, routines, exercises or settings.
- **FR-006**: Each Strong workout MUST become one finished workout with the file's workout name, start time, a finish time from its duration, its workout note, and its exercises in file order, each with its sets in order.
- **FR-007**: Each set MUST keep its kind from Strong's set markers (warm-up `W`, drop `D`, failure `F`, otherwise working), its weight, reps, distance and time as the exercise's measure allows, its RPE as RPE effort, and its note. Imported sets MUST be marked complete.
- **FR-008**: rook MUST match each Strong exercise name, ignoring letter case and spacing, to an exercise the lifter created with that exact name first, then to the library exercise whose name or alias it is. The library MUST recognize Strong's names for the library movements Strong also offers.
- **FR-009**: The lifter MUST be able to change any name's match to any active exercise by searching, or choose to create a new exercise. Unmatched names MUST default to creating a user exercise with that name and a measure inferred from that name's values.
- **FR-010**: The preview MUST flag rows whose values don't fit their matched exercise's measure, and MUST not import them unless the lifter chooses a fitting exercise.
- **FR-011**: rook MUST recognize a workout it imported before by its start date and time as written in the file and its name, and MUST tell whether it changed since by a digest of its rows (ADR 0006, as amended 2026-12-31). It MUST NOT add an imported workout again, including after the database was restored from a backup or after the workout was deleted in rook; a workout whose rows changed is handled as D3 decides. Within one file, a row repeating an earlier row's workout, exercise and set number MUST be imported once and the repeat listed.
- **FR-012**: Every import MUST be recorded as a batch with its source (Strong), when it was made, and the workouts and exercises it added. Imported workouts and exercises MUST carry their batch.
- **FR-013**: The lifter MUST be able to see the list of import batches and remove one after confirming. Removal MUST delete that batch's workouts and the exercises it created, as D2 specifies, and nothing else.
- **FR-014**: Importing a batch and removing it MUST each happen all at once: interrupted or failed, rook's data MUST be as it was before.
- **FR-015**: rook MUST treat every file as untrusted: it MUST refuse files over a fixed size or row limit with a clear message, read at most that much, and reject malformed rows individually without failing the whole file.
- **FR-016**: rook MUST refuse, with a reason, a file whose header isn't a recognized Strong layout, and a file with no importable rows.
- **FR-017**: Imported data MUST follow every rule that applies to data logged in rook (names, limits, value ranges, finished workouts having a completed set); rows or workouts that break them are rejected and listed.
- **FR-018**: Progress, previous performance, exercise history and personal records MUST include imported workouts, and MUST no longer include them after their batch is removed.
- **FR-019**: rook MUST show progress within half a second of opening a file and of confirming, keep the screen responsive, and report a failure, including a full disk, without changing data.
- **FR-020**: Import batches and the marks on imported records MUST survive encrypted backup and restore, and appear in the JSON archive export.
- **FR-021**: rook MUST NOT log, keep, or send the file's contents, its name, or the import's details anywhere other than the imported records; it MUST NOT keep a copy of the file after the import is confirmed or cancelled.
- **FR-022**: Reading, validating, matching, fingerprinting and building the workouts MUST happen in rook's shared core, with tests, so the app only picks the file, presents the preview, and passes the lifter's choices.
- **FR-023**: The import and the import list MUST use accessible native controls, with every step possible with VoiceOver and Dynamic Type.

### Key Entities

- **Strong CSV**: one row per set, in one of Strong's three layouts (see Edge Cases, "Layouts"; the no-unit one is the 12 columns rook exports, [CSV export](../../docs/csv-export.md)), with dates without a time zone. Untrusted input.
- **Import preview**: what an import would add, computed without writing: counts, date range, exercise matches, duplicates, and rejected rows with line numbers and reasons.
- **Exercise match**: one distinct Strong exercise name and what it becomes: an existing exercise, or a new user exercise with an inferred measure.
- **Import batch**: one confirmed import: an ID, source (Strong), when it was made, and the workouts and exercises it added. Removing it removes those.
- **Import fingerprint**: what identifies a Strong workout already imported: its start date and time as written in the file and its name, with a digest of its rows to tell whether it changed. Kept with its import batch, so a workout deleted in rook after import isn't imported again until the batch is removed.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A lifter can go from Settings to a confirmed import of a typical Strong export in under two minutes, if every exercise name is matched automatically.
- **SC-002**: For a synthetic Strong file of 1,000 workouts and 30,000 sets, the preview appears in under 5 seconds and the import completes in under 10 seconds in a release build on the CI Mac (Apple Silicon), with the app responsive.
- **SC-003**: In tests, 100% of cancelled imports and 100% of interrupted imports and removals leave rook's data identical to before.
- **SC-004**: Importing the same file a second time adds 0 workouts and 0 sets in 100% of tests.
- **SC-005**: Removing a batch restores the archive to its state before that import, apart from records D2 keeps, in 100% of tests.
- **SC-006**: Strong's names for at least 90% of the library movements Strong also offers match automatically in a fixture built from Strong's exercise list.
- **SC-007**: A file exported by rook as Strong CSV and imported into an empty library reproduces every exported value.
- **SC-008**: Fuzzed and malformed inputs never crash rook or exceed the fixed limits; each is either refused with a reason or previewed with its bad rows listed.

## Assumptions

- Strong's three layouts (see Edge Cases; plan research R1) are the reference. Their details rest on public descriptions and other apps' importers, and are checked against a real Strong export when one is available; the repository holds only synthetic fixtures.
- Strong's CSV holds no time zone. Dates are read as local times in the phone's time zone at import, the same rule rook's export writes them with.
- Strong's `Duration` is active time; the imported workout has no pauses and finishes at its start plus that duration.
- For a file without units, one choice covers the whole file: a file mixing units can't be told apart.
- Strong's names for library movements are added as aliases in rook's library data, written for rook, so matching uses the same library data as search; ADR 0004 names the alias table for this.
- Exercises created by one import match by exact name in the next import, so no separate memory of past matches is needed.
- The import's file is chosen with the system's file picker and read once; rook keeps no copy.
- The import sits under **Settings › Your data**, beside the encrypted backup and the exports. Exact wording and layout are settled in the plan, with mockups if more than one arrangement is worth comparing.
- The same preview, matching, batch and removal flow will be reused for Hevy's CSV (#34), but Hevy's format isn't part of this feature.
- kafkade-core doesn't specify app data import; this is rook's own feature and isn't paused for it.

## Traceability *(mandatory)*

- **Release requirements**: R-23 (this feature); R-19 (records recompute after imports); N-01 (works offline); N-03 (privacy); N-04 (versioned, data-preserving archive change); N-05 (rules in Rust); N-08 (accessible native controls).
- **Issue**: #33 (depends on #17, the exercise library, and #32, the export, both closed)
- **Related ADRs**: [ADR 0006](../../docs/adr/0006-data-interchange-formats.md) (interchange, export and import: additive, previewed, unit prompt, mapping, source tag and batch ID, fingerprint); [ADR 0004](../../docs/adr/0004-exercise-catalog-and-identity.md) (exercise identity and the alias table for import); [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md) (the JSON archive stays rook's format inside the future shared backup).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Settings › Your data | Encrypted backup and restore, and **Export unencrypted copy** (Strong CSV and JSON archive). No import. | `apple/Rook/BackupsSettings.swift`, `apple/Rook/ExportData.swift` |
| CSV | Rook writes Strong's 12-column CSV; nothing reads CSV. | `crates/rook-core/src/export.rs`, [docs/csv-export.md](../../docs/csv-export.md) |
| Exercise library | 178 built-in exercises with 275 aliases (for example `Bench press`, `BB bench press`); names and aliases are unique across the library. None are in Strong's `Name (Equipment)` style. | `crates/rook-core/data/exercises.json`, `crates/rook-core/src/library.rs` (uniqueness check) |
| Name matching | Typed exercise names link to a user exercise with the same name first, then a library name; aliases don't link typed names, they serve search. | `crates/rook-core/src/lib.rs` (`typed_names_link_library_names_but_prefer_user_exercises_and_ignore_aliases`), `crates/rook-core/src/library.rs` (search) |
| Workouts | Stored as JSON bodies with start and finish times; no source, batch or fingerprint fields. | `crates/rook-db/src/library.rs` (`INITIAL_SCHEMA`), [docs/archive-format.md](../../docs/archive-format.md) (Workout) |
| Archive | Version 11; unknown fields and newer versions are refused; validation limits 50 exercises per workout, 100 sets per exercise, notes 500/1,000/2,000 characters. | `crates/rook-core/src/lib.rs` (`ARCHIVE_VERSION`, `MAX_*`), [docs/archive-format.md](../../docs/archive-format.md) |
| kafkade-core | Covers storage, keys, backup and sync; nothing on importing app data. | kafkade-core `docs/` (searched 2026-12-31) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: New: import batches, and a batch mark and fingerprint on imported workouts and exercises (D1 decides where they live). This changes the database and, under D1's recommendation, bumps the archive to version 12 with a migration from 11, round-trip tests, and a version-history entry in `docs/archive-format.md`. Existing data is unchanged; older archives read as having no imports. A backup with imports can't be restored by an older rook, which the release notes must call out.
- **Encryption, keys, and secrets**: Imported data is stored in the encrypted database like any other. The chosen file is plaintext the lifter already has; rook reads it in place, writes nothing from it outside the database, and keeps no copy. No keys are involved.
- **Interruption and recovery**: The preview writes nothing. Import and batch removal are each one transaction: interrupted, rook's data is as before and the lifter repeats the step. A wrong import is undone by removing its batch.
- **Privacy**: Workout contents, exercise names, the file name, and row values never appear in logs or diagnostics. Error messages show line numbers and reasons, on screen only. No network is used.

## Out of scope

- Hevy CSV (#34), JSON archive import, GPX/TCX/FIT (#79), Apple Health (#86), and other apps' formats.
- Importing routines, folders, settings, or body measurements; Strong's CSV holds only performed sets.
- Merging imported workouts into existing rook workouts, or editing several imported workouts at once.
- Choosing which workouts or dates to import from a file; the lifter can remove a batch and reimport.
- Remembering past matches beyond the exercises an import created.
- Changing the CSV export, the encrypted backup format, or kafkade-core.

## Decisions

### D1: Where import batches and fingerprints are kept

Batch removal and duplicate detection need to know which records came from which import. If that lives only in the device database, a restored backup forgets it: re-importing would duplicate, and the batch couldn't be removed.

- **Options**: A: keep batches and the marks on imported workouts and exercises in the archive (version 12), so they travel with backups and the JSON export. B: keep them only in the device database; simpler, no archive change, but lost on restore, and a later import duplicates restored workouts. C: keep the fingerprint on workouts in the archive (so duplicates are caught after restore) but the batch list only on the device.
- **Recommendation**: A. Both acceptance criteria then hold after a restore, and the JSON export stays a complete record. The cost is an archive version bump, which the project already handles routinely.
- **Status**: Decided 2026-12-31: A (the recommendation)

### D2: What removing a batch does with things changed after import

"Batch removal restores prior state" is exact only if nothing touched the batch's records since. The lifter may have edited an imported workout, or used an exercise the import created in a routine or a new workout.

- **Options**: A: remove every workout from the batch, edited or not, with the confirmation stating how many were edited; keep any exercise the import created that a routine or non-imported workout now uses, and say so. B: refuse to remove a batch that has edited workouts or used exercises until the lifter deletes them. C: remove everything, including created exercises, and the routines' and workouts' references to them.
- **Recommendation**: A. The batch's own data is removed in full, and nothing the lifter built afterwards is lost or left pointing at a missing exercise. B makes removal hard when it's most needed; C damages the lifter's own work.
- **Status**: Decided 2026-12-31: A (the recommendation)

### D3: A previously imported workout changed in Strong since

Strong exports full history each time. If the lifter edited a workout in Strong after importing it (added a set, fixed a weight), the newer export's version differs from the imported one.

- **Options**: A: treat a workout with the same start time and name as already imported and skip it whole; the preview lists it as "changed since import, not updated". B: import its new rows as a separate workout; keeps the rows, but splits one session into two. C: update the imported workout to the file's version; most accurate, but the import then changes existing data, against "additive" (ADR 0006), and an earlier batch's removal no longer restores its own state.
- **Recommendation**: A. It keeps imports additive and batches independent; to take the newer version, the lifter removes the earlier batch and reimports.
- **Status**: Decided 2026-12-31: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Spec | Maintainer accepted the spec and chose D1 = A, D2 = A, D3 = A. |
| 2026-12-31 | Spec revision | During planning, research found three Strong layouts. Maintainer chose to import all three and ask for units only when the file has none (FR-004, Edge Cases, Assumptions, User Story 1 scenario 3 updated). |
| 2026-12-31 | Spec revision | After `/speckit-analyze`, the maintainer approved aligning wording with the approved design: Key Entities (Strong CSV, Import fingerprint), FR-011 (workout key and digest kept in the batch), and the 24-hour duration limit. Scope unchanged. |
