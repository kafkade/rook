# ADR 0004: Exercise catalog and stable exercise identity

Status: Accepted. Date: 2026-12-03.

## Context

Exercises are currently embedded in routines as `ExercisePlan` values, and
progress series follow the routine plan's `template_id`. The same movement in
two routines therefore produces two unrelated series, and imported history
from other apps has nothing stable to attach to. Alpha adds a bundled starter
library, custom exercises, previous-performance display, records, and import;
all of them need one identity per movement.

## Decision

Introduce an **exercise catalog** in the Rust core with two sources:

- **Bundled exercises:** a versioned data file compiled into `rook-core`, with
  stable namespaced IDs (for example `rook:barbell-bench-press`), name,
  equipment, primary/secondary muscle groups, measure type (ADR 0005), and
  search aliases. Text is written for rook; no third-party descriptions,
  images, or videos are copied. Bundled entries are never deleted, only
  marked deprecated with a replacement ID.
- **User exercises:** UUID IDs stored in the encrypted database, editable and
  archivable, never hard-deleted while history references them.

Routines reference exercises by catalog ID. Workout snapshots keep both the
exercise ID and the name and attributes as performed, so history remains
independent of later renames or catalog updates. Progress, previous
performance, and records key on exercise ID.

Migration is versioned and data-preserving: each existing `ExercisePlan`
becomes a user exercise (deduplicated by normalized name only when the user
confirms a merge), and existing workouts gain the matching exercise ID. The
portable archive version increments with the new fields (ADR 0006).

An alias table maps external names (Strong, Hevy, user spellings) to catalog
IDs for import. Unmatched names become user exercises after preview.

## Consequences

- Catalog updates ship with app releases and must keep old IDs resolvable.
- Merging two exercises is an explicit, reversible-by-backup user action.
- Muscle-group analytics and substitutions become possible without schema
  changes.
