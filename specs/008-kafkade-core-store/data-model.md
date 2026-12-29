# Data model: Adopt kafkade-core's shared store and keys

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Research**: [research.md](research.md)

This change adds no workout data. It changes the files that make up a library, how the schema is
marked, and the restore metadata.

## Library files

A library lives at `Application Support/Rook/rook.sqlite` (the first one) or
`Application Support/Rook/stores/<uuid>/rook.sqlite` (one made by a restore), as today.

| File | Made by | Contents | Protection |
| --- | --- | --- | --- |
| `rook.sqlite` | `kafkade_store::create` | SQLCipher 4 database, raw 32-byte key, CommonCrypto | Complete, excluded from backup |
| `rook.sqlite-journal` | SQLite, while writing | Encrypted pages of an unfinished change | Inherits the directory's complete protection |
| `rook.sqlite.kchk` | `kafkade_store::create`, `Library::repair_key_check` | Versioned key check made from the key and the app id `rook`; no content | Complete, excluded from backup |
| `rook.sqlite.kchk.tmp-*` | kafkade-store, only during a write | A key check being written | Removed with the library |

Rules:

- Creating refuses if any of the first three exists (L16). Opening never creates any of them.
- Removing a library removes all of them together, and nothing else
  (`RecoveryFiles.removeStore`).

## Schema marking

| Header value | Before | After |
| --- | --- | --- |
| `application_id` | 0 | The `rook` migration set's mark (kafkade-store `MigrationSet::mark`) |
| `user_version` | 1 to 12, rook's own schema numbers | The runner's step: 1 (`initial_schema`) |

Step 1 creates exactly today's schema 12: `exercises`, `routines`, `workouts` with the
`one_active_workout` index, `settings` with its default row, `restore_metadata` with its empty row,
and `routine_layout` with its empty row. Later schema changes are new steps.

## Device key

- 32 random bytes from `kafkade_crypt::DatabaseKey::generate`, handed to Swift once through
  `new_device_key()`.
- Stored by Swift as today: Keychain generic password, service `com.kafkade.rook.database.v1`,
  account `database-key` for the first library or `database-key-generation-<uuid>` for a restored
  one, `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`.
- One key per library. A restore always makes a new key (D3); no two libraries share one.

## Open result

`Database::open` returns the database and an `OpenNotice`:

| Field | Meaning | Shown to the person |
| --- | --- | --- |
| `journal_repaired` | The shared code repaired a journal (L13) | Yes: a short note that an interrupted save was undone and the last completed change is kept |
| `key_check_repaired` | rook replaced a missing or mismatched key check (L10) | No |

## Refusals

`LibraryRefusal` is what rook reports when creating or opening doesn't give a usable library. Every
refusal leaves the files and the Keychain as they were.

| Source result | `LibraryRefusal` | Vault format row |
| --- | --- | --- |
| `OpenError::UnsafeEngine(_)` | `UnsafeDatabaseCode` | L1, L2, L3 |
| `OpenError::NotFound` | `NotFound` | L4 |
| `OpenError::NotEncrypted` | `NotEncrypted` | L5, L6 |
| `OpenError::ProbablyWrongKey` | `ProbablyWrongKey` | L7 |
| `OpenError::ProbablyDamaged` | `ProbablyDamaged` | L8 |
| `OpenError::WrongKeyOrDamaged` | `WrongKeyOrDamaged` | L9 |
| `OpenError::NeedsRepair` | `NeedsRepair` | L12, L14 |
| `OpenError::Busy` | `Busy` | L15 |
| `OpenError::AlreadyExists` | `AlreadyExists` | L16 |
| `OpenError::CantWrite` | `CantWrite` | — |
| `StoreError::UnmarkedNotEmpty`, `StoreError::UnmarkedNumbered` | `EarlierBuild` | — (runner) |
| `StoreError::Ahead` | `NewerBuild` | — (runner) |
| `StoreError::AnotherSet` | `NotRook` | — (runner) |
| `OpenError::File(_)`, `OpenError::Database(_)`, other `StoreError` | `Failed` | — |

`OpenError::KeyCheckNewer` (L17) and `KeyCheckFine` (L18) can't reach rook: it calls
`repair_key_check` only when the state is `NeedsRepair`. L11 opens normally and leaves the key check
alone.

## Restore metadata

`RestoreOperation` (`apple/Rook/RecoveryStorage.swift`, JSON beside the library) loses its `mode`
field: every operation is a generation. Its `target` always has `keyGeneration == generation`.
Metadata files written by earlier builds aren't read specially; no real ones exist.

State transitions are unchanged: `preparing` → `savingKey` → `activating` → verified on reopen →
cleanup, with the same interruption checkpoints except `restore.afterCommit`, which belonged to the
removed in-place mode.
