# Research: Adopt kafkade-core v0.3.0

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md)

Sources: kafkade-core `v0.3.0` (`b8be654`): `CHANGELOG.md`, `docs/conventions.md` ("Using a release in
an app"), `docs/vault-format.md` ("Local library", rows L21–L28),
`specs/010-store-inspect-create/contracts/store.md` and `crates/kafkade-store/src/create.rs`; rook at
`fb37302`.

## R1: What v0.3.0 changes for rook

- **Decision**: Take every `kafkade-*` crate and `KafkadeKit` from `v0.3.0`. Change rook's one call
  to `create`; adopt `inspect`, `LibraryPaths` and `Leftover`; nothing else in rook's use of
  kafkade-core changes.
- **Rationale**: The release breaks only `create` (now `create(path, key, app, provider, set,
  step) -> Result<Library, CreateError>`). `open`, `Repair`, `KeyCheckState`, the runner,
  `kafkade-crypt` and the testkit's interface are unchanged. The two fixes (opening no longer opens
  the database file outside SQLite, and no stray `-shm`/`-wal` on open) need no change in rook. No
  Swift source changed between `v0.2.2` and `v0.3.0`; `KafkadeKit` moves only so one release
  supplies everything, as the conventions require.
- **Alternatives considered**: Rust only, leaving `KafkadeKit` at `0.2.2` — rejected; the
  conventions pin both to one release.

## R2: Where rook's schema is applied

- **Decision**: `Database::create` calls `kafkade_store::create(…, &MIGRATIONS,
  MIGRATIONS.last_step())`, then the existing `prepare` (connection settings, `migrate`, receipt
  read). `migrate` there is a no-op for a new library and stays because `open` shares `prepare`.
- **Rationale**: The library is migrated under its temporary name before it is linked into place,
  so a library at the path has always reached rook's creation step (SC-003). rook's step 1 is plain
  DDL and inserts, which need none of `prepare`'s pragmas. `prepare` then sets
  `journal_mode = DELETE`, which matches the rollback-journal database `create` makes.
- **Alternatives considered**: Removing `migrate` from `prepare` and calling it only in `open` —
  more churn for no behaviour change.

## R3: How creation failures map

- **Decision**: `CreateError::NotCreated(e)` maps through the existing `From<OpenError>`
  (`AlreadyExists` stays `AlreadyExists`). `Migration(e)` maps through `From<StoreError>` (busy stays
  `Busy`, anything else `Failed`). `PublishedWithoutKeyCheck(_)` and `Published(_)` map to a new
  refusal, `CreatedNotOpened`: the library is there and a later open succeeds or refuses on its own
  terms.
- **Rationale**: FR-003. The person can act on "created but not opened" (try again) differently
  from "couldn't set up" (nothing there). On a first launch, "Try again" reaches D1's resume, which
  opens the published library; in a restore, the candidate is discarded by spec 001's cleanup as
  any failed preparation is.
- **Alternatives considered**: Opening the published library immediately inside `create` — it
  would duplicate D1's open path and hide a failure that kafkade-store already reported.

## R4: Inspecting at every open

- **Decision**: `Database::open` first calls `kafkade_store::inspect`. For `Database::Readable(header)`
  it checks `header.standing(&MIGRATIONS)` and refuses `NotStarted` (D2, new refusal `Unfinished`),
  `Newer` (`NewerBuild`), `AnotherSet` (`NotRook`) and `Unmarked*` (`EarlierBuild`) before
  `kafkade_store::open`. Every other state goes to `kafkade_store::open` with
  `Repair::AllowIfKeyCheckMatches`, which stays the authority for refusals and repair. After any
  repair the existing `MIGRATIONS.progress` check runs again and now also refuses
  `Progress::Empty` (D2).
- **Rationale**: FR-004 and the conventions' launch order (inspect, then open). Refusing a library
  rook won't accept from the inspection report touches nothing, not even a journal repair. A
  library with a hot journal can't report its header until repaired, so the post-repair check
  still covers it.
- **Alternatives considered**: Only the post-open `progress` check — it meets D2 but keeps rook
  outside the conventions' order and discards the inspection API rook would otherwise use only for
  D1. Cost: one extra read-only open per launch, measured against SC-005.

## R5: Resuming an interrupted first launch (D1 B)

- **Decision**: Swift finds the candidate; Rust decides create-or-open.
  - Swift (`reconcile`, no selector, no restore operation): the candidate exists only when the
    storage folder holds exactly `stores/` and `stores/` holds exactly one folder whose name is a
    valid library id (not a link). Anything else is refused as today.
  - Swift classifies the folder through Rust (`library_folder_contents`): any unexpected name
    refuses. With no saved key: library files present → refuse as a missing key; none → make and
    save a new key under the same id. Then it calls `RookEngine.resume`.
  - Rust `Database::resume`: `inspect`; if `present.any_library_file()` is false, `create` (which
    removes creation leftovers); otherwise `open` (R4). Then Swift protects the folder and writes
    the selector, as a first launch does.
- **Rationale**: kafkade-core's key-reuse rule (vault format, "Reusing a saved key") is evaluated in
  one place, next to `create`, and is covered by the Rust shared checks (FR-010). Swift keeps what
  it owns: the storage layout, the selector and the Keychain. A selected library never reaches this
  path, so a missing selected library is still reported (FR-005).
- **Alternatives considered**: The whole decision in Swift with `inspect` exposed over UniFFI — a
  wider FFI record for no gain. An intent file written before the key — a new rook format that
  kafkade-core's rule makes unnecessary.

## R6: First-launch order

- **Decision**: New library id → create the library's folder → new key → save key → create →
  protect → selector. Today the key is saved before the folder exists.
- **Rationale**: With the folder first, every stop after it leaves a candidate D1 can find, so no
  Keychain item is ever orphaned: a stop before the key is saved leaves an empty folder (fresh key,
  same id), and a stop after leaves the folder and key (reuse). Today a stop between saving the key
  and making the folder leaves an item for an id no folder names, and the next launch makes a second
  id.
- **Alternatives considered**: Keeping the order and accepting an orphaned item — breaks spec 009's
  SC-001 ("exactly one device-key item per library on disk").

## R7: Library files and leftovers by kafkade-store's names

- **Decision**: One Rust function, `library_folder_contents(database_path)`, lists a library's
  folder and sorts each name into library files (`LibraryPaths`' five names), leftovers
  (`LibraryPaths::leftover`, exact names only) and unexpected. Swift's `removeStore` and D1 use it;
  `librarySuffixes`, `sharedWritePrefixes` and `isSharedWriteFile`'s prefix match go. Swift keeps its
  regular-file, symlink and path checks before removing anything.
- **Rationale**: FR-006 and the guiding rule. `v0.3.0` makes only `.creating-` or `.kchk.tmp-`
  followed by exactly 16 lowercase hexadecimal digits (and `-journal` for a creation) leftovers;
  rook's prefix match would treat `rook.sqlite.creating-a1b2` as one. Such a name is now
  unexpected, and the folder is kept.
- **Alternatives considered**: Re-implementing the exact-name rule in Swift — a second copy of a
  rule kafkade-core owns.

## R8: Serialized launch

- **Decision**: No change. `RookRepository` is an actor; `reconcile`, restore and every engine call
  run on it, one at a time, and rook has no other process that opens the library (the Live Activity
  target reads no library). Recorded in `SECURITY.md`.
- **Rationale**: FR-007; the conventions require it for `inspect` and `create`.

## R9: Shared checks on v0.3.0

- **Decision**: `c3_c4_an_interrupted_first_launch` keeps its check ("not found" before, a library
  after), now true because the library appears only when linked. A new
  `c3_c4_an_interrupted_first_launch_resumes` runs the first launch, then after every stop runs
  `resume` and requires a library at rook's last step that holds no workout, with C4's scan before
  it.
- **Rationale**: FR-010. Points and ticks reach only rook's own connections; the steps inside
  `create` are stopped at by kafkade-store's own tests (testkit README).

## R10: Tests that change

- `workout_store.rs` `a_first_launch_stopped_before_the_schema_continues_on_the_next_open` is
  replaced by `a_library_with_no_rook_migrations_is_refused_unchanged` (D2), built with the test's
  raw SQLCipher helper and no tables.
- `RecoveryTests.testCleanupRemovesFilesSharedCreateLeftInACandidate` uses exact leftover names
  and asserts that short look-alikes are kept.
- `RecoveryTests.testAnExistingKeyItemIsNeverReplaced`: the library's folder now exists, empty,
  with no selector (R6).
- New recovery tests are added to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`.
