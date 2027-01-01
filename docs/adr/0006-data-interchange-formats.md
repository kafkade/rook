# ADR 0006: Data interchange, export, and import

Status: Accepted. Date: 2026-12-03.

Amended 2026-12-26 by [ADR 0017](0017-adopt-shared-kafkade-vault-format.md),
not yet built: the encrypted backup becomes kafkade-core's shared backup file.
The JSON archive stays rook's canonical format and becomes a file inside its
tar archive. Backups in today's layout won't restore after that change.

Amended 2026-12-31 with the plan of
[spec 012](../../specs/012-strong-csv-import/plan.md), accepted by the maintainer: Strong
writes three CSV layouts (no units, units in the header, a unit on each row); rook reads
all three and asks for the unit only when the file has none. Duplicates are recognized per
workout rather than per row: by the file's date and time as written and the workout name,
with a SHA-256 digest of its rows, kept in the import batch, so a workout deleted in rook
isn't imported again and one changed in Strong since is listed and skipped
([docs/csv-import.md](../csv-import.md)).

Amended 2027-01-01 with the plan of
[spec 014](../../specs/014-hevy-csv-import/plan.md), accepted by the maintainer: Hevy's workout
export is recognized by its header, beside Strong's, from one **Import workouts** entry; its
units come from its column names, so the lifter is never asked. A workout already imported
from the other app is skipped when its start, to the minute, and its name match, and the
preview lists it ([docs/csv-import.md](../csv-import.md)).

## Context

Data ownership is a product constraint. Switching from another tracker is
the most common adoption barrier, and the Strong CSV is the de facto
interchange format (one row per set; columns `Date, Workout Name, Duration,
Exercise Name, Set Order, Weight, Reps, Distance, Seconds, Notes, Workout
Notes, RPE`; no unit recorded). Hevy accepts only unedited English Strong
exports in kilograms and does not import routines.

## Decision

- **Canonical format:** the versioned JSON archive remains the full-fidelity
  format. Its schema is documented in `docs/` with a version history and is
  what the age-encrypted backup contains. Every archive version bump ships a
  migration and round-trip tests.
- **Plaintext exports:** user-initiated only, with an explicit warning that
  the file is unencrypted. Offered formats: the documented JSON archive and
  a Strong-compatible CSV (exact 12 columns, kilograms or the user's chosen
  unit, stated in the file name and the share sheet).
- **Import:** Strong CSV first, then Hevy CSV. Imports are additive and never
  replace existing data. Each import runs a dry-run preview showing workouts,
  sets, unmatched exercises, and rows that failed validation with line
  numbers. The user confirms the source unit, since the CSV does not record
  it, and maps unmatched exercises (ADR 0004). Imported records carry a
  source tag and an import batch ID so a batch can be listed and removed.
- **Duplicates:** a fingerprint of start time, exercise, and set order
  prevents re-importing the same rows.
- Parsing and validation live in Rust with fuzzing-friendly, bounded inputs;
  Swift handles file selection and presentation only.

## Consequences

- Leaving rook is as easy as arriving, which keeps the ownership promise.
- Import code treats every file as untrusted input with size limits.
- Endurance formats (GPX/TCX/FIT) follow the same additive, previewed path
  (ADR 0010).
