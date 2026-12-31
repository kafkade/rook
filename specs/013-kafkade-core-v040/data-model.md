# Data model: Adopt kafkade-core v0.4.0

Phase 1 for [plan.md](plan.md). No persisted format changes: schema, migration set, archive version,
selector, Keychain items and backup are unchanged. What changes is in memory, plus the lease's file
kafkade-store creates beside each library.

## On disk

| Item | Change |
| --- | --- |
| `stores/<library id>/rook.sqlite.lease` | New: kafkade-store's empty lease file, created when a lease is first taken (L35, L36). Not a library file, not a leftover, never backed up (the folder is excluded) and protected like the folder. Removed by rook only with an obsolete library's folder, under the exclusive lease (research R3). |
| Everything else | Unchanged |

## In memory

### Database (Rust, `rook-db`)

| Field | Rule |
| --- | --- |
| `connection` | No longer boxed (research R11) |
| `lease` | The shared lease on the library's path while the `Database` is open; released on `close` or drop (research R2) |

### LibraryRefusal (Rust and UniFFI)

Gains `OutOfSpace`: opening, creating or migrating failed because the device is out of space
(`ErrorCategory::OutOfSpace`). Mapping (research R5):

| From kafkade-core | Refusal |
| --- | --- |
| `OpenError::Busy`, `StoreError::Busy`, `LeaseError::Busy` | `Busy` |
| `LeaseError::File(NotFound)` | `NotFound` |
| `LeaseError::File(ReadOnlyFilesystem or PermissionDenied)` | `CantWrite` |
| `LeaseError::File(StorageFull)` | `OutOfSpace` |
| `LeaseError::File(_)` other | `Failed` |
| `SqliteFailure` category `ReadOnly` | `CantWrite` |
| category `OutOfSpace` | `OutOfSpace` (new) |
| category `Damaged` | `ProbablyDamaged` |
| categories `Io`, `Other` | `Failed` |
| Everything else | Unchanged from spec 010 |

### LibraryFolderContents (Rust and UniFFI)

| Field | Meaning |
| --- | --- |
| `library_files` | The database, its journal, log, log index and key check present |
| `leftovers` | kafkade-store's exact temporary names |
| `lease` | New: whether the lease's file is there |
| `unexpected` | Every other name |

From `kafkade_store::folder` (research R8).

### LibraryLease (UniFFI object)

An exclusive lease on one library's path, for removing an obsolete library that no `Database` has
open. Taken with a 3-second wait; released when Swift drops it. Refuses with `Busy` or `NotFound` as
above.

### Protection check (Swift)

`verifyProtection(_ inspection: FolderInspection)`: `.inspected(report)` checks every file's class
and backup exclusion as today; `.unreadable` refuses (research R6).

## State: a library's lease over its life

```text
(none) ──open/resume/create/restore──▶ exclusive ──inspect, open/repair, classify, migrate──▶
        release ──▶ shared (held while open) ──close──▶ (none)

obsolete library ──LibraryLease.exclusive──▶ remove library files, leftovers, then lease file
        and folder (only if nothing else is left) ──drop──▶ (none)
```
