# Research: Edit and delete completed workouts

Inputs: [spec.md](spec.md) (accepted 2026-12-11, D1 = A, D2 = B, D3 approved, D4 = B) and the code surveyed on 2026-12-11. Each entry records the decision, why, and what else was considered.

## R1: Where the edit lives while the user works

- **Decision**: An in-memory draft owned by Rust, exposed to Swift as a UniFFI object (`HistoryEdit`). Swift sends each change (set values, kind, effort, note, timing, add/remove/move) to the draft and renders the returned workout. Nothing is written to the store until Save.
- **Rationale**: Keeps business rules in Rust (`AGENTS.md`: no duplicate rule implementations in Swift), reuses the validated `apply_patch`, `add_exercise`, and move/remove logic from live editing, and gives Save/Cancel semantics as a whole (FR-001, FR-016) with an all-or-nothing write (FR-007).
- **Alternatives considered**: (a) Per-field commands that write each change to the stored completed workout, like live logging. Rejected: no whole-edit cancel, and an interrupted session leaves a half-edited record. (b) A Swift-side draft converted back to a full record on Save. Rejected: Swift would need to rebuild Rust-only fields and re-implement validation and defaults for added sets and exercises.

## R2: How a save detects stale data

- **Decision**: The draft keeps the workout exactly as read when editing began (`base`). Save runs in one immediate transaction: read the stored row, require that it exists, is finished, and equals `base`; then write the edited workout. A mismatch fails with a new typed `Conflict` error and changes nothing. The Swift repository's existing epoch check (ADR 0002) additionally rejects a save across a restore.
- **Rationale**: Covers deletion, restore replacing the workout (even with the same ID and different content), and any other change, in Rust where the write happens (FR-013). Equality on the full record needs no new revision field.
- **Alternatives considered**: A revision counter stored on every workout (adds a field and a migration for every record); timestamps alone (clock changes make them unreliable); epoch only (doesn't catch a restore whose backup differs only inside the workout when the epoch check is bypassed in tests, and doesn't protect non-Swift callers).

## R3: The "Edited" mark (D2 = B)

- **Decision**: Add an optional `edited_ms` to the stored workout, set by Rust to the current time on every successful save and never accepted from the caller. Absent for never-edited workouts. Only finished workouts may carry it. Shown in the workout detail as "Edited" followed by the date.
- **Rationale**: The smallest record of the fact of an edit; stores no previous values (D2). Setting it in Rust prevents a caller from forging or clearing it.
- **Alternatives considered**: A separate edit-log table (unnecessary for a date); keeping the mark in Swift only (lost on backup/restore, violating FR-012).

## R4: Store schema and backup format versions

- **Decision**: Store schema 8 → 9 using the existing `bump_schema` path (records unchanged; the version makes older app builds refuse a store that may contain `edited_ms`). Backup archive version 7 → 8; `parse_archive` reads versions 5–7 unchanged and refuses newer versions as today.
- **Rationale**: Matches the pattern of schemas 7 and 8 and archive 6 and 7, which added optional fields. Older backups and stores still open (N-04); an older binary given a new store or backup gets the existing "created by a newer rook version" message instead of a validation failure.
- **Alternatives considered**: No version change, since the field is optional. Rejected: workout records use `deny_unknown_fields`, so an older build would fail with a generic invalid-record error.

## R5: Timing edits

- **Decision**: The draft accepts a new start, finish, and full pause list. Validation reuses `validate_session` (pauses ordered, closed, inside the workout) and `Workout::validate` (finish ≥ start). Save additionally requires the finish not to be later than the current time. Rest fields stay empty for finished workouts.
- **Rationale**: One set of timing rules for live and edited workouts; the "not in the future" check belongs at save time, not in record validation, so a backup made on a device with a different clock still restores.
- **Alternatives considered**: Adding the future check to `Workout::validate` (could reject legitimate restores after clock changes).

## R6: Structural edits (D4 = B)

- **Decision**: Allow adding and removing sets and exercises and reordering, through the same core functions as live editing, with the "active only" guard lifted for drafts. Added sets are completed (history shows completed sets). Added exercises prefill only from sessions that started before the edited workout. Removing an exercise's last completed set removes that exercise from the draft. Incomplete sets stored in a finished workout stay hidden and untouched.
- **Rationale**: Reuses tested logic; prefilling from later sessions would be confusing; removing the empty row keeps the invariant that a workout exercise has at least one set and avoids rows that show "No sets completed".
- **Alternatives considered**: Exposing hidden incomplete sets in the editor (new UI concept with no user need).

## R7: Effect on the active workout's "previous" hints (D3)

- **Decision (accepted by the maintainer 2026-12-11)**: Values already filled into the active workout's sets are never changed. The "previous" hint shown next to each active set is computed from history on every refresh, so after a history edit it shows the corrected previous value.
- **Rationale**: Freezing hints would need hint snapshots stored in the active workout, a new persisted field for little value; a corrected hint is the honest one.
- **Conflict with the spec's wording**: FR-014 says "only workouts started afterwards see corrected previous performance". This holds for filled values but not for hints. The plan asks the maintainer to accept this clarification with the plan, as with spec 001's invalid-key clarification.
- **Alternatives considered**: Store hint snapshots in the active workout (schema change and active-workout recovery impact).

## R8: Swift threading and lifecycle

- **Decision**: All `HistoryEdit` calls go through the `RookRepository` actor like other engine calls, so Rust runs off the main thread. The editor records the session epoch when it opens and passes it on Save. If the device locks, the engine closes as today; the draft stays in memory, and Save after unlock reopens normally or reports a conflict.
- **Rationale**: Follows the approved binding rule (serial worker, off the main thread) and ADR 0002's epoch model. UniFFI 0.33 objects are `Sendable` in Swift.
- **Alternatives considered**: Calling the in-memory draft directly on the main thread (faster, but breaks the binding rule).

## R9: Verification approach

- **Decision**: Rust unit tests for draft operations and timing; `rook-db` integration tests for save, conflict, delete, migration, and archive versions; a child-process termination test before and after the save commit, reusing the pattern of the existing commit-boundary tests; Swift transport tests through the real bindings; three UI tests added to the required native test identities.
- **Rationale**: Covers each FR and SC at the cheapest layer that proves it, and satisfies the rule that binding changes are checked from both languages.
