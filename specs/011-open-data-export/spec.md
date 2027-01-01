# Feature Specification: Open data export

**Feature Branch**: `011-open-data-export`

**Created**: 2026-12-31

**Status**: Accepted 2026-12-31; implemented 2026-12-31 (#173); quickstart 3 and 5 by hand deferred to kafkade/kafkade-core#64

**Input**: User description: issue #32 "Documented JSON archive and Strong-compatible CSV export" (Alpha step 18, release requirement R-22). Data ownership requires an open, documented way to take data out. Document the archive in `docs/`; add plaintext JSON and Strong-compatible CSV exports. Plaintext exports are explicit, with a clear unencrypted warning; encrypted backup remains the default. Acceptance: schema documentation with version history; CSV matches the 12-column Strong layout exactly; a warning is shown before any plaintext export.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Take my training history to another app (Priority: P1)

The lifter wants to try another tracker, or keep a copy they can open in a spreadsheet. They export their completed workouts as a Strong-compatible CSV, read the warning that the file isn't encrypted, confirm, and save or send the file. Apps that import Strong's CSV can read it.

**Why this priority**: Leaving must be as easy as arriving (ADR 0006). The Strong CSV is the format other trackers and spreadsheets accept.

**Independent Test**: With synthetic workouts covering each measure type, set kind, both units, notes, and a paused workout, export the CSV. Confirm the header and column order match Strong's 12 columns exactly, each completed set is one row, and the values match the history screens. Import the file into a spreadsheet and, where available, an app that imports Strong CSVs.

**Acceptance Scenarios**:

1. **Given** completed workouts, **When** the lifter chooses the CSV export, **Then** rook shows the unencrypted warning before any file exists, and nothing is written if they cancel.
2. **Given** the lifter confirms, **When** the file is produced, **Then** its first line is exactly Strong's header, `Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE` (commas without spaces), byte for byte with no byte-order mark, and each completed set of each completed workout is one row.
3. **Given** the export, **When** the lifter looks at the file name and the screen before saving, **Then** both state the units the file uses (D2).
4. **Given** a workout edited after it was finished, **When** it is exported, **Then** the row values are the edited ones.
5. **Given** a workout in progress, **When** the lifter exports CSV, **Then** that workout is not included, and nothing about it changes.
6. **Given** no completed workouts, **When** the lifter opens the CSV export, **Then** rook says there is nothing to export instead of producing an empty file.

---

### User Story 2 - Keep a complete, readable copy of everything (Priority: P1)

The lifter wants everything rook holds in an open format they or a program can read without rook: routines and their folders, exercises they created, every workout with its sets, notes and pauses, and their settings. They export the JSON archive, confirm the warning, and save it.

**Why this priority**: It is the only lossless way out, and it is what a future import, a script, or another tool can rely on.

**Independent Test**: Export the JSON archive from a synthetic library, then check it against the published schema documentation: every field present is documented, and the records match the app. Confirm it holds the same records as an encrypted backup made at the same moment.

**Acceptance Scenarios**:

1. **Given** the lifter chooses the JSON export, **When** rook asks for confirmation, **Then** it shows the same unencrypted warning as for CSV, and nothing is written if they cancel.
2. **Given** they confirm, **When** the file is produced, **Then** it is the same versioned archive that an encrypted backup contains, unencrypted, and it states its archive version.
3. **Given** the file, **When** a reader follows the schema documentation, **Then** they can interpret every field, including units, times, identifiers, and the values each enumeration may take, without reading rook's source code.
4. **Given** routines that use built-in library exercises, **When** a reader looks them up, **Then** the documentation tells them where to find each built-in exercise's name by its ID.

---

### User Story 3 - Understand the archive format and its history (Priority: P2)

A person writing their own tool, or a future rook version, reads one document that describes the archive and how it changed from version 1 to today.

**Why this priority**: The acceptance criteria require it, and it makes Stories 1 and 2 trustworthy. It doesn't change the app.

**Independent Test**: Review the document against the current archive model and the restore code: every field and version listed, no field missing.

**Acceptance Scenarios**:

1. **Given** the documentation, **When** a reader looks up any archive version from 1 to the current one, **Then** it says what that version added or changed, and how rook reads older versions today.
2. **Given** the CSV export, **When** a reader looks up how a rook set becomes a CSV row, **Then** the documentation lists every column, its format, and what from rook doesn't fit Strong's layout and is left out or folded into another column.

### Edge Cases

- **Locale**: a device set to a language or region that writes decimals with a comma or dates differently. The CSV and JSON use one fixed format regardless of the device's settings, so the same data always gives the same file.
- **Text that breaks CSV**: exercise names or notes with commas, quotes, line breaks, or leading `=`, `+`, `-` or `@`. Each value stays in its column, and a spreadsheet must not run a value as a formula.
- **Measures Strong's layout doesn't have**: assisted bodyweight, added load, time-only and distance sets, and entered units. The CSV places each in Strong's columns as documented, and the JSON keeps the full detail.
- **Set kinds and effort**: warm-up, drop and failure sets, and effort recorded as RIR rather than RPE. The CSV follows Strong's conventions where it has one and the documentation says what is lost; the JSON keeps them.
- **Large history**: years of workouts. The export finishes without making the app unusable, and the lifter sees that it is working.
- **Interruption**: the app is suspended or closed while the file is being made or shared. No partial file is left inside rook, and rook's own data is unchanged.
- **Sharing cancelled or failed**: the lifter dismisses the save or share options. rook removes its own temporary copy, as when sharing succeeds.
- **Storage full**: rook can't write the file. It says so, and nothing else changes.
- **Workout with a pause, or an edited duration**: the CSV's Duration is the active time shown in history, excluding pauses.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST offer two plaintext exports, the JSON archive and a Strong-compatible CSV, separate from the encrypted backup, which stays the first and default way to save data.
- **FR-002**: Before producing either plaintext file, rook MUST warn every time, in plain words, that the file is not encrypted and anyone who has it can read the workouts in it, and MUST ask the lifter to confirm. Cancelling MUST leave no file.
- **FR-003**: rook MUST never produce a plaintext export automatically, on a schedule, or as a default choice.
- **FR-004**: Neither export MAY contain the database key, a backup passphrase, or any other key material.
- **FR-005**: After the lifter saves or shares a plaintext file, or cancels, rook MUST remove any temporary copy it made.
- **FR-006**: The JSON export MUST be the current versioned archive, the same records an encrypted backup made at the same moment contains, including routines and their arrangement, user exercises, completed workouts, any workout in progress, and settings.
- **FR-007**: The CSV MUST begin with Strong's exact 12-column header and order, and MUST have one row per completed set of each completed workout, in date order, with sets in their order within each workout.
- **FR-008**: CSV weights MUST all be in one unit, with distances in the same system (kilometres with kilograms, miles with pounds), which the lifter chooses on the export screen, starting from their display unit, with a note that Hevy reads only kilograms (D2), and that unit MUST be stated in the file name and on the export screen. Values MUST be converted from rook's stored weights so they match what the history screens show.
- **FR-009**: Values in both files MUST be written the same way on every device regardless of its language, region, or number format.
- **FR-010**: CSV values MUST be quoted so that commas, quotes, and line breaks stay inside their column, and MUST be written so that a spreadsheet doesn't evaluate any value as a formula.
- **FR-011**: The documentation MUST describe how each part of a rook workout maps to the CSV: each column's format, how measure types, set kinds, effort, notes, and pauses appear, and what Strong's layout can't hold.
- **FR-012**: The repository's documentation MUST describe the JSON archive: every field, its type and unit, identifiers, times, enumeration values, validation rules, and where built-in exercise names are found by ID, plus a version history from version 1 to the current version.
- **FR-013**: File names MUST say they come from rook, the format, and the date, and the CSV's MUST include its weight unit.
- **FR-014**: When there is nothing to put in a CSV, rook MUST say so instead of producing an empty file. The JSON export is always available.
- **FR-015**: rook MUST show that an export is in progress within half a second of confirming, keep the screen's controls responding until the file is ready, and MUST report a failure, including a full disk, without changing any data.
- **FR-016**: Both exports MUST work offline, with no account or network.
- **FR-017**: The export screens MUST use accessible native controls, and every step MUST be possible with VoiceOver and Dynamic Type.
- **FR-018**: Deciding what goes in each file, and formatting it, MUST happen in rook's shared core, with tests, so the app only presents the choice and moves the finished bytes.

### Key Entities

- **JSON archive**: rook's canonical, versioned, lossless record of a library (version 11 today): settings, user exercises, routines, workouts, and the routine arrangement. Times are UTC milliseconds; weights are stored in kilograms with the unit each was entered in.
- **Strong CSV**: a lossy, one-row-per-set table in Strong's 12-column layout, for moving completed workouts to other apps and spreadsheets.
- **Plaintext export**: either file, made only on the lifter's request after the warning, which leaves rook's encryption the moment it is saved or shared.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A lifter can go from Settings to a saved CSV or JSON file in under 30 seconds, with at most four taps after the warning.
- **SC-002**: The warning appears before 100% of plaintext exports in tests, and cancelling it leaves no file in 100% of tests.
- **SC-003**: For a synthetic history of 1,000 workouts and 30,000 sets, each export finishes in under 5 seconds in a release build on the CI Mac (Apple Silicon), with the app staying responsive.
- **SC-004**: Every field in an exported archive appears in the schema documentation; a check comparing the two finds nothing undocumented.
- **SC-005**: A CSV exported from a library covering every measure type and set kind opens in a spreadsheet with every value in its column and no formula evaluated, and its header matches Strong's byte for byte.
- **SC-006**: The same library exported on devices set to different languages and regions gives identical files apart from the date in the file name.

## Assumptions

- Strong's current export layout (the 12 columns recorded in ADR 0006) is the reference. The plan's research confirms its exact value formats (dates, durations, decimal places, set order markers, delimiter) from a real Strong export and from the importers of Hevy and other apps, before the format is fixed.
- The JSON export reuses the archive that encrypted backups contain; no separate "export schema" is introduced. When kafkade-core's shared backup file arrives (ADR 0017, Phase 2), this JSON becomes a file inside it, and the plaintext export keeps writing it on its own.
- Built-in exercises are referenced by ID only. Their names are in the public data file `crates/rook-core/data/exercises.json`, whose IDs never change, and the documentation points there instead of copying them into each export.
- Importing a plaintext JSON archive back into rook is not part of this feature. The encrypted backup stays the way to restore; Strong and Hevy CSV import are #33 and #34.
- The archive holds nothing that works like a password, so no second warning is needed (kafkade-core's design asks for one only when a file holds such data).
- The export options sit with the encrypted backup in Settings, under "Your data". Exact layout and wording are settled in the plan, with mockups if more than one arrangement is worth comparing. In the interface the exports are named **Strong CSV** and **JSON archive**, under **Export unencrypted copy** ([contracts/export-screen.md](contracts/export-screen.md)).

## Traceability *(mandatory)*

- **Release requirements**: R-22 (this feature); N-01 (works offline); N-03 (privacy: no data leaves without the lifter's choice); N-05 (rules and formatting in Rust); N-08 (accessible native controls).
- **Issue**: #32
- **Related ADRs**: [ADR 0006](../../docs/adr/0006-data-interchange-formats.md) (interchange, export and import); [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md) (shared vault format: an unencrypted export is a separate choice, never with keys); [kafkade-core design, "Encryption is always on"](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md#encryption-is-always-on).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Settings › Your data | Offers "Create encrypted backup" and "Restore encrypted backup" only; no plaintext export exists. | `apple/Rook/BackupsSettings.swift` |
| Encrypted backup | Asks for a passphrase of at least 12 characters, encrypts the JSON archive with age, and saves it with the system's file exporter as `rook-YYYY-MM-DD.rook.age`. | `apple/Rook/BackupsSettings.swift` (`ExportBackupView`), `crates/rook-db/src/lib.rs` (`export_backup`) |
| JSON archive | Version 11: settings, user exercises, routines, workouts, arrangement. Times in UTC milliseconds, weights in kilograms. Validated on read; unknown fields and newer versions are refused. | `crates/rook-core/src/lib.rs` (`Archive`, `ARCHIVE_VERSION`), `SECURITY.md` |
| Older archives | Restore reads versions 1–11: version 1 through `migrate_v1`, 2–4 with entered units filled in, 5–10 unchanged, each given the starting arrangement. | `crates/rook-db/src/lib.rs` (restore `match version.version`) |
| Archive documentation | None in `docs/`. `SECURITY.md` says the schema is defined by the code. | `SECURITY.md` |
| CSV | No CSV export or import exists. | A case-insensitive search for "csv" in `crates/` and `apple/` Rust and Swift files finds nothing (2026-12-31) |
| Shared unencrypted-copy rules | Specified by kafkade-core's design; its shared code is planned for Phase 2 (`kafkade-backup`) and isn't built. | kafkade-core `docs/design.md`, `docs/roadmap.md` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. No stored data, schema, or archive version changes; the export reads the current archive.
- **Encryption, keys, and secrets**: The plaintext files leave rook's encryption by design, only after the warning and the lifter's confirmation. No key, passphrase, or key material is ever included. The database, its key, and encrypted backups are unchanged.
- **Interruption and recovery**: The export only reads data. If it is interrupted, rook's data is untouched and any temporary copy is removed on the next opportunity; the lifter repeats the export.
- **Privacy**: The files contain workout contents and are visible to anyone who receives them; this is the warning's point. Nothing about an export, its contents, or where it went is logged or sent anywhere. No network is used.

## Out of scope

- Importing a plaintext JSON archive, or any CSV (Strong is #33, Hevy #34).
- Other formats (Hevy CSV export, GPX/TCX/FIT, Apple Health).
- Choosing which workouts or dates to export; each export covers everything.
- Scheduled or automatic exports, and backup reminders (#35).
- Changing the encrypted backup, its format, or the archive version.

## Decisions

### D1: Build the unencrypted-copy rules in rook now, or wait for kafkade-core

kafkade-core's design lists the rules for every unencrypted copy (warn and confirm each time, never automatic, no keys, remove the temporary copy) and says its shared code will provide the confirmation rule, the temporary-file handling and a test for each. That code is part of Phase 2 (`kafkade-backup`), which isn't built. The file formats stay in rook either way.

- **Options**: A: build the rules in rook now, following the design point by point, and replace them with the shared code when rook adopts Phase 2 (as with backups, where kafkade-core starts from rook's code). B: wait for Phase 2, which holds back R-22 and the Alpha. C: build the formats and the documentation now, and add the export screen when Phase 2 ships.
- **Recommendation**: A. The rules are short, fixed by the design, and testable; waiting delays the Alpha's data-ownership promise; and rook's version can inform the shared one.
- **Status**: Decided 2026-12-31: A (the recommendation)

### D2: Which unit the CSV's weights use

Strong's CSV doesn't record a unit. ADR 0006 allows "kilograms or the user's chosen unit, stated in the file name and the share sheet". Hevy accepts only Strong exports in kilograms.

- **Options**: A: always kilograms; simplest, and Hevy reads it, but a pounds lifter sees converted numbers. B: the lifter's display unit; matches what they see, but Hevy can't read a pounds file. C: ask on the export screen, preselecting the display unit, with a note that Hevy needs kilograms.
- **Recommendation**: C. One choice covers both destinations, and the unit is always stated.
- **Status**: Decided 2026-12-31: C (the recommendation)

### D3: What the CSV does with data Strong's layout can't hold

rook records set kinds (warm-up, drop, failure), effort as RPE or RIR, set and exercise notes, assisted and added bodyweight load, and entered units. Strong's 12 columns hold some of these by convention and not others.

- **Options**: A: follow Strong's own conventions where it has them, fold set and exercise notes into Notes, and leave out the rest, documented; the file stays importable. B: add extra columns after the 12; keeps more data but breaks "exactly the 12-column layout" and some importers.
- **Recommendation**: A. The acceptance requires the exact layout, and the JSON archive is the lossless export.
- **Status**: Decided 2026-12-31: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Spec | Maintainer accepted the spec and chose D1 = A, D2 = C, D3 = A. |
| 2026-12-31 | Spec revision | After `/speckit-analyze`, the maintainer approved wording fixes: the exact header (no spaces), distance units with the weight unit, measurable responsiveness and full-disk failure (FR-015), and SC-003 measured on the CI Mac. Scope unchanged. |
