# Pilot report: rook on kafkade-core v0.2.0

For kafkade-core's Phase 1 stop and check
([kafkade/kafkade-core#25](https://github.com/kafkade/kafkade-core/issues/25)), from rook's
[spec 008](spec.md). rook is the Standard-policy pilot: a random device key in the Keychain, no
password. It adopted `kafkade-crypt` (database key, key check) and `kafkade-store` (create, safe
opening with `Repair::AllowIfKeyCheckMatches`, key-check repair, migration runner) from the
`v0.2.0` tag, with SQLCipher 4.21.0 on CommonCrypto.

## Special cases

1. **rusqlite's default features come in through kafkade-store.** `kafkade-store` depends on
   `rusqlite = "0.44"` with default features, so an app that turns them off still gets them. For
   rook that added `hashlink`'s `foldhash` (Zlib), which needed a new `cargo deny` allowance, and
   rusqlite's statement cache made `Connection` large enough that Clippy's `result_large_err`
   refused rook's `Result<(), (Database, Error)>`; rook boxed its connection. Suggestion:
   `default-features = false` in `kafkade-store`, with only the features it needs.
2. **A non-Apple provider only for tests.** rook ships CommonCrypto only, but runs its Rust tests
   on Linux CI, so it selects `Provider::OpenSsl` and vendored OpenSSL with
   `cfg(not(target_vendor = "apple"))`. Nothing changes in kafkade-core; other Apple apps with
   Linux CI will need the same two lines, which `docs/conventions.md` could show.
3. **The runner check before key-check repair.** To leave a library the runner refuses (one from a
   build before adoption) completely unchanged, rook calls `MigrationSet::progress` before
   `Library::repair_key_check`, so the repair can't write a `.kchk` beside a library it then
   refuses. The ordering isn't stated in kafkade-store's docs; it could be.
4. **Key-check files in app cleanup.** rook's restore cleanup removes a library's files by name, so
   it had to learn `<db>.kchk` and the `<db>.kchk.tmp-*` files kafkade-store writes while
   replacing a key check. A public helper listing a library's files would keep apps from
   hard-coding the temporary-file prefix.

5. **A journal is repaired before the runner can look.** With
   `Repair::AllowIfKeyCheckMatches`, `open` repairs a hot journal before returning, so an app
   can't ask the runner whether it accepts the library (for example one from a newer version)
   until after that repair. The repair is the L13 rollback SQLite itself would make and loses no
   committed data, so rook accepts it, but a library rook then refuses has been rolled back. An
   API that reports `NeedsRepair` together with the header values (`application_id`,
   `user_version`) read from the journal's original page 1 would let apps check first.
6. **Contention after the first read.** Safe opening's read-only probe passes while another
   connection holds a write lock, and the busy result then surfaces from the runner as
   `StoreError::Database` or `StepFailed` with `SQLITE_BUSY`. rook maps those to its own busy
   refusal; `OpenError::Busy` doesn't cover them. A `StoreError::Busy` would make this uniform.

None of these needed a change to the vault format.
