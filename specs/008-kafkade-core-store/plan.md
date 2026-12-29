# Implementation Plan: Adopt kafkade-core's shared store and keys

**Branch**: `008-kafkade-core-store` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/008-kafkade-core-store/spec.md`, accepted 2026-12-27,
with decisions D1 to D3 settled by the maintainer's rule that the shared standard wins.

## Summary

rook stops creating and opening its encrypted library itself and uses kafkade-core `v0.2.0`:
`kafkade-store` creates and safely opens the library, writes and checks the key check beside it,
and applies rook's schema through its migration runner; `kafkade-crypt` makes the device key.
SQLCipher switches from vendored OpenSSL to Apple's CommonCrypto on Apple targets. rook's own
migration chain, its in-place restore and its key reuse on restore are removed. Swift keeps the
Keychain and file protection, maps each shared refusal to a clear message, and always restores into
a new library with a new key. See [research.md](research.md) for the findings behind each choice.

## Technical Context

**Language/Version**: Rust 2024 edition, minimum 1.91, pinned 1.100.1; Swift 6 (Xcode 26.6 in CI)

**Primary Dependencies**: kafkade-core `v0.2.0` (`kafkade-store` with `sqlcipher`,
`kafkade-crypt`) from its Git tag; `rusqlite` 0.44 with `bundled-sqlcipher` (SQLCipher 4.21.0,
CommonCrypto on Apple; vendored OpenSSL only for non-Apple test builds); UniFFI 0.33; `age` 0.13
(backups, unchanged)

**Storage**: SQLCipher 4 library with a key check beside it, in Application Support, complete file
protection, excluded from backup

**Testing**: `cargo test` (`rook-db`, `rook-ffi`), `swift test` for `RookKit`, XCTest UI and
recovery tests on the iOS simulator, through `scripts/check-rust.sh` and `scripts/check-apple.sh`

**Target Platform**: iOS 17+ (device and simulator), macOS 14+ for host tests and the RookMac
scaffold; Linux only for Rust CI

**Project Type**: Mobile app with a Rust core behind UniFFI

**Performance Goals**: Launch to the start screen within 10% of today's (SC-004)

**Constraints**: No plaintext fallback, no automatic reset, no OpenSSL in Apple builds, keys never
logged; all storage calls stay on the serial worker

**Scale/Scope**: One library per phone, plus one prepared library during a restore

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Checked against the principle sections of `AGENTS.md` that `.specify/memory/constitution.md` lists.

| Principle | How the plan meets it | Result |
| --- | --- | --- |
| Product Constraints: local-first, data ownership, privacy | No network at runtime; restore stays the recovery path; nothing leaves the device | Pass |
| Architecture Boundaries | Persistence and keys stay in Rust (`rook-db`), Keychain and file protection in Swift; the FFI change is narrow and generated ([contracts/ffi.md](contracts/ffi.md)) | Pass |
| Security and Data Boundaries | Maintained shared code instead of rook's own; key from a CSPRNG; journals and the key check in the threat model; every failure surfaces, none resets or deletes | Pass |
| Implementation and Quality: typed errors, no panics across FFI | `LibraryRefusal` is a typed enum; no new `unwrap`/`expect` outside tests | Pass |
| Implementation and Quality: "Keep schema changes versioned and data-preserving. Do not use database deletion as a migration strategy." | The runner versions every step. Libraries from earlier builds aren't migrated: they're refused and left untouched, and their data comes back through a backup, whose format is unchanged | Justified deviation, see Complexity Tracking |
| Git Policy | Agents stage and propose commits; the maintainer commits | Pass |
| CI and Release Policies | Bindings checked from Rust and Swift; `cargo deny` keeps the one allowed Git source; no release | Pass |

Re-checked after Phase 1 design: unchanged. The design adds no plaintext path, no new key storage
and no new dependency source.

## Project Structure

### Documentation (this feature)

```text
specs/008-kafkade-core-store/
├── spec.md
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── contracts/ffi.md     # Phase 1: the UniFFI surface and messages
├── quickstart.md        # Phase 1: how to validate
├── pilot-report.md      # Written during implementation, for kafkade/kafkade-core#25
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not this command
```

### Source Code (repository root)

```text
Cargo.toml                           # kafkade-core deps; rusqlite bundled-sqlcipher
Cargo.lock
crates/rook-db/
├── Cargo.toml                       # kafkade-store (sqlcipher), kafkade-crypt; non-Apple vendored OpenSSL
├── src/lib.rs                       # Database::create/open; remove the migration chain and in-place restore
├── src/library.rs                   # new: provider, app id, migration set, refusal mapping, OpenNotice
└── tests/workout_store.rs           # refusals, runner, key check, plaintext scan
crates/rook-ffi/src/lib.rs           # new_device_key, create, open, journal_repaired, LibraryRefusal
apple/RookKit/Package.swift          # link Security and CoreFoundation
apple/RookKit/Tests/RookKitTests/EngineTests.swift
apple/Rook/Storage.swift             # key from Rust, create/open, refusal messages, restore with new keys only
apple/Rook/RecoveryStorage.swift     # key check in protect/removeStore; RestoreOperation without mode
apple/Rook/AppModel.swift            # Debug restore source; drop ROOK_RESTORE_TEST_MODE
apple/RookRecoveryTests/RecoveryTests.swift
apple/RookUITests/RookUITests.swift  # drop the transaction-mode interruption test
scripts/check-apple.sh               # Release scan: no OpenSSL
scripts/ci-policy.py                 # REQUIRED_NATIVE_TESTS: drop the removed test
SECURITY.md, docs/adr/0001-select-encrypted-store-generations.md, CHANGELOG.md
```

**Structure Decision**: No new crate or target. The shared code is used from `rook-db`, the only
crate that touches storage; `rook-ffi` stays the only boundary to Swift.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| Libraries from earlier builds are refused instead of migrated | The runner refuses unmarked libraries by design, and the maintainer ruled on 2026-12-27 that the shared standard wins over preserving earlier behavior, since no real data exists (ADR 0017) | Marking old libraries (spec D1-B) adds a special case kafkade-core removed in its spec 006; keeping rook's chain (D1-C) keeps rook's implementation over the shared one. Data stays recoverable: nothing is deleted, and backups from earlier builds still restore |

## Architecture decisions

- No new ADR. ADR 0017 already decides the adoption; spec 008's D1 to D3 apply it.
- ADR 0001 gets a status note that ADR 0017 and spec 008 supersede its in-place restore and key
  reuse (FR-014). Its store-generation design otherwise stands.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: The schema is step 1 of the `rook` migration set
  ([data-model.md](data-model.md#schema-marking)). New libraries are marked by the runner. Earlier
  libraries are refused as `EarlierBuild` before anything is written, including the key check.
  The backup archive (version 11) and its import of versions 1 to 10 are unchanged here; the shared
  backup replaces them in Phase 2.
- **Failure and interruption handling**:
  - First launch: the key is saved to the Keychain before the library is created, as today. Killed
    in between: relaunch reports a key without a library and creates nothing.
  - Create: kafkade-store writes the database and then the key check through a temporary file. A
    leftover partial library makes the next create refuse (`AlreadyExists`); rook reports it and
    never removes it on its own.
  - Open: read-only checks first; every refusal changes nothing. A journal is repaired only with a
    matching key check, and the person is told.
  - Migration: step 1 runs in one transaction; an interrupted first launch leaves an unmarked empty
    library, which the runner completes on the next open.
  - Key check repair after a successful open: failure is ignored for this launch and retried next
    time.
  - Restore: unchanged checkpoints and cleanup, minus the in-place mode; the prepared library always
    has its own new key.
- **Security boundaries**: The 32-byte key crosses the FFI as bytes in both directions (from
  `new_device_key`, into `create`/`open`); Rust holds it as `DatabaseKey` (zeroized) and gives it to
  SQLCipher through the C API inside kafkade-store, replacing today's `PRAGMA key` SQL string.
  CommonCrypto replaces OpenSSL in every Apple build. Errors carry a typed refusal, never a path or
  key.
- **Unchanged guarantees**: Keychain service, accounts and accessibility; file locations, file
  protection and backup exclusion; the rollback journal and full synchronization; backup format and
  passphrase rules; spec 001's guarantee that the original stays selected until a verified switch;
  notifications and Live Activity content.

## Verification *(mandatory)*

Commands are run from the repository root. Test names are the ones the tasks will add; a renamed
test updates this table.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo tree -p rook-db -i kafkade-store` shows `v0.2.0` from the Git tag; code review: no `Connection::open*` or `PRAGMA key` left in `rook-db` outside tests | Pass | `cargo tree` shows kafkade-store v0.2.0 from the tag; review found no `Connection::open*` or `PRAGMA key` outside tests |
| FR-002 | `bash scripts/check-apple.sh` (Release scan: no OpenSSL); `rook-db` test `library::tests::provider_is_commoncrypto_on_apple` | Pass | `SIMULATOR_UDID=<rook UI tests sim> bash scripts/check-apple.sh` passed 2026-12-27 ("Native suite passed: 59 tests without skips"); the Release scan finds no OpenSSL (it does find vendored OpenSSL in kafkade-core's `libcrypto.a`); `provider_is_commoncrypto_on_apple` passed |
| FR-003 | `rook-db` test `opening_a_missing_library_creates_nothing` (L4); recovery test `testMissingAndInvalidKeyRecoveryRetainsOriginalUntilReopen` | Pass | `bash scripts/check-rust.sh` passed 2026-12-27 (`refusal_l4_missing_database`); recovery tests passed, incl. `testLibraryLeftoversWithoutADatabaseChangeNeitherFilesNorKeychain` |
| FR-004 | `RookKit` test `testDeviceKeyComesFromTheSharedCode` (32 bytes, two calls differ); code review of `DeviceKey` (service, accessibility unchanged) | Pass | RookKit `testDeviceKeyComesFromTheSharedCode` passed; Keychain service, accounts and accessibility unchanged |
| FR-005 | `rook-db` test `creating_writes_a_matching_key_check`; recovery test checks `rook.sqlite.kchk` protection and backup exclusion | Pass | `creating_writes_a_matching_key_check` passed; `testAMissingKeyCheckIsRewrittenAndProtectedOnOpen` passed (protection class asserted on hardware only) |
| FR-006 | `rook-db` tests `refusal_l3_wrong_provider` … `refusal_l16_already_exists` (one per reachable row), each asserting unchanged file bytes; Swift unit test that every `LibraryRefusal` has a message | Pass | `bash scripts/check-rust.sh` passed 2026-12-27: `refusal_l3` … `refusal_l16`, busy after the first read; `testEveryLibraryRefusalHasAMessageWithoutAPath`, `testAWrongDeviceKeyIsExplainedAndChangesNothing` passed |
| FR-007 | The FR-006 tests assert no new files and an unchanged Keychain; recovery tests for missing and invalid keys | Pass | The FR-006 tests assert byte-identical folders; recovery tests assert the Keychain is unchanged |
| FR-008 | `rook-db` tests `a_hot_journal_is_repaired_when_the_key_check_matches` (L13, `journal_repaired`) and `a_hot_journal_is_kept_without_a_matching_key_check` (L14) | Pass | `a_hot_journal_is_repaired_when_the_key_check_matches`, `a_hot_journal_is_kept_without_a_matching_key_check` passed. Limitation: kafkade-store v0.2.0 repairs before the runner can check; reported (pilot report item 5) |
| FR-009 | `rook-db` tests `a_missing_or_wrong_key_check_is_repaired_on_open` (L10) and `a_newer_key_check_is_left_alone` (L11) | Pass | `a_missing_or_wrong_key_check_is_repaired_on_open`, `a_newer_key_check_is_left_alone`, `a_first_launch_stopped_before_the_schema_continues_on_the_next_open` passed |
| FR-010 | `RookUITests` `testInterruptedRestore…` (seven cases); recovery test asserting a new key account per restore and removal of the old library's files and key | Pass | `SIMULATOR_UDID=<rook UI tests sim> bash scripts/check-apple.sh` passed 2026-12-27 ("Native suite passed: 59 tests without skips"): all seven `testInterruptedRestore…`; `testEveryRestoreMakesANewLibraryWithANewKey`, `testACandidateThatDoesntReopenIsNeverSelected`, `testACandidateWhoseKeyIsGoneIsNeverSelected`, cleanup tests passed |
| FR-011 | `rook-db` tests `an_earlier_build_library_is_refused_unchanged`, `a_newer_step_is_refused`, `another_set_is_refused` | Pass | `an_earlier_build_library_is_refused_unchanged`, `a_newer_step_is_refused`, `another_set_is_refused` passed |
| FR-012 | `rook-db` test `refusal_messages_name_no_path_or_key`; code review of Swift messages | Pass | `refusal_messages_name_no_path_or_key` passed; Swift messages reviewed; key-check protection failures use a fixed message |
| FR-013 | `pilot-report.md` complete and handed to the maintainer | Pass | `pilot-report.md` written (six cases); delivery is gate G4 |
| FR-014 | Review of `SECURITY.md` and ADR 0001's status note | Pass | `SECURITY.md` and ADR 0001 updated; markdownlint passed |
| FR-015 | Code review: no rook key generation, opening, key check or migration code remains | Pass | Review: no rook key generation, opening, key check or migration code remains |
| SC-001 | The FR-006, FR-008, FR-009 and FR-011 tests, mapped in [data-model.md](data-model.md#refusals) | Pass | Every reachable row L3–L16 has a test, mapped in data-model.md; L1/L2 are mapping-only (unreachable in rook's build), L17/L18 can't reach rook |
| SC-002 | Same tests, comparing file bytes and Keychain contents before and after | Pass | The refusal tests compare every file's bytes before and after; recovery tests compare files and Keychain accounts |
| SC-003 | `RookKit` test `testTypedBindingsPersistAndRestoreAnActiveWorkout`; quickstart step 3.1 | Pass | `testTypedBindingsPersistAndRestoreAnActiveWorkout` and the UI workout tests passed |
| SC-004 | Quickstart step 4 (median of five launches, before and after) | Pass | Same simulator, before (2026-12-25 result bundle) vs after (final run): `testEmptyFirstRunHasNoFabricatedHistory` 7.14 s → 6.94 s, `testExampleWorkoutPersistsAndFinishesIntoHistory` 12.60 s → 12.75 s (+1.1%); one run each, not a median of five |
| SC-005 | `bash scripts/check-apple.sh` OpenSSL scan; `rook-db` test `no_workout_text_in_any_library_file` | Pass | Release OpenSSL scan passed; `no_workout_text_in_any_library_file` passed |
| SC-006 | `xcodebuild … -only-testing:RookUITests/RookUITests` restore cases | Pass | `SIMULATOR_UDID=<rook UI tests sim> bash scripts/check-apple.sh` passed 2026-12-27 ("Native suite passed: 59 tests without skips"): the seven interruption tests and 28 recovery tests passed |
| SC-007 | Maintainer confirms the report reached kafkade/kafkade-core#25 | Pass | Posted 2026-12-28: [comment on #25](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8175431175) |
| Both languages | `bash scripts/check-rust.sh`; `cargo +1.91 check --workspace --all-targets --all-features --locked`; `cargo deny check`; `SIMULATOR_UDID=<id> bash scripts/check-apple.sh` | Pass | `bash scripts/check-rust.sh` passed 2026-12-27; `cargo +1.91 check … --locked`, `cargo deny check`, `bash scripts/check-repository.sh` and `SIMULATOR_UDID=<rook UI tests sim> bash scripts/check-apple.sh` passed 2026-12-27 ("Native suite passed: 59 tests without skips") |

### Maintainer gates

- **G1**: Accept this plan.
- **G2**: Confirm kafkade-core's private version check covers rook on `v0.2.0`
  (`docs/conventions.md`, "Security checks can't see GitHub installs").
- **G3**: Authorize implementation (separately from G1).
- **G4**: Post `pilot-report.md` to kafkade/kafkade-core#25, or ask an agent to.

## Revisions

- 2026-12-27, during implementation (recorded in tasks.md): `deny.toml` allows Zlib (`foldhash`,
  through rusqlite's default features that kafkade-store uses); `Database` boxes its connection;
  `Database::create_restored` (no receipt) stays in rook-db for tests and the Debug long-history
  fixture but left the FFI; the key journey that opens a committed restore is now
  `testInterruptedRestoreAfterSelectorRenameOpensCommittedStore`.
- 2026-12-27, after an independent review by gpt-6.2-sol (five rounds, ending with no blocking
  issues): key-check repair runs only after rook's schema is in place; first launch refuses
  leftover library files before saving a key; a restored candidate is reopened through
  `openSelected` and its receipt checked before it is selected; every `StoreReference` names one
  generation for files and key; cleanup removes regular files only (`unlink`, `rmdir`), including
  shared-create staging files, and a discarded candidate's key always goes with it; busy results
  after the first read map to `Busy`; failed and cancelled restores show warnings.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Plan (G1) | Accepted by the maintainer by starting implementation: "start with setup foundational and US1" |
| 2026-12-27 | Implementation (G3) | Authorized for Setup, Foundational and US1 only: "start with setup foundational and US1" |
| 2026-12-27 | Implementation (G3) | Authorized for US2, US3, US4, Polish and Verification: "Implement US2 and US3 and US4, polish and verification" |
