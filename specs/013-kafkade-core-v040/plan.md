# Implementation Plan: Adopt kafkade-core v0.4.0: the pilots' fixes, and rook's own copies removed

**Branch**: `013-kafkade-core-v040` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/013-kafkade-core-v040/spec.md`, accepted 2026-12-31
with D1 = A (the lease as the conventions say).

## Summary

rook moves to kafkade-core `v0.4.0` for Rust and Swift. Its Rust `Database` takes the library's lease
exclusively while it inspects, creates, repairs and migrates, then holds it shared while open; a
small `LibraryLease` object covers removing an obsolete library, whose lease file rook removes last
(research R2, R3). Opening classifies the header that opening returns, so a library behind a rollback
is accepted or refused in the same open (R4). Busy and SQLite failures come from kafkade-store's
categories, with a new out-of-space refusal (R5). A protection report that can't be read is refused
(R6). One scene-level cover replaces the cover on each sheet (R7). rook's own folder sort, Keychain
queries in tests, SQLite-code reduction and child-process helpers go (R8–R10). See
[research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024 (minimum 1.91, pinned 1.100.1); Swift 6, Xcode 26.6 in CI

**Primary Dependencies**: kafkade-core `v0.4.0`: `kafkade-crypt`, `kafkade-store` (`sqlcipher`),
`kafkade-testkit` (dev only), Swift `KafkadeKit` (`KafkadeKeychain`, `KafkadeProtection`,
`KafkadeTestSupport` in tests); rusqlite (`bundled-sqlcipher`, no `cache`); UniFFI 0.33

**Storage**: SQLCipher libraries in `Application Support/Rook/stores/<library_id>/rook.sqlite`, keys
in device-only Keychain items; unchanged, plus kafkade-store's `rook.sqlite.lease`

**Testing**: `cargo test` (rook-db unit and `workout_store`, `shared_checks`, rook-ffi); RookKit host
tests; app-hosted recovery tests and UI tests on the iOS simulator; through `scripts/check-rust.sh`
and `scripts/check-apple.sh`

**Target Platform**: iOS 17+, macOS 14+ host tests and the RookMac scaffold, Linux Rust CI

**Project Type**: Mobile app with a Rust core behind UniFFI

**Performance Goals**: Launch within 10% of spec 010's timing (SC-007); a lease take is one file lock

**Constraints**: Never create, reset or blank a library; refusals change no file (rollback aside,
L29); one lease per path per process; messages without paths, keys, ids or content

**Scale/Scope**: One library per phone, plus a candidate during a restore

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle (`AGENTS.md`) | How the plan meets it | Result |
| --- | --- | --- |
| Product Constraints | Offline, no account; nothing the lifter does changes except clearer refusals and a cover that can't miss a sheet | Pass |
| Architecture Boundaries | Opening, classifying, the lease and error mapping stay in Rust beside kafkade-store; Swift keeps layout, removal order, Keychain and the cover; the UniFFI change is narrow (one refusal, one field, one object) | Pass |
| Security and Data Boundaries | Unreadable protection refused, never assumed; no reset, replacement or new key over existing files; refusals change nothing but a rollback the format allows (L29); no new secret crosses the FFI | Pass |
| Implementation and Quality | Typed refusals; no schema or archive change; every existing recovery test kept | Pass |
| Git Policy | Agents stage and propose commits | Pass |
| CI and Release Policies | Bindings checked from Rust and Swift; shared checks in CI; any new app-hosted test registered in `REQUIRED_NATIVE_TESTS`; `Unreleased` entry, no release | Pass |
| Shared code (spec 008's guiding rule) | rook uses kafkade-core's lease, folder sort, categories, Keychain calls, cover and child helper and removes its own; one departure, removing an obsolete library's lease file, is proposed for approval and reported (R3) | Needs approval (G1) |

Re-checked after Phase 1 design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/013-kafkade-core-v040/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/interfaces.md
├── checklists/requirements.md
└── tasks.md            # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml, Cargo.lock                      # v0.4.0 tags
crates/rook-db/src/library.rs               # error mapping by category and busy; OutOfSpace; folder sort via kafkade_store::folder
crates/rook-db/src/lib.rs                   # Database holds the lease; open classifies opened.header; unboxed connection;
                                            #   child-process tests through kafkade_testkit::child
crates/rook-db/src/shared_checks.rs         # updated for v0.4.0 interfaces if needed
crates/rook-db/tests/workout_store.rs       # rollback standings, lease, categories
crates/rook-ffi/src/lib.rs                  # OutOfSpace, LibraryFolderContents.lease, LibraryLease
apple/project.yml                           # KafkadeKit 0.4.0
apple/Rook.xcodeproj/.../Package.resolved   # KafkadeKit 0.4.0 (force-added)
apple/Rook/RookApp.swift, Theme.swift and every view with rookPrivacyCover()  # one scene cover
apple/Rook/RecoveryStorage.swift            # verifyProtection; removeStore under LibraryLease
apple/Rook/Storage.swift                    # Keychain list/delete in Debug; no busy retry
apple/Rook/LibraryRefusal+Message.swift     # .outOfSpace
apple/RookRecoveryTests/RecoveryTests.swift # ScriptedKeychain exists/list; protection and cleanup tests
scripts/ci-policy.py                        # any new app-hosted test
SECURITY.md, docs/dependencies.md, CHANGELOG.md
```

**Structure Decision**: No new crate, target or module.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| rook removes an obsolete library's lease file (R3), which the store itself never does | Restore cleanup removes whole library folders; a lease-only folder would accumulate and break the first-launch rule (spec 010, D1) | Leaving the file needs a new exception in rook's folder checks and grows storage with every restore; a shared remove isn't in `v0.4.0` |

## Architecture decisions

- No new ADR. ADR 0017 covers the adoption; this spec's D1 applies the conventions' lease rule. R3 is
  a plan-level departure for approval and for the pilot report, not a lasting trade-off of rook's own.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Schema, migration set, archive, selector, Keychain items and backup
  unchanged ([data-model.md](data-model.md)). The lease's file appears beside each library when first
  taken. An older rook build would count it as an unexpected name, but older builds already can't
  open a library at migration step 2 (spec 012); no real data exists (ADR 0017).
- **Failure and interruption handling**: The lease is released when the process ends (L34), so no stop
  locks rook out. A refused library behind a rollback keeps only the rollback (L29). Removal holds the
  exclusive lease throughout; a stop part way leaves the folder with some files, which the next cleanup
  finishes, as today. Busy past the wait refuses without changing anything.
- **Security boundaries**: Unreadable protection refuses (R6). No key leaves Swift except into
  `RookEngine` as today. The lease needs no key and reads no library file. Keychain `list` returns
  names only, in Debug fixtures only.
- **Unchanged guarantees**: Bundle id, Keychain service and item names (ADR 0012, spec 009); safe
  opening and refusals (spec 008); create and resume (spec 010); spec 001's interrupted-restore
  guarantees; serialized storage on the `RookRepository` actor.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo tree -i kafkade-store`, `cargo tree -e dev -i kafkade-testkit`; committed `Package.resolved`; `cargo deny check` | Pending | |
| FR-002 | Every existing storage, recovery, restore and UI test unchanged in meaning | Pending | |
| FR-003 | `cargo test -p rook-db shared_checks`; C2 over new messages | Pending | |
| FR-004 | App-hosted test: `verifyProtection(.unreadable(…))` refuses; launch with an unreadable report opens nothing | Pending | |
| FR-005 | `workout_store` tests: hot rollback journal at five standings; refused libraries differ only by the rollback | Pending | |
| FR-006 | Two-process tests through `kafkade_testkit::child`; busy past the wait; killed holder; lease file never removed for a selected library | Pending | |
| FR-007 | Review: one `coverScenesWhenInactive`, no per-screen cover; quickstart 4.1 | Pending | |
| FR-008 | Review: no own folder sort, Keychain query or `Command` spawning; tests pass on the shared replacements | Pending | |
| FR-009 | Unit tests mapping busy and each `SqliteFailure` category; `testEveryLibraryRefusalHasAMessageWithoutAPath` with `.outOfSpace` | Pending | |
| FR-010 | `ScriptedKeychain` and any other conformer compile with `exists` and `list` | Pending | |
| FR-011 | Pilot report comment on kafkade/kafkade-core#25 | Pending | |
| FR-012 | Review of `SECURITY.md`, `docs/dependencies.md`, `CHANGELOG.md`; `bash scripts/check-repository.sh` | Pending | |
| SC-001 | `bash scripts/check-rust.sh`; `SIMULATOR_UDID=<id> bash scripts/check-apple.sh`; the PR's CI run | Pending | |
| SC-002 | FR-004's tests | Pending | |
| SC-003 | FR-005's tests | Pending | |
| SC-004 | FR-006's tests | Pending | |
| SC-005 | Quickstart 4.1 (manual: the app switcher can't be captured by XCUITest) | Pending | |
| SC-006 | Review; `check-apple.sh` Release scan | Pending | |
| SC-007 | Same-simulator timing of `testEmptyFirstRunHasNoFabricatedHistory` and `testExampleWorkoutPersistsAndFinishesIntoHistory` against spec 010 | Pending | |

### Maintainer gates

- **G1**: Accept this plan, including research R3 (rook removes an obsolete library's lease file).
- **G2**: Authorize implementation.

## Revisions

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
