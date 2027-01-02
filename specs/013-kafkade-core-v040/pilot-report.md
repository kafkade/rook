# Pilot report draft: rook on kafkade-core v0.4.0

A draft for the maintainer to post on kafkade/kafkade-core#25 (spec FR-011). Nothing here is
posted by an agent.

## What rook adopted

- `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` from the `v0.4.0` tag, and KafkadeKit
  `0.4.0`, the same commit (`cc5f892`).
- The lease, as the conventions say: `Lease::exclusive` while rook inspects, creates, repairs and
  migrates a library, then `Lease::shared` while it is open (D1 = A).
- `Opened::header`: rook classifies the header opening read after a rollback, so a library behind
  a hot journal is accepted or refused in the same open (L29, L30).
- `StoreError::Busy`, `LeaseError` and `SqliteFailure::category()`, with a new out-of-space
  refusal and message.
- `FolderInspection`: storage that can't be read back is refused, never taken as protected.
- `coverScenesWhenInactive` once, at the scene's root.
- `KeychainStore.exists` and `list`, and `kafkade_testkit::child`.

## What rook removed

- Its own folder sort (name lists and `LibraryPaths` matching): `kafkade_store::folder`.
- Its Debug-only Keychain queries (`SecItemCopyMatching`, `SecItemDelete`): `list` and `delete`.
- Its matching of SQLite's busy and error codes: `StoreError::Busy` and the categories.
- Its child-process helpers in three process-termination tests (`Command`, environment variables,
  boundary-file polling): `kafkade_testkit::child`.
- Its privacy cover on each sheet and full-screen cover (23 places, plus its own modifier): one scene cover.
- Its 0.3-second retry of a busy open: the lease and the busy timeout already wait.
- The `Zlib` licence allowance, which only foldhash needed through rusqlite's default features.

## Special cases

1. **Removing an obsolete library's lease file (research R3).** The vault format says the store
   never removes the lease's file (L35), and the conventions say never to remove it, nor the
   folder, while another process may hold it. rook removes whole library folders when a restore
   replaces a library or discards a candidate. It takes the exclusive lease, removes the library's
   files and leftovers, then removes the lease's file and the folder last, while still holding
   the lease, and only when nothing else is left in the folder; never for a selected or open
   library. Leaving the file would leave a folder per restore and break the first-launch rule
   that storage holds exactly one library folder. A shared remove in kafkade-store would replace
   this.
2. **No downgrade from exclusive to shared (research R2).** `Lease` has no downgrade, so between
   dropping the exclusive lease and taking the shared one another process could take the lease.
   rook is one process, so the gap is theoretical. A downgrade, or a way to take shared while
   holding exclusive, would close it.
3. **Two processes can't open one library at once.** Because opening takes the lease exclusively,
   a second process's open waits while the first has the library open shared, then reports busy.
   A reader that only holds the lease shared can join. That is the conventions' design; it is
   worth saying in the conventions for the planned Mac review app.
4. **One process holds a library once.** A second `Database` on the same path in the same process
   waits for the lease and reports busy. rook's own tests opened a library twice in two places and
   checked a restored library with a second engine while the app had it open; they now close
   first or check through the open engine. Worth a line in the conventions' move list.
5. **A header change alone doesn't make a hot journal in tests.** A child that changes only
   `application_id` or `user_version` and calls `cache_flush` leaves a journal whose header magic
   is still zero, so SQLite doesn't treat it as hot. rook's test adds an uncommitted table so the
   pages spill. A testkit helper that leaves a hot journal would save every app this.
6. **A rolled-back SQLCipher page isn't byte-identical.** SQLCipher encrypts each page it writes
   afresh, so after a rollback the restored page's bytes differ while what it holds doesn't. rook's
   "refused libraries change only by the rollback" test compares the header, schema and row counts,
   and every other file byte for byte.
7. **rook's own statements still report busy without rook matching codes.** rook's journal-mode
   and receipt statements run under the exclusive lease, and the migration runner reports busy as
   `StoreError::Busy`, so rook no longer needs to recognise SQLite's busy code itself. The existing
   test that holds a write lock outside the lease still sees `Busy`.
