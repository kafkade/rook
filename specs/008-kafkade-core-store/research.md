# Research: Adopt kafkade-core's shared store and keys

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Date**: 2026-12-27

Each item records what was found, from which source, and the decision it leads to. Sources are files
in this repository, kafkade-core at `v0.2.0` (local checkout at `71e50a6`), and the Cargo registry
copies of the crates rook already locks.

## R1: Which kafkade-core release, and how to install it

- **Found**: kafkade-core `v0.2.0` (2026-12-27) carries `kafkade-crypt` (database key, key check)
  and `kafkade-store` (create, safe open, key-check repair, migration runner). Its
  `docs/conventions.md` "Using a release in an app" gives the dependency lines: a Git dependency on
  the tag with `version`, `kafkade-store`'s `sqlcipher` feature, and the app's own `rusqlite`
  SQLCipher feature. rook's `deny.toml` already allows exactly this Git source with
  `required-git-spec = "tag"`. toku and fond use `kafkade-store` the same way at `v0.1.0`.
- **Decision**: Add `kafkade-crypt` and `kafkade-store` to `[workspace.dependencies]` from
  `https://github.com/kafkade/kafkade-core`, `tag = "v0.2.0"`, `version = "0.2.0"`, and commit the
  updated `Cargo.lock`. No Swift package: `KafkadeKit` has no module rook needs yet
  (kafkade/kafkade-core#23).
- **Alternatives**: A path dependency (conventions: "Local paths are for trying things out. Don't
  merge them"); crates.io (not published yet).
- **Follow-up**: GitHub installs are invisible to `cargo deny`'s advisory check; kafkade-core's
  private version check is the only warning (conventions "Security checks can't see GitHub
  installs"). Confirming rook is covered is a maintainer step (plan, gate G2).

## R2: SQLCipher on CommonCrypto, and the minimum version

- **Found**: `libsqlite3-sys` 0.41.0 (locked by rook and kafkade-core) builds bundled SQLCipher
  with `-DSQLCIPHER_CRYPTO_CC` and links `Security` and `CoreFoundation` when host and target are
  both Apple and neither vendored OpenSSL nor a system OpenSSL is selected (`build.rs`, the
  `is_apple` branch). rook's lock has `sqlcipher-src` 4.21.0, which meets kafkade-store's minimum
  4.21.0 (`engine.rs`, L2). Today rook selects `bundled-sqlcipher-vendored-openssl` for every
  target (`Cargo.toml`).
- **Decision**: The workspace `rusqlite` uses `bundled-sqlcipher`. Only on non-Apple targets does
  `rook-db` add `bundled-sqlcipher-vendored-openssl`, through a
  `[target.'cfg(not(target_vendor = "apple"))'.dependencies]` entry, so that Linux CI can still run
  the Rust tests. Apple builds (iOS device, simulator, macOS host tests) never compile OpenSSL.
  rook names its provider with `cfg`: `Provider::CommonCrypto` on Apple targets,
  `Provider::OpenSsl` elsewhere, and only the Apple one ships.
- **Alternatives**: Run Rust tests only on macOS (moves the Rust job off Linux, slower and costlier);
  link a system OpenSSL on Linux (an unpinned dependency, against vendoring).
- **Consequence**: SQLCipher stays at the locked 4.21.0. Moving to 4.22.0, which kafkade-core's own
  lock also carries, isn't needed and isn't part of this change.

## R3: Linking CommonCrypto into the Apple targets

- **Found**: The iOS and Mac targets already link `-framework Security` (`apple/project.yml`
  `OTHER_LDFLAGS`), for the Keychain. `RookKit`'s Swift package links only `rook_ffi`
  (`apple/RookKit/Package.swift`), and its macOS host tests (`swift test`) will now need the
  frameworks that the static library's SQLCipher uses. Static libraries don't carry `rustc-link-lib`
  directives to Xcode or SwiftPM.
- **Decision**: Add `.linkedFramework("Security")` and `.linkedFramework("CoreFoundation")` to
  `RookKit`'s linker settings, and `-framework CoreFoundation` to the targets that link `rook_ffi`
  if the build reports missing symbols. Regenerate the project with
  `ROOK_BUNDLE_ID=com.kafkade.rook xcodegen generate` (through `scripts/build-apple.sh`).

## R4: Creating and opening through kafkade-store

- **Found**: `kafkade_store::create(path, key, app, provider)` makes the encrypted database and its
  key check `<db>.kchk`, writes page 1 only, and refuses if the database, a journal or the key
  check exists (L16). `kafkade_store::open(path, key, app, provider, repair)` never creates, checks
  read-only first, keys through the C API, and returns `Opened { library, key_check, repaired }` or
  an `OpenError` (`outcome.rs`). The returned connection has no busy timeout and no app pragmas.
  `Library::repair_key_check` writes a fresh key check; it refuses a newer one (L17) or one that
  already matches (L18).
- **Decision**: `rook-db` replaces `Database::open_with_mode` with two entry points,
  `Database::create` and `Database::open`, both in a new `library` module:
  1. call the shared `create` or `open` with rook's `AppId` (`rook`) and provider, and
     `Repair::AllowIfKeyCheckMatches` when opening (D2);
  2. on the returned connection, set rook's connection settings as today: `foreign_keys = ON`,
     `temp_store = MEMORY`, `journal_mode = DELETE`, `synchronous = FULL`, busy timeout 3 s;
  3. run the migration set (R5), before any temporary table, as the runner's documentation asks;
  4. only after the runner accepts the library, repair the key check when it was `NeedsRepair`
     (FR-009). A failed repair isn't logged; the library still opens and the repair is tried
     again on the next open (spec edge case "disk full").
  `Database::open` returns the database and an `OpenNotice { journal_repaired, key_check_repaired }`.
- **Alternatives**: Repairing the key check before migrating (would write a `.kchk` beside a library
  the runner then refuses, against FR-011 "left unchanged").

## R5: The migration set

- **Found**: `MigrationSet::new(name, steps)` with `Migration { step, name, sql }`; the runner keeps
  the step in `user_version` and the set's mark in `application_id`, runs each step as one
  transaction, and refuses an unmarked database with tables (`UnmarkedNotEmpty`), an unmarked one
  with a step number (`UnmarkedNumbered`), another set (`AnotherSet`) and a newer step (`Ahead`)
  (`error.rs`). rook's current create path is one SQL batch that makes schema 12 (`lib.rs`
  `open_with_mode`, `schema == 0` arm); the other arms migrate schemas 1 to 11 and use
  `before_migration_commit` hooks only for tests.
- **Decision**: One set, `rook`, with step 1 `initial_schema` holding today's schema 12 creation
  SQL (tables, the unique active-workout index, and the three default rows), without its
  `BEGIN`/`COMMIT` or `user_version`. Remove `SCHEMA_VERSION` and the schema constants,
  `migrate_exercise_catalog`, `migrate_entered_units`, `migrate_routine_layout`, `bump_schema`, the
  `before_migration_commit` hooks, and their tests (D1). A future schema change adds step 2.
- **Refusals**: `UnmarkedNotEmpty` and `UnmarkedNumbered` mean a library from a build before this
  change → `EarlierBuild`; `Ahead` → `NewerBuild`; `AnotherSet` → `NotRook`. Each closes the library
  without writing anything.

## R6: The device key

- **Found**: Swift makes the key with `SecRandomCopyBytes` (`Storage.swift` `DeviceKey.generate`)
  and stores it as a generic password under service `com.kafkade.rook.database.v1`, account
  `database-key` or `database-key-generation-<uuid>`, `WhenUnlockedThisDeviceOnly`.
  `kafkade_crypt::DatabaseKey::generate()` makes 32 random bytes with `getrandom`, zeroized on drop.
- **Decision**: A new FFI function `new_device_key() -> Vec<u8>` wraps `DatabaseKey::generate`.
  Swift calls it wherever it generated a key, and keeps its Keychain code, service, accounts and
  accessibility unchanged (ADR 0012, N-07). Keys cross the FFI as 32-byte `Vec<u8>`; Rust checks the
  length and turns them into a `DatabaseKey`, zeroizing the vector.
- **Alternatives**: Keep `SecRandomCopyBytes` (rook's own implementation where kafkade-core has one,
  against FR-015).

## R7: Restore under the format's rules (D3)

- **Found**: `Storage.restore` has two modes. `transaction` (an open, readable library and no
  earlier attempt) writes the backup into the open library through `restoreBackupWithId`;
  `generation` prepares a new store under `stores/<uuid>/` with `createRestoredWithId`, reusing the
  current key generation when a key exists and generating one otherwise. Native tests interrupt at
  `metadata.afterWrite`, `metadata.afterSync`, `restore.afterPrepare`, `key.afterSave`,
  `selector.beforeActivate`, `selector.afterRename`, `restore.afterReopen`, and, for transaction
  mode, `restore.afterCommit` (`RookUITests.swift`). The `ROOK_RESTORE_TEST_MODE` launch variable
  picks the mode in Debug (`AppModel.swift`).
- **Decision**: Every restore is a generation with a new key: `target` is always
  `StoreReference(generation: id, keyGeneration: id)`, the key comes from `new_device_key()`, and
  the key is saved at the existing `key.beforeSave`/`key.afterSave` checkpoints. Remove the
  transaction branch, `RestoreOperation.mode`, `ROOK_RESTORE_TEST_MODE`, the `restore.afterCommit`
  test, and in Rust `restore_backup`, `restore_backup_with_id` and `create_restored` (without id).
  `create_restored_with_id` creates through `Database::create`, then imports the archive and writes
  the receipt in one transaction, as today.
- **Cleanup**: `RecoveryFiles.removeStore` allows and removes `rook.sqlite.kchk` and any leftover
  `rook.sqlite.kchk.tmp-*` with the database and its journals. Unused key generations are removed as
  today, which now covers every replaced library.

## R8: File protection and backup exclusion for the key check

- **Found**: `RecoveryFiles.protect(url)` sets `FileProtectionType.complete` and excludes the file
  from backup; it runs on the database after create, open and restore. Store directories are created
  with complete protection. kafkade-store writes the key check through a temporary file and a
  rename (`files.rs`).
- **Decision**: Call `protect` on the key check wherever it is called on the database, and after a
  key-check repair. The key check holds no workout content, but it is tied to the key and belongs
  with the library.

## R9: Errors across the FFI and into the UI

- **Found**: `RookError` has `Operation`, `Backup`, `Storage`, `ExistingStore` and `Conflict`, each
  with a Rust-made message. Swift turns open problems into `StorageFailure.recovery(message)` and
  shows them on the recovery screen (`Storage.swift`).
- **Decision**: Add `RookError::Library { refusal: LibraryRefusal }` with a `uniffi::Enum`
  `LibraryRefusal`: `UnsafeDatabaseCode`, `NotFound`, `NotEncrypted`, `ProbablyWrongKey`,
  `ProbablyDamaged`, `WrongKeyOrDamaged`, `NeedsRepair`, `Busy`, `CantWrite`, `AlreadyExists`,
  `EarlierBuild`, `NewerBuild`, `NotRook`, `Failed`. Swift owns the wording, localizable, in one
  `LibraryRefusal` extension, and every message names the likely cause and the next step
  ([contracts/ffi.md](contracts/ffi.md)). Messages carry no path, key, key check or content
  (FR-012). `Busy` is retried once after a short wait before it is shown.

## R10: Evidence for "no OpenSSL" and "no plaintext"

- **Found**: `scripts/check-apple.sh` already scans the Release binaries for debug-only strings.
  `crates/rook-db/tests/workout_store.rs` has `encrypted_journal_does_not_contain_workout_text`.
- **Decision**: Extend the Release scan to fail if the app binary contains OpenSSL's version
  string or `OPENSSL_` symbols, and add a Rust test that logs a synthetic workout and checks that
  neither the database, its journal nor the key check contains its exercise name or note.

## R11: The pilot report

- **Found**: kafkade-core's roadmap asks each pilot to report special cases to the stop and check
  (kafkade/kafkade-core#25). Agents don't change issues unless asked.
- **Decision**: Keep `pilot-report.md` in this spec's folder while implementing, listing each
  special case (so far: R2's OpenSSL provider for Linux-only tests). The maintainer posts it to #25
  or asks an agent to.
