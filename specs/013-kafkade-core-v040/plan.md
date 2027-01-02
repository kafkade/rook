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

**Constraints**: Never create, reset or blank a library; refusals change no file (rollback and
kafkade-store's lease file aside, L29, L35, L36); one lease per path per process; messages without paths, keys, ids or content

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
| Shared code (spec 008's guiding rule) | rook uses kafkade-core's lease, folder sort, categories, Keychain calls, cover and child helper and removes its own; one departure, removing an obsolete library's lease file, was approved with the plan and is reported (R3) | Pass (approved 2026-12-31) |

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
| FR-001 | `cargo tree -i kafkade-store`, `cargo tree -e dev -i kafkade-testkit`; committed `Package.resolved`; `cargo deny check` | Pass | `cargo tree -i kafkade-store` and `-e dev -i kafkade-testkit`: 0.4.0; `Package.resolved`: 0.4.0 at cc5f892; `cargo deny check` ok |
| FR-002 | Every existing storage, recovery, restore and UI test unchanged in meaning | Pass | `bash scripts/check-rust.sh`; `check-apple.sh`: 81 native tests; changed expectations listed in Revisions |
| FR-003 | `cargo test -p rook-db shared_checks`; C2 over new messages | Pass | Shared checks C1–C4 in `cargo test -p rook-db`; C2 covers `OutOfSpace` |
| FR-004 | App-hosted test: `verifyProtection(.unreadable(…))` refuses; review that every launch, restore and selection path verifies protection before opening anything (no test hook in the app) | Pass | `testAnUnreadableProtectionReportIsRefused`; review: all five `protectLibraries` calls in `Storage.swift` go through `verifyProtection`: one when storage is first located, before anything opens; four right after a library opens or is made, before its snapshot is read or the selector is written, so a refusal shows nothing and selects nothing |
| FR-005 | `workout_store` tests: hot rollback journal at five standings; refused libraries differ only by the rollback | Pass | `libraries_rook_accepts_open_after_a_rollback`, `libraries_rook_refuses_after_a_rollback_keep_their_last_commit` |
| FR-006 | Two-process tests through `kafkade_testkit::child`; busy past the wait; killed holder; lease file never removed for a selected library | Pass | `a_library_another_process_holds_is_busy_after_the_wait`, `open_libraries_share_the_lease_and_a_killed_holder_frees_it`, `a_lease_on_a_missing_folder_is_not_found_and_creates_nothing`, rook-ffi lease test, `testCleanupRemovesFilesSharedCreateLeftInACandidate`, `testEveryRestoreMakesANewLibraryWithANewKey` |
| FR-007 | Review: one `coverScenesWhenInactive`, no per-screen cover; quickstart 4.1 | Pass (automated); manual deferred to kafkade/kafkade-core#64 | One `coverScenesWhenInactive` in `RookApp.swift`, no other cover in `apple/Rook`; `testTheAppSwitcherShowsRooksCover` passed; quickstart 4.1 by hand deferred to kafkade/kafkade-core#64 |
| FR-008 | Review: no own folder sort, Keychain query or `Command` spawning; tests pass on the shared replacements | Pass | Review: no own folder sort, Keychain query or `Command` spawning left |
| FR-009 | Unit tests mapping busy and each `SqliteFailure` category; `testEveryLibraryRefusalHasAMessageWithoutAPath` with `.outOfSpace` | Pass | `busy_and_failure_categories_map_to_refusals`; `testEveryLibraryRefusalHasAMessageWithoutAPath` with `.outOfSpace` |
| FR-010 | `ScriptedKeychain` and any other conformer compile with `exists` and `list` | Pass | `ScriptedKeychain` provides `exists` and `list`; app and tests build |
| FR-011 | Pilot report comment on kafkade/kafkade-core#25 | Pass | Posted 2027-01-01 from [pilot-report.md](pilot-report.md): [comment](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289088845) |
| FR-012 | Review of `SECURITY.md`, `docs/dependencies.md`, `CHANGELOG.md`; `bash scripts/check-repository.sh` | Pass | `SECURITY.md`, `docs/dependencies.md`, `CHANGELOG.md` updated; `bash scripts/check-repository.sh` passed |
| SC-001 | `bash scripts/check-rust.sh`; `SIMULATOR_UDID=<id> bash scripts/check-apple.sh`; the PR's CI run | Pass | `bash scripts/check-rust.sh`; `SIMULATOR_UDID=5CC1ECE4-93D4-4E75-8DAE-BD7DB9A81EC9 bash scripts/check-apple.sh`: 81 native tests without skips; `CI Pass` succeeded on #177 |
| SC-002 | FR-004's tests | Pass | FR-004's test and review |
| SC-003 | FR-005's tests | Pass | FR-005's tests |
| SC-004 | FR-006's tests | Pass | FR-006's two-process tests |
| SC-005 | Quickstart 4.1 (manual: the app switcher can't be captured by XCUITest) | Deferred to kafkade/kafkade-core#64 | Quickstart 4.1 by hand deferred; the presented-workout case passes in `testTheAppSwitcherShowsRooksCover` |
| SC-006 | Review; `check-apple.sh` Release scan | Pass | Review; `check-apple.sh` Release scan passed |
| SC-007 | Same-simulator timing of `testEmptyFirstRunHasNoFabricatedHistory` and `testExampleWorkoutPersistsAndFinishesIntoHistory` against spec 010 | Pass | Same simulator (5CC1ECE4): 6.996 s (spec 010: 7.00 s), 12.86 s (12.56 s, +2.4%) |

### Maintainer gates

- **G1**: Accept this plan, including research R3 (rook removes an obsolete library's lease file).
- **G2**: Authorize implementation.

## Revisions

- 2026-12-31, after `/speckit-analyze` (approved by the maintainer): the spec now matches R3 (rook
  removes an obsolete library's lease file) and allows the lease file where it says "changes
  nothing"; new task T017 makes the refusal tests' folder comparisons ignore the lease file; T016
  audits opening one library twice in a process; T011 names how its libraries are built; a lease file
  that can't be made for lack of space or permission maps to `OutOfSpace` or `CantWrite`; the pilot
  report is posted by the maintainer.
- 2026-12-31, after a second `/speckit-analyze` (approved by the maintainer): FR-004's launch check is
  the function test plus a review of every call site, with no test hook in the app; T004 also updates
  the recovery tests' `FileProtector.inspect` helpers; T026 no longer runs parallel to T025, which
  edits the same file; T018 cites `LibraryLease`'s wait; FR-002 and SC-001 allow the lease's file.
- 2026-12-31, implementation notes (no design change):
  - One process holds a library once, so every second open of the same path was audited (T016).
    Two `workout_store` tests now close before reopening. The recovery tests' `assertMatches`
    checks a restored library through the repository that has it open, by a Debug-only
    `RookRepository.testMatches`, instead of opening it a second time; three tests that open a
    second repository, standing in for a relaunch, close the first one before. The app itself never
    opened a library twice.
  - Opening takes the lease exclusively, so a second process can't open a library another has open;
    a shared holder can join. The L33 test uses a plain shared holder for the second process.
  - A killed writer leaves a hot journal only when its uncommitted change spills to the database, so
    T011's child adds an uncommitted table to its header change. SQLCipher encrypts each page it
    writes afresh, so a refused library is compared with its last commit by header, schema and row
    counts, and every other file byte for byte (SC-003).
  - rook's busy helper went entirely: busy arrives as `StoreError::Busy` from the migration runner
    or the lease, and the existing test that holds a write lock outside the lease still sees `Busy`.
    `OpenError::Database` maps by category as `StoreError` does.
  - `LibraryLease` also has `release()`, so removal releases the lease at a known point; the
    contract lists it.
  - FR-007 changes one UI test's expectation: `testTheAppSwitcherShowsRooksCover` now finds one
    cover above the presented workout instead of two (SC-001 exception, as for FR-004, FR-005,
    FR-009).
  - rusqlite without default features drops foldhash, so the `Zlib` licence allowance in
    `deny.toml` and its row in `docs/dependencies.md` went.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Plan (G1) | Maintainer approved the plan, including research R3. Implementation not yet authorized. |
| 2026-12-31 | Implementation (G2) | Maintainer authorized implementation with `/speckit-implement`. |
| 2027-01-01 | Verification | Maintainer posted the pilot report on kafkade/kafkade-core#25 and deferred quickstart 4.1 by hand to kafkade/kafkade-core#64; no result reported there yet. Spec marked Implemented (merged in #177). |
