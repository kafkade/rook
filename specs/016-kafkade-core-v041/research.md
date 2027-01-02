# Research: Adopt kafkade-core v0.4.1

Spec: [spec.md](spec.md), accepted 2027-01-01 with D1 = A (follow the shared removal). Facts are from kafkade-core's
`v0.4.1` tag (commit `352eab8`) and rook's `main` at `37906fd`.

## R1: What v0.4.1 changes for rook

**Decision**: Move `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` to the `v0.4.1` tag and KafkadeKit to exact
version `0.4.1`; adopt `kafkade_store::remove`; nothing else in the release needs rook's attention.

**Rationale**: The release adds `remove`, `FolderChoice`, `Removed`, `LeaseFile`, `FolderOutcome`, `RemoveError` and
`RemovedName`, reports a lease on a folder being removed as `LeaseError::File(NotFound)` (macOS reported
`InvalidInput`), and fixes a Windows-only wait. `git diff --stat v0.4.0 v0.4.1` touches no Swift file, so KafkadeKit
changes nothing but its version; rook moves it anyway so both halves come from one release (spec assumption, as spec
013 did). rook already maps `NotFound` from the lease to "in use or gone" during cleanup, so the macOS change needs no
code. The vault format changes only its text (row L35) and adds rows L39–L45; no byte changes.

**Alternatives considered**: Staying on `v0.4.0` for KafkadeKit (two releases in one build, against FR-001).

## R2: Where the shared removal replaces rook's

**Decision**: `RecoveryFiles.removeStore` keeps taking `LibraryLease.exclusive` and then hands that lease to a new
`removeLibrary()` call, which runs `kafkade_store::remove(lease, FolderChoice::RemoveIfEmpty)` in Rust. rook's own
listing (`libraryFolderContents` in `removeStore`), its deletion of library files and leftovers, its `unlink` of the
lease's file and its `rmdir` of the folder go. `libraryFolderContents` stays for `resumeFirstLaunch` (spec 010), which
inspects and never removes.

**Rationale**: `removeStore` is rook's only removal of a library; its three callers (cleanup after a restore, and a
confirmed retry's removal of the earlier candidate and older obsolete libraries, `Storage.swift`) don't change. The
lease must come from the same exclusive hold the removal consumes (kafkade-core FR-002), which the existing
`LibraryLease` object already is. The removal needs no key, so it can stay where it is in the cleanup order, before
`DeviceKey.remove`.

**Alternatives considered**: Moving removal into `RookRepository` in Rust with a new engine call (larger FFI change for
the same result); calling `remove` without rook's lease object (impossible: `remove` consumes a `Lease`).

## R3: The binding

**Decision**: Add one method to the existing UniFFI object: `LibraryLease.removeLibrary() -> LibraryRemoval`, where
`LibraryRemoval` is a record `{ library: Bool, folderRemoved: Bool }`. It takes the lease out of the object, so a later
`release()` does nothing and a second `removeLibrary()` fails. In rook-db, `LibraryLease::remove(self)` returns
`LibraryRemoval` or a new `DataError` case for a stopped removal; rook-ffi maps that to `RookError::Storage` with a
fixed message naming the kind of name and the category, no path.

**Rationale**: Narrow and explicit (AGENTS.md "Bindings"); the folder choice is fixed because rook always wants the
folder gone when empty. `NotExclusive` can't happen (the object only holds an exclusive lease), but maps to the same
storage error rather than a panic. Nothing crosses the boundary but two booleans or an error.

**Alternatives considered**: Exposing `FolderChoice` and `LeaseFile` (unused by rook); a free function taking a path
(would need its own lease, reopening the gap the shared removal closes).

## R4: Unexpected names (D1 = A) and the cleanup warning

**Decision**: A kept folder is a successful removal: `removeStore` returns `.folderKept`, cleanup goes on to forget the
key and finish the operation, and adds one warning: "An old library was removed, but its folder held other files and
was kept." A stopped removal (a store name that is a folder, or a system error) throws as today, so cleanup stops,
keeps the key and the operation, shows "recovery cleanup needs attention", and retries at the next launch.

**Rationale**: With D1 = A the library's data is gone once its store names are; keeping the operation for a folder that
will always be kept would retry and warn at every launch (spec edge case "doesn't retry it endlessly"). The warning
names no path, file or library id (FR-006, FR-008). A kept folder is ignored afterwards: cleanup never lists it again,
and `protectLibraries` already protects every folder in `stores/`. Only spec 010's first-launch rule (no selector,
exactly one folder) could see it, and that rule already refuses unrecognised files without removing or creating
anything.

**Alternatives considered**: Throwing for a kept folder (endless retries); hiding it (the lifter should know something
unrecognised stayed).

## R5: What rook's removal tests become

| Case (`RecoveryTests`) | Today | With the shared removal |
| --- | --- | --- |
| Leftovers and the lease's file only | Removed, folder gone | Same |
| Another holder has the lease | Throws, nothing removed | Same (busy past the wait) |
| A look-alike leftover name (`rook.sqlite.creating-a1b2`) | Throws, everything kept | Store names removed; look-alike and folder kept; `.folderKept` |
| An unexpected file | Throws, lease's file kept | Store names and the lease's file removed; file and folder kept; `.folderKept` |
| A look-alike folder (`rook.sqlite.creating-folder/`) | Throws, kept | As for a look-alike name |
| A folder named like a library file (`rook.sqlite.kchk/`) | Throws, kept | Throws (stopped at the key check, row L45), the folder's contents kept |
| New: each state a stop can leave (the database gone, then each later name), in rook-db | — | Refused as a library; removing again leaves the folder gone |
| New: a half-removed library (key check and lease's file, no database), through cleanup | — | Removed, folder gone, key forgotten |

**Rationale**: Each existing case keeps an exact expected result (spec FR-010, SC-005); only the D1 cases change, and
all of them still keep every name that isn't the store's.

## R6: Interruption

**Decision**: Rely on kafkade-store's order (database first, lease's file last; row L41) and rook's existing recovery:
the operation file stays until cleanup finishes, so a stop inside `removeLibrary()` is finished by the next launch's
cleanup. Test it from the state a stop leaves (R5's new case) and keep the existing checkpoint `cleanup.beforeRemove`.
rook's own `synchronize` of `stores/` after `rmdir` goes, because the store makes the removal durable (kafkade-core
FR-008).

**Rationale**: rook can't stop the Rust removal between two of its steps from Swift; kafkade-core's own tests kill a
child process at each step (L41). rook's part is that the next launch finishes, which the synthetic half-removed state
shows, together with the existing cleanup-failure tests at `cleanup.beforeRemove`, which keep the key and the operation for the next launch.

**Alternatives considered**: A Debug hook inside rook-db to stop mid-removal (tests kafkade-store's order again, in
rook).

## R7: Documentation and the pilot report

**Decision**: Update `SECURITY.md` (removal now kafkade-store's; a folder with other files is kept), `docs/dependencies.md`
(0.4.1), and an `Unreleased` changelog entry; draft `pilot-report.md` for the maintainer to post on kafkade-core#25.

**Rationale**: As spec 013; the report answers kafkade-core spec 013's SC-005 (rook replaced its removal) and notes the
one observation from D1 (rook now keeps a folder where it used to keep the whole library).
