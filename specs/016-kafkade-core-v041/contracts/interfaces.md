# Contract: the library removal across the binding

rook-ffi's existing `LibraryLease` object (spec 013, research R3) gains one method. Nothing else in the UniFFI
surface changes.

## Rust (rook-ffi)

```text
#[uniffi::export]
impl LibraryLease {
    /// Removes the library this lease holds exclusively through kafkade_store::remove, with the folder to go
    /// if it is then empty. Consumes the lease: release() afterwards does nothing.
    fn remove_library(&self) -> Result<LibraryRemoval, RookError>
}

#[derive(uniffi::Record)]
struct LibraryRemoval { library: bool, folder_removed: bool }
```

| Outcome | Returned |
| --- | --- |
| Removed, folder gone | `LibraryRemoval { library: true, folder_removed: true }` |
| Nothing there but leftovers or the lease's file | `{ library: false, folder_removed: true }` |
| Other names left | `{ library: <as found>, folder_removed: false }` |
| Stopped at a name | `RookError::Storage`, message `An old library couldn't be fully removed (KIND: CATEGORY).`, naming the kind of name and the system's category |
| Lease already used or released | `RookError::Storage`, message "This library's lease is no longer held." |

No panic crosses the boundary; messages hold no path, library id or content.

## Swift (RecoveryFiles)

```text
enum ObsoleteStoreRemoval { case removed, folderKept }
func removeStore(_ reference: StoreReference) throws -> ObsoleteStoreRemoval
```

- Takes `LibraryLease.exclusive(databasePath:)` as today; busy or missing during the wait throws "An old library is in use
  and was kept; rook will try again at the next launch." (today's "An obsolete store is in use and was retained.")
- Runs the `cleanup.beforeRemove` checkpoint, then `removeLibrary()`; a thrown error becomes
  `StorageFailure.recovery("An old library couldn't be fully removed and was kept; rook will finish at the next
  launch.")`.
- Deletes nothing itself.

## Tests that pin it

- rook-db: removing a closed library with its files, leftovers, the lease's file and an unexpected name; a
  half-removed one; a library folder that is a folder; a busy lease.
- rook-ffi: `remove_library` twice; the record's fields.
- RookKit host test: the method exists and returns the record from Swift.
- RecoveryTests: R5's table.
