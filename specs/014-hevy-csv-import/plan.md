# Implementation Plan: Import Hevy CSV

**Branch**: `014-hevy-csv-import` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/014-hevy-csv-import/spec.md` (accepted
2027-01-01; D1 = A, D2 = A)

## Summary

Add Hevy's workout export to spec 012's import. Rust recognizes Hevy's header beside
Strong's three layouts (research R1, R8), reads its stated units, dates, end times, set
types, exercise notes and supersets into spec 012's rows (R2–R5), and from there the
existing grouping, matching, fingerprinting, preview, commit and removal run unchanged.
A workout already imported from the other app is skipped by start minute and name and
listed (D2 = A, R7). `ImportSource` gains Hevy, so the archive moves to version 13 (R9).
Swift replaces **Import from Strong** with one **Import workouts** row that takes either
app's file (D1 = A), and the preview and Imported history name the app.

## Technical Context

**Language/Version**: Rust 1.91 minimum, 1.100.1 pinned; Swift with Xcode 26.6 (CI)

**Primary Dependencies**: UniFFI 0.33, serde/serde_json, sha2 (all existing). No new
dependency: dates are fixed forms read by hand, as for Strong (R3).

**Storage**: SQLCipher library through kafkade-store v0.4.0; no table change (batches are
JSON bodies). Archive version 12 → 13. Migration step 3 only if plan decision P1 = A.

**Testing**: `cargo test` (rook-core, rook-db, rook-ffi) with synthetic Hevy fixtures; the
ignored fuzz and release-mode scale tests extended to Hevy; RookKit host tests for the
renamed bindings; one new XCUITest; existing UI and accessibility tests moved to the new
row identifier

**Target Platform**: iOS 17+ iPhone (simulator for CI)

**Project Type**: Mobile app with a Rust core

**Performance Goals**: 1,000 workouts / 30,000 sets: preview under 5 s, import under 10 s,
app responsive (SC-002), as for Strong

**Constraints**: Offline; untrusted input within spec 012's limits; no write before
confirmation; one transaction per import or removal; nothing from the file logged; rules
in Rust; Strong imports behave exactly as before apart from the row's name and D2

**Scale/Scope**: 1 reader added to `rook-core::import` (header, row, grouping rules);
2 engine methods renamed and 1 enum value added; archive v13; Hevy aliases as research R10
finds; 1 SwiftUI screen renamed and reworded; 4 documents updated

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
| --- | --- | --- |
| I. AGENTS.md governs | Read in full; no template conflict | Pass |
| II. Product truth and scope | Cites R-24, R-23, R-19, N-01, N-03, N-04, N-05, N-08 and ADR 0004/0006; within #34; supersets (#39) out of scope | Pass |
| III. Approval gates | Spec accepted with D1 = A, D2 = A on 2027-01-01; this plan and P1 await approval; implementation needs its own | Pass |
| IV. Evidence over claims | Verification row per FR and SC; one-source and unverified facts marked and checked in quickstart 6 or left unverified | Pass |
| V. Git and tracker boundaries | Branch from the hook; work staged, uncommitted | Pass |
| VI. Specs are not releases | Unreleased entries only; release notes must call out archive 13 (and step 3 with P1 = A) | Pass |
| Product constraints | Offline; additive; the file stays on device and in memory; no telemetry | Pass |
| Architecture boundaries | Reading, matching, cross-app comparison and building in Rust; Swift picks the file, presents, passes choices; binding change checked from Rust and Swift | Pass |
| Security and data | Untrusted input bounded and fuzzed with Hevy seeds; encrypted storage unchanged; no copy of the file kept; nothing logged | Pass |
| Implementation and quality | Typed errors reused; no `unwrap` in user paths; versioned, data-preserving archive bump with round-trip tests; Strong digests unchanged | Pass |
| CI and release | New UI test added to `REQUIRED_NATIVE_TESTS`; existing test identities unchanged; no tag or release | Pass |

Re-check after Phase 1 design: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/014-hevy-csv-import/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── engine-import.md # UniFFI changes
│   └── import-screen.md # screen changes, identifiers, wording
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
```

### Source Code (repository root)

```text
crates/rook-core/src/import.rs            # plan_import (renamed); Hevy header and rows; set-index
                                          #      restarts and superset gathering; Hevy digest part;
                                          #      cross-source skip (R7); source on the preview
crates/rook-core/src/lib.rs               # ImportSource::Hevy; ARCHIVE_VERSION 13
crates/rook-core/data/exercises.json      # Hevy-name aliases (R10)
crates/rook-core/tests/fixtures/hevy/     # new: synthetic files, names.txt, README.md
crates/rook-db/src/lib.rs                 # renamed operations; parse_archive reads 12 as 13
crates/rook-db/src/library.rs             # migration step 3 (only if P1 = A)
crates/rook-db/tests/import_scale.rs      # a Hevy run
crates/rook-ffi/src/lib.rs                # renamed methods; ImportSource::Hevy; preview fields
apple/Rook/ImportWorkouts.swift           # renamed from ImportStrong.swift; wording per contract
apple/Rook/BackupsSettings.swift          # "Import workouts" row
apple/Rook/AppModel.swift, Storage.swift  # renamed calls
apple/RookKit/Tests/RookKitTests/EngineTests.swift  # renamed methods; a Hevy import
apple/RookUITests/RookUITests.swift       # import-workouts; new Hevy UI test and fixture
apple/RookAccessibilityUITests/AccessibilityUITests.swift  # import-workouts
scripts/ci-policy.py                      # REQUIRED_NATIVE_TESTS entry
docs/csv-import.md                        # Hevy layout, cross-app rule
docs/archive-format.md                    # version 13
docs/adr/0006-data-interchange-formats.md # amendment note (Architecture decisions)
SECURITY.md, PRODUCT.md, CHANGELOG.md, docs/release-alpha.md (R-24 status)
```

**Structure Decision**: The existing layout, as spec 012: rules in `rook-core`, storage
and transactions in `rook-db`, the boundary in `rook-ffi`, the interface in `apple/Rook`.
The Hevy reader lives in the same `import` module so both readers produce one row type.

## Complexity Tracking

None: no constitution violations.

## Architecture decisions

- **ADR 0006 amendment (Proposed with this plan)**: Hevy's workout export is read by its
  header; its units come from its column names; and a workout imported from one app is
  skipped when the other app's file has it with the same start minute and name (spec
  D2 = A, research R7). Written during implementation as a dated "Amended" note at the
  top of ADR 0006, like spec 012's, once the maintainer accepts it with this plan.
- **Plan decision P1: mark libraries holding a Hevy import for older builds** (open).
  A Hevy batch is stored in the existing `imports` table, which a build from spec 012
  knows. Such a build would open the library, fail to read the batch's `"hevy"` source,
  and report a storage error; nothing is changed (research R9).
  - **Options**: A: add migration step 3 (`import_sources`, SQL `SELECT 1;`), run on every
    open, so builds that know two steps refuse the library with "made by a newer rook"
    and ask for an update, as spec 012's step 2 did. Costs one step that changes no
    structure, which kafkade-store allows. B: no step; an older build shows a storage
    error on a library with a Hevy import. C: no step now; older builds aren't in use
    and no real data exists, so accept B's behaviour until a later step adds structure.
  - **Recommendation**: A. An older build then says what's wrong instead of looking like
    a damaged library, and it's the path spec 012 already tested. B and C leave a
    misleading error if an earlier build is ever installed over this one.
  - **Status**: Open
- No new ADR: the source value is within ADR 0006's "source tag".

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Archive 13 adds the `"hevy"` source value; version 12
  reads unchanged; a version 13 backup is refused by older builds with the existing
  "newer rook version" message. With P1 = A, step 3 marks every library on its next open;
  older builds then refuse it as `NewerBuild`, never altering it. Strong batches and their
  digests are unchanged, so every existing import stays "already imported". The release
  notes call out archive 13 (and step 3). Tests: archive 12 → 13; 13 round trip with a
  Hevy batch; step 3 (if chosen) on a step-2 library with imports.
- **Failure and interruption handling**: Unchanged from spec 012: preview reads only;
  import and removal are each one transaction re-checking the preview's fingerprint; a
  full disk reports `Storage` and changes nothing.
- **Security boundaries**: Unchanged: the file is untrusted plaintext, crosses the FFI
  boundary as bytes and lives only in memory; the Hevy reader is bounded by the same
  limits and fuzzed; issue reasons are fixed sentences with line numbers only; nothing
  about an import is logged.
- **Unchanged guarantees**: encryption at rest (N-02); backup and restore; existing
  workouts, routines, exercises and settings (spec 012, FR-005); Strong imports' reading,
  keys and digests; the CSV and JSON exports apart from the archive version; every screen
  except Your data's row and the import screens' wording.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | UI test `testHevyImportPreviewsThenAddsWorkouts`; quickstart 3.6 (airplane mode) | Pending | |
| FR-002 | Rust tests reusing spec 012's preview, choices, commit and removal with Hevy fixtures; spec 012's tests pass through `plan_import` | Pending | |
| FR-003 | Rust test: Hevy header in any order and case; missing required column refused; unknown columns listed | Pending | |
| FR-004 | Rust test: each weight and distance unit combination; entered units stored; no unit needed at commit; UI test sees no unit picker | Pending | |
| FR-005 | Rust tests: grouping by start and title; end time; description as note; file order | Pending | |
| FR-006 | Rust tests: exercise blocks by title and set-index restart; superset gathering; exercise notes | Pending | |
| FR-007 | Rust test: set types, values per measure, RPE, completed | Pending | |
| FR-008 | Rust test over `fixtures/hevy/names.txt` (SC-006); library alias uniqueness test | Pending | |
| FR-009 | Rust tests: same Hevy file twice; newer file; changed workout; after deleting an imported workout; after restore; Strong digests unchanged | Pending | |
| FR-010 | Rust tests: Strong then Hevy, Hevy then Strong; listed as imported from the other app; re-import after removal adds them | Pending | |
| FR-011 | Rust test: batch source Hevy; removal of one source's batch leaves the other's; UI test finds "Hevy ·" in Imported history | Pending | |
| FR-012 | Rust tests: unknown header refused with the new message; a Strong header never read as Hevy or the reverse | Pending | |
| FR-013 | Fixture-based Rust tests above; `cargo test --locked -p rook-core import_fuzz -- --ignored` with Hevy seeds | Pending | |
| FR-014 | UI test opens **Import workouts**; accessibility audits with `import-workouts`; VoiceOver and largest text by hand (quickstart 3.6) | Pending | |
| FR-015 | Review: Swift passes bytes, choices and zone spans only; reading and matching in `rook-core::import` | Pending | |
| FR-016 | Review of `docs/csv-import.md`; markdownlint | Pending | |
| SC-001 | Quickstart 3.5 | Pending | |
| SC-002 | `cargo test --locked --release -p rook-db import_scale -- --ignored --nocapture` (Hevy run) | Pending | |
| SC-003 | Rust interruption tests with a Hevy file (spec 012's commit-boundary tests); quickstart 5 on a device | Pending | |
| SC-004 | Rust test and UI test: a second Hevy import adds 0 | Pending | |
| SC-005 | Rust test: archive after removing a Hevy batch equals the archive before it, apart from kept exercises | Pending | |
| SC-006 | Rust test over the sourced Hevy names fixture: at least 90% match | Pending | |
| SC-007 | Rust test: every fixture value appears in the built workouts as stated | Pending | |
| SC-008 | `cargo test --locked -p rook-core import_fuzz -- --ignored` | Pending | |
| Research one-source and unverified facts | Quickstart 6, against a real Hevy export if available | Pending | |

## Revisions

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
