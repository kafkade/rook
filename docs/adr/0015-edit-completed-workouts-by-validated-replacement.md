# ADR 0015: Edit completed workouts by validated replacement

Status: Accepted. Date: 2026-12-11.

## Context

Until now a finished workout was never changed: every editing operation in
`rook-core` refused finished workouts, and History said "This is the record as
it was saved." Spec 002 (#26, R-16), accepted 2026-12-11, requires correcting
completed workouts: values, set kinds, effort, notes, timing, and adding or
removing sets and exercises (D4), saved or cancelled as a whole, with an
"Edited" mark (D2) and no partial or stale writes. ADR 0007 already derives
records and charts from stored sets, so corrections propagate without stored
aggregates.

The choice is how an edit reaches the store, and how to keep that safe across
termination, deletion, restore, and an active workout.

## Decision

- **History is correctable, only through an explicit edit.** Routines and live
  logging still never change a finished workout. A finished workout changes
  only when the user saves a history edit or deletes it.
- **Draft in Rust, whole-record replacement on save.** Editing works on an
  in-memory draft owned by Rust, using the same validation and editing
  functions as live logging. Save replaces the stored workout in one
  transaction.
- **Stale-edit check.** Save proceeds only if the stored workout still equals
  the copy the draft started from; otherwise it fails with a typed conflict
  and changes nothing. Swift's restore epoch (ADR 0002) also rejects saves
  across a restore.
- **Edited mark.** Rust sets an optional `edited_ms` on every successful save;
  callers can't set or clear it. Previous values are not kept.
- **Versions.** Store schema 9 and backup archive version 8 mark records that
  may carry `edited_ms`; older stores and backups read unchanged.

## Alternatives

- **Per-field writes to the stored workout**, like live logging: no whole-edit
  cancel, and an interruption leaves a partly edited record.
- **Draft in Swift, rebuilt into a record on save:** duplicates Rust rules for
  validation and for prefilled sets and exercises.
- **A revision counter for stale checks:** a new field on every workout for a
  check that full-record equality already gives.
- **Revision history of old values:** rejected in spec 002 D2.

## Consequences

- `live.rs`'s "finished workouts are never changed" rule becomes "only through
  a history edit"; its module documentation, tests, and
  `docs/architecture.md` ("History is never rewritten") change accordingly.
- Older app builds refuse schema 9 stores and version 8 backups with the
  existing "newer rook version" message.
- The active workout's filled values never change from a history edit, but
  its "previous" hints are recomputed from the corrected history.
- Deleting or editing doesn't change backups made earlier.
