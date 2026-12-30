# Implementation Plan: Adopt kafkade-core v0.3.0: inspect, and create a library only once it is migrated

**Branch**: `010-kafkade-core-v030` | **Date**: 2026-12-29 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/010-kafkade-core-v030/spec.md`, accepted 2026-12-29
with D1 B (resume an interrupted first launch by kafkade-core's rule) and D2 A (refuse a library
with no rook migrations).

## Summary

rook moves to kafkade-core `v0.3.0` for Rust and Swift. `Database::create` passes rook's migration
set and last step to the new `create`, so a library appears only once migrated, and maps
`CreateError` to rook's refusals with one new outcome, "created but not opened". `Database::open`
inspects first and refuses a library rook won't accept, including one with no rook migrations (D2),
before anything is touched. A first launch now makes the library's folder before saving its key,
and an interrupted one is resumed on the next launch: Swift finds the single unselected library
folder, and a new Rust `resume` creates when none of the library's files is there, reusing the
saved key, or opens otherwise (D1). rook's own lists of library file names and leftover prefixes
go; one Rust function sorts a folder's names by kafkade-store's `LibraryPaths`. See
[research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024 (minimum 1.91, pinned 1.100.1); Swift 6, Xcode 26.6 in CI

**Primary Dependencies**: kafkade-core `v0.3.0`: `kafkade-crypt`, `kafkade-store` (`sqlcipher`),
`kafkade-testkit` (dev only), Swift `KafkadeKit` (`KafkadeKeychain`, `KafkadeProtection`);
rusqlite (`bundled-sqlcipher`); UniFFI 0.33

**Storage**: SQLCipher libraries in `Application Support/Rook/stores/<library_id>/rook.sqlite`, keys
in device-only Keychain items; unchanged

**Testing**: `cargo test` (rook-db unit, `workout_store`, `shared_checks`; rook-ffi), XCTest recovery
and UI tests on the iOS simulator, through `scripts/check-rust.sh` and `scripts/check-apple.sh`

**Target Platform**: iOS 17+, macOS 14+ host tests and the RookMac scaffold, Linux Rust CI

**Project Type**: Mobile app with a Rust core behind UniFFI

**Performance Goals**: Launch within 10% of spec 009's measurement (SC-005), with one extra
read-only inspection per launch

**Constraints**: Never create where a library file is; never recreate a selected library; never a
new key over existing files; messages without paths, keys, ids or content; serialized launch

**Scale/Scope**: One library per phone, plus a candidate during a restore

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle (`AGENTS.md`) | How the plan meets it | Result |
| --- | --- | --- |
| Product Constraints | Offline, no account; an interrupted first launch recovers without data loss; restore unchanged | Pass |
| Architecture Boundaries | The create-or-open rule lives in Rust beside kafkade-store; Swift keeps layout, selector and Keychain; two narrow FFI additions | Pass |
| Security and Data Boundaries | Never reset, replace or blank a library; a saved key reused only by the vault format's rule; refusals leave files unchanged; no new secret crosses the FFI | Pass |
| Implementation and Quality: data-preserving schema changes | Schema unchanged. A library with no rook migrations is refused, not migrated (D2); none exists outside tests (guiding rule, ADR 0017) | Justified |
| Git Policy | Agents stage and propose commits | Pass |
| CI and Release Policies | Bindings checked from both languages; shared checks in CI; new native tests registered; `Unreleased` entry, no release | Pass |

Re-checked after Phase 1 design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/010-kafkade-core-v030/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/interfaces.md
├── checklists/requirements.md
└── tasks.md            # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml, Cargo.lock                     # v0.3.0 tags
crates/rook-db/src/library.rs              # CreateError mapping; Unfinished, CreatedNotOpened; folder contents
crates/rook-db/src/lib.rs                  # create with set and step; inspect in open; resume
crates/rook-db/src/shared_checks.rs        # resume interruption check (C3, C4)
crates/rook-db/tests/workout_store.rs      # D2 test replaces the "continues" test
crates/rook-ffi/src/lib.rs                 # resume, library_folder_contents, refusal variants
apple/project.yml                          # KafkadeKit 0.3.0
apple/Rook.xcodeproj/.../Package.resolved  # KafkadeKit 0.3.0
apple/Rook/Storage.swift                   # first-launch order; candidate and resume in reconcile
apple/Rook/RecoveryStorage.swift           # candidate lookup; removeStore by folder contents
apple/Rook/LibraryRefusal+Message.swift    # two messages
apple/RookRecoveryTests/RecoveryTests.swift, scripts/ci-policy.py
SECURITY.md, docs/dependencies.md, docs/release-alpha.md, CHANGELOG.md
```

**Structure Decision**: No new crate, target or module.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| A library with no rook migrations is refused rather than migrated | `v0.3.0` never publishes one, so it can't be rook's new library (D2); no real data exists | Migrating it would keep a compatibility path the guiding rule removes |

## Architecture decisions

- No new ADR. ADR 0017 covers the adoption; spec 010's D1 and D2 apply kafkade-core's launch and
  key-reuse rules.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Schema, layout, selector, Keychain items and backup format
  unchanged ([data-model.md](data-model.md)). New libraries are migrated before they appear (R2).
  Libraries with no rook migrations are refused unchanged (D2, R4).
- **Failure and interruption handling**: First launch: id → folder → key saved → create → protect
  → selector (R6). A stop before the key leaves an empty folder; after it, a folder and key; during
  create, only leftovers; after the link, a library at rook's step. Each is resumed by D1 (R5). A
  `create` that published but didn't return is `CreatedNotOpened`; trying again opens it. Restore
  keeps spec 001's order; a candidate that failed after publishing is discarded by its cleanup.
- **Security boundaries**: No key leaves Swift except into `RookEngine` as today. A saved key is
  reused only for the unselected candidate with none of its library files present (vault format).
  A key is made for an existing id only when its folder has no library files and no key. A missing
  selected library is never recreated. Inspection and folder classification change no file and
  carry names only.
- **Unchanged guarantees**: Bundle id, Keychain service and item names (ADR 0012, spec 009); safe
  opening and its refusals (spec 008); spec 001's interrupted-restore guarantees; folder protection
  and the cover (spec 009); serialized storage on the `RookRepository` actor (R8).

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo tree -i kafkade-store` / `-i kafkade-testkit` show `v0.3.0` (testkit dev only); committed `Package.resolved` shows KafkadeKit `0.3.0`; `cargo deny check` | Pass | `cargo tree` shows kafkade-store and kafkade-testkit v0.3.0 `?tag=v0.3.0#b8be6546`, testkit dev-only and absent from rook-ffi; `Package.resolved` KafkadeKit 0.3.0 @b8be654; `cargo deny check` ok (2026-12-29) |
| FR-002 | Review: one `kafkade_store::create` call with `&MIGRATIONS, MIGRATIONS.last_step()`; `cargo test -p rook-db` | Pass | `Database::create` is the one `kafkade_store::create` call, with `&MIGRATIONS, MIGRATIONS.last_step()`; `fresh_stores_start_at_the_migration_sets_last_step`, `a_new_library_is_migrated_with_a_matching_key_check` pass |
| FR-003 | Unit test mapping each `CreateError` variant to its refusal; `testEveryLibraryRefusalHasAMessageWithoutAPath` | Pass | `creation_failures_say_whether_the_library_is_there`; `testEveryLibraryRefusalHasAMessageWithoutAPath` with `.unfinished` and `.createdNotOpened` |
| FR-004 | `workout_store` tests for each refused standing leave files byte-identical; existing open, repair and busy tests pass | Pass | Existing `a_newer_step_is_refused`, `another_set_is_refused`, `an_earlier_build_library_is_refused_unchanged`, repair and busy tests pass with inspection first; `a_library_with_no_rook_migrations_is_refused_unchanged` |
| FR-005 | Recovery tests: first-launch resume cases and `testAMissingSelectedLibraryIsNeverRecreated` | Pass | `testAnInterruptedFirstLaunchFinishesOnTheNextLaunch`, `testAFirstLaunchFolderRookCantUseIsRefusedUnchanged`, `testAMissingSelectedLibraryIsNeverRecreated` |
| FR-006 | Rust test of `library_folder_contents` (exact names, look-alikes unexpected); `testCleanupRemovesFilesSharedCreateLeftInACandidate`; review: no suffix or prefix lists in Swift | Pass | `folder_contents_use_kafkade_stores_exact_names`; `testCleanupRemovesFilesSharedCreateLeftInACandidate` keeps `rook.sqlite.creating-a1b2`; review: no name lists in `apple/Rook/` |
| FR-007 | Review: every storage call stays on the `RookRepository` actor; `SECURITY.md` note | Pass | Review: every library call is in `Storage.swift` on the `RookRepository` actor; `SECURITY.md` says so |
| FR-008 | `a_library_with_no_rook_migrations_is_refused_unchanged` | Pass | `a_library_with_no_rook_migrations_is_refused_unchanged` (with and without a key check); failed before T023 |
| FR-009 | Every interrupted-restore recovery and UI test | Pass | Recovery suite 40/40 and the full native suite, including the interrupted-restore UI tests |
| FR-010 | `cargo test -p rook-db shared_checks`, incl. `c3_c4_an_interrupted_first_launch_resumes` | Pass | Seven `shared_checks` tests pass in `check-rust.sh`, including `c3_c4_an_interrupted_first_launch` and `c3_c4_an_interrupted_first_launch_resumes` |
| FR-011 | C2 `secrecy::check` over new messages; refusal message tests in Rust and Swift | Pass | `c2_no_key_in_error_text` with both new refusals; refusal message tests in Rust and Swift |
| FR-012 | Pilot report comment on kafkade/kafkade-core#25 | Pass | [Pilot report comment](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8209915348) |
| FR-013 | Review of `SECURITY.md`, `docs/dependencies.md`, `docs/release-alpha.md`, `CHANGELOG.md`; `bash scripts/check-repository.sh` | Pass | SECURITY.md, docs/dependencies.md, docs/release-alpha.md, CHANGELOG.md updated; `bash scripts/check-repository.sh` passed |
| SC-001 | Recovery tests over every first-launch stop: one library, one key item, selector set; or a refusal for non-candidates | Pass | `testAnInterruptedFirstLaunchFinishesOnTheNextLaunch` (four stop states: one library, one key, selector set) and `c3_c4_an_interrupted_first_launch_resumes` (every point and tick) |
| SC-002 | Recovery tests: refusals leave files unchanged; `testAMissingSelectedLibraryIsNeverRecreated` | Pass | `testAFirstLaunchFolderRookCantUseIsRefusedUnchanged` (files and Keychain unchanged), `testAMissingSelectedLibraryIsNeverRecreated` |
| SC-003 | `c3_c4_an_interrupted_first_launch` and the resume check: no library below rook's step after any stop | Pass | `c3_c4_an_interrupted_first_launch`: "not found" before the link, a library at rook's step after |
| SC-004 | The pull request's CI run (`Rust validation`, `Apple validation`, `CI Pass`) | Pass | PR #165, run [52677656163](https://github.com/kafkade/rook/actions/runs/52677656163): \"Rust validation\", \"Apple validation\", \"Minimum Rust validation\", \"Dependency policy\", \"Repository hygiene\" and `CI Pass` passed |
| SC-005 | Same-simulator timing of `testEmptyFirstRunHasNoFabricatedHistory` and `testExampleWorkoutPersistsAndFinishesIntoHistory` against spec 009 | Pass | Same simulator as spec 009 (5CC1ECE4): `testEmptyFirstRunHasNoFabricatedHistory` 6.95 s → 7.00 s, `testExampleWorkoutPersistsAndFinishesIntoHistory` 12.42 s → 12.56 s (one run each) |
| SC-006 | Review for Swift name lists; `check-apple.sh` Release scan for `KafkadeTestSupport`/`kafkade_testkit` | Pass | No Swift name lists (T032); `check-apple.sh` Release scan passed |
| Both languages | `bash scripts/check-rust.sh`; `cargo +1.91 check --workspace --all-targets --all-features --locked`; `cargo deny check`; `bash scripts/check-repository.sh`; `SIMULATOR_UDID=<id> bash scripts/check-apple.sh` | Pass | `bash scripts/check-rust.sh` passed; `cargo +1.91 check --workspace --all-targets --all-features --locked` passed; `cargo deny check` ok; `bash scripts/check-repository.sh` passed; `SIMULATOR_UDID=5CC1ECE4-… bash scripts/check-apple.sh` exit 0: 73 native tests without skips, every required identity passed (2026-12-29) |

### Maintainer gates

- **G1**: Accept this plan.
- **G2**: Authorize implementation.

## Revisions

- 2026-12-29 (implementation): T010 checks a new library's header (migrated, objects, matching key
  check) from the integration tests, because rook's migration set is crate-private; the exact last
  step stays checked by `fresh_stores_start_at_the_migration_sets_last_step`. T025 needed no new
  test: the existing newer, another-set and earlier-build refusal tests already assert every file
  unchanged and pass with the inspection first. The resume shared check makes the library's folder
  before resuming, as the app's fresh first launch does: `create` doesn't make it, while `inspect`
  reports a missing folder as `Absent`.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Plan (G1) | Accepted by the maintainer: "accept plan and /speckit-tasks" |
| 2026-12-29 | Implementation (G2) | Authorized for all tasks: "/speckit-implement" |
