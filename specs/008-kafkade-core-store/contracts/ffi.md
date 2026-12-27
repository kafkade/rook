# Contract: the Rust–Swift boundary for libraries

**Spec**: [spec.md](../spec.md) | **Data model**: [data-model.md](../data-model.md)

The UniFFI surface of `rook-ffi` that this change adds, changes or removes. Generated bindings are
rebuilt with `scripts/build-apple.sh` and never edited. All calls stay synchronous and run on the
serial storage worker.

## Added

```text
fn new_device_key() -> Result<Vec<u8>, RookError>
```

32 random bytes from `kafkade-crypt`. Swift saves them in the Keychain before creating the library.
Fails only if the system random source fails (`RookError::Operation`).

```text
constructor RookEngine::create(path: String, key: Vec<u8>) -> Result<Arc<RookEngine>, RookError>
```

Creates a library at `path` through `kafkade_store::create`, applies step 1, and returns it open.
Refuses with `Library { refusal: AlreadyExists }` if any library file is there.

```text
constructor RookEngine::open(path: String, key: Vec<u8>) -> Result<Arc<RookEngine>, RookError>
fn RookEngine::journal_repaired(&self) -> bool
```

Opens an existing library through safe opening, with repair allowed when the key check matches.
Refusals come back as `Library { refusal }` and change nothing. `journal_repaired` reports whether
this open repaired a journal, so Swift can tell the person.

```text
enum LibraryRefusal {
    UnsafeDatabaseCode, NotFound, NotEncrypted, ProbablyWrongKey, ProbablyDamaged,
    WrongKeyOrDamaged, NeedsRepair, Busy, CantWrite, AlreadyExists,
    EarlierBuild, NewerBuild, NotRook, Failed,
}
RookError::Library { refusal: LibraryRefusal }
```

## Changed

```text
constructor RookEngine::create_restored_with_id(path, key, ciphertext, passphrase, operation_id)
```

Same signature. Creates through `RookEngine::create`'s path, so the restored library has a key check
and the runner's mark. Callers always pass a new key from `new_device_key()`.

## Removed

| Item | Replaced by |
| --- | --- |
| `RookEngine::new(path, key)` | `RookEngine::create` |
| `RookEngine::open_existing(path, key)` | `RookEngine::open` |
| `RookEngine::create_restored(path, key, ciphertext, passphrase)` | `create_restored_with_id` |
| `RookEngine::restore_backup(...)`, `RookEngine::restore_backup_with_id(...)` | A restore into a new library (D3) |

## Rules on both sides

- A key that isn't exactly 32 bytes is refused with `Operation` before any file is touched.
- Rust zeroizes key bytes it receives. Swift keeps keys only as long as a call needs them.
- No error or message carries a path, key, key check bytes or workout content.
- No Rust panic crosses the boundary (N-05); the new code adds no `unwrap` or `expect` outside tests.

## User-facing messages (Swift)

Swift owns the words, in one place. Each names the likely cause and the next step; none suggests
deleting anything.

| Refusal | Message (draft) |
| --- | --- |
| `UnsafeDatabaseCode` | This build of rook can't protect your data, so it didn't open it. Install an official build. |
| `NotFound` | Your library is missing. No blank library was created. Restore an encrypted backup. |
| `NotEncrypted` | The library file isn't an encrypted rook library. It was left as it is. Restore an encrypted backup. |
| `ProbablyWrongKey` | Your library didn't open: the device key is probably not the one it was made with. Nothing was changed. Restore an encrypted backup. |
| `ProbablyDamaged` | Your library didn't open: it's probably damaged. It was kept as it is. Restore an encrypted backup. |
| `WrongKeyOrDamaged` | Your library didn't open: either the device key is wrong or the library is damaged. Nothing was changed. Restore an encrypted backup. |
| `NeedsRepair` | An interrupted save needs repair that rook can't safely do. Nothing was changed. Restore an encrypted backup. |
| `Busy` | Your library is busy. Try again. |
| `CantWrite` | Your library can be read but not saved to. Free some space or restart the phone, then try again. |
| `EarlierBuild` | This library was made by an earlier test build of rook, which this version can't open. It was left as it is. Restore an encrypted backup. |
| `NewerBuild` | This library was made by a newer version of rook. Update rook to open it. |
| `NotRook` | This file isn't a rook library. It was left as it is. Restore an encrypted backup. |
| `AlreadyExists`, `Failed` | rook couldn't set up your library. Nothing was changed. Try again, or restore an encrypted backup. |

A repaired journal adds this note to the start screen's warnings: "rook undid a save that was
interrupted. Your last completed change is kept."
