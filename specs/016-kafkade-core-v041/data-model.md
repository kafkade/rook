# Data model: Adopt kafkade-core v0.4.1

No persisted data changes: the library, key check, lease, selector, recovery operation, Keychain items, archive and
backup stay as they are. These are the in-memory values the removal adds.

## `LibraryRemoval` (library removal; rook-db and the binding)

| Field | Type | Meaning |
| --- | --- | --- |
| `library` | bool | Any of the library's files was there and is now gone; false means there was no library (row L40) |
| `folder_removed` | bool | The folder is gone; false means it held other names and was kept (D1 = A, row L44) |

- Made only by `LibraryLease.removeLibrary()` from kafkade-store's `Removed`; `LeaseFile::Kept` can't happen on
  iOS and macOS and is reported as a kept folder if it ever does.
- A stopped removal is an error, not a value: which kind of name (`RemovedName`) and the system's category, with no
  path.

## `ObsoleteStoreRemoval` (obsolete-store outcome; Swift, `RecoveryFiles.removeStore`)

| Value | When | Cleanup then |
| --- | --- | --- |
| `.removed` | The folder is gone, or was already gone | Forget the key; continue |
| `.folderKept` | Store names gone; the folder held other names | Forget the key; continue; one cleanup warning |
| throws | Lease busy or the folder missing during the wait, or the removal stopped | Stop; keep the key and the operation; "recovery cleanup needs attention"; retried at the next launch |

## State of an obsolete library's folder

```text
library files + leftovers + lease's file [+ other names]
  ──removeLibrary()──▶ gone                                 (.removed)
                   └─▶ other names only, folder kept        (.folderKept)
  ──stopped at a step──▶ a prefix removed, database first; never opens; next cleanup continues
```
