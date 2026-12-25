# ADR 0016: Store the routine arrangement as one document

Status: Accepted. Date: 2026-12-25.

## Context

Spec 007 (#31, R-21) adds folders and a manual order for routines. Until now
the order was alphabetical and computed for display; nothing stored it. The
arrangement must survive relaunch and backups, never be half applied, and be
rejected when a backup's contents contradict each other.

Routine edits rebuild the whole routine record, and exercise merges rewrite
routine records, so anything stored on a routine must be carried through each
of those paths.

## Decision

- **One arrangement document.** The store keeps a single encrypted row, and the
  archive a top-level `layout` field, holding the folders in order, each with
  its routine IDs in order, and the ordered IDs of routines in no folder.
- **List order is the order.** There are no position numbers.
- **Every routine is listed exactly once.** Validation rejects a missing,
  repeated, or unknown routine ID. Creating or deleting a routine updates the
  document in the same transaction.
- **Routine records don't change.**

## Consequences

- Each move, folder change, or deletion rewrites one small row, so it is applied
  entirely or not at all, and positions can't collide or leave gaps.
- Editing a routine or merging exercises can't lose its folder or position.
- Every code path that adds or removes a routine must update the document.
  Validation makes an omission fail in tests instead of hiding a routine.
- Future sync (ADR 0011) will see two devices' rearrangements as edits to one
  document. Its design must merge them by routine and folder ID in
  `rook-core`, or change the representation with a migration. Routine contents
  aren't affected.

## Alternatives considered

- **Folder ID and position on each routine, plus a folder table:** a move
  rewrites every later routine, positions can collide or leave gaps, and
  every path that rebuilds a routine must carry both fields.
- **Fractional positions:** single-row moves and simpler sync merges, but
  needs rebalancing and tie rules that nothing needs before sync.
- **A field in settings:** no new table, but mixes user content with
  preferences, and every settings write would carry it.
