# Research: Adopt kafkade-core v0.4.0

Phase 0 for [plan.md](plan.md). Each item: decision, rationale, alternatives. The contract is
kafkade-core `v0.4.0`'s conventions ("Using a release in an app", "Moving from 0.3.x to 0.4.0"),
its vault format rows L29–L38, and its sources at the tag; quotes are from there.

## R1: Versions and the files that record them

**Decision**: `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` from `tag = "v0.4.0"`,
`version = "0.4.0"` in `Cargo.toml`; `exactVersion: 0.4.0` in `apple/project.yml`; commit the updated
`Cargo.lock` and the force-added `Package.resolved`. `deny.toml` already allows only this repository by
tag.

**Rationale**: FR-001 and the conventions' rules (same version for Rust and Swift, a tag, committed
resolution files). Spec 010 did the same for `v0.3.0`.

## R2: Who holds the lease, and when (D1 = A)

**Decision**: rook's Rust `Database` owns the lease for the library it opens or creates. `open`,
`resume`, `create` and `create_restored_with_id` take `Lease::exclusive(path, 3 s)` before inspecting,
creating or repairing, and keep it through migrating; then they drop it and take
`Lease::shared(path, 3 s)`, which the `Database` holds until it closes. For removing an obsolete
library, which Swift does, a small UniFFI object, `LibraryLease`, takes the exclusive lease and holds
it until Swift releases it (R3).

**Rationale**: D1 = A, the conventions: "`Lease::exclusive` while it inspects, creates, repairs or
removes the library, and `Lease::shared` while the library is open". kafkade-store allows one lease
per path per process ("a second one in the same process waits for the first"), so one owner per path:
the `Database` for an open library, `LibraryLease` only for a library no `Database` has open. The wait
matches rook's 3-second busy timeout. `Lease` has no downgrade, so between dropping the exclusive hold
and taking the shared one another process could take the lease exclusively; the shared take then
waits, and a library another process removed meanwhile is found missing on the next use. rook is one
process, so this gap is theoretical; it is noted in the pilot report (FR-011).

**Alternatives considered**: Swift holds every lease (a lease object around each engine call):
splits ownership, and Rust's `Database` would wait on Swift's own lease. Exclusive for as long as the
library is open: simpler, but against the conventions and it would shut out a future shared reader
(the Mac app, ADR 0013).

## R3: Removing an obsolete library and its lease's file (special case, needs approval)

**Decision (proposed)**: To remove an obsolete library (a replaced library after a restore, a failed
candidate, a discarded first-launch folder), rook takes the exclusive lease through `LibraryLease`,
removes the library files and leftovers as today, then removes the lease's file and the folder last,
while still holding the lease, and only when nothing else is left in the folder. It never removes the
lease's file of a library that is selected or open. This is reported as a special case on
kafkade/kafkade-core#25.

**Rationale**: The vault format says "the store never removes" the lease's file (L35), and the
conventions say "never remove the lease's file, nor the library's folder while another process of the
app may hold it". rook removes whole library folders as part of restore cleanup (spec 001), and only
an empty folder (`rmdir`). Holding the exclusive lease means no other holder exists at that moment; a
process waiting on the same file could take a lock on the removed file afterwards, but rook is one
process and the library is obsolete, never selected again. Leaving the lease file would leave one
folder per restore forever and make `firstLaunchCandidate` and `hasArtifacts` treat a lease-only
folder as a library folder.

**Alternatives considered**: B: leave the folder with only its lease file, and teach rook's folder
checks to ignore lease-only folders: follows the rule to the letter, but folders accumulate and the
first-launch rule (spec 010, D1: "exactly one library folder") needs a new exception. C: ask
kafkade-core for a shared remove first (its spec 011 lists "a shared remove" as out of scope): blocks
this adoption.

## R4: Classifying after a rollback (FR-005)

**Decision**: `Database::open` keeps inspecting first and refusing a readable library rook won't
accept before touching it. Then it opens with `Repair::AllowIfKeyCheckMatches` and always classifies
`opened.header.standing(&MIGRATIONS)` with rook's `accept`, dropping the library on refusal, before
`prepare` migrates. The `Progress::Empty` check after opening goes: `Standing::NotStarted` covers it.

**Rationale**: Conventions: "After a rollback, classify `opened.header` instead of inspecting again";
L29 and L30. Classifying on every open costs nothing and makes one path for both cases.

## R5: Busy and failure categories (FR-009)

**Decision**: Map `StoreError::Busy`, `OpenError::Busy` and `LeaseError::Busy` to `Busy`;
`LeaseError::File(NotFound)` to `NotFound`; `SqliteFailure::category()` from `StoreError::Database`,
`StepFailed { cause }` and `OpenError::Database` to `CantWrite` (read-only), `ProbablyDamaged`
(damaged), a new `OutOfSpace`, and `Failed` (input/output, other). Remove rook's `busy` helper and
its matching of SQLite codes. Swift's one 0.3-second retry on busy goes, since the lease and the
runner already wait.

**Rationale**: Conventions: "Match `StoreError::Busy`… Read `SqliteFailure::category()` instead of
SQLite's codes". A full disk is the one category with a distinct thing for the person to do, so it
gets its own refusal and message.

**Alternatives considered**: Keep `Failed` for out of space (no new UniFFI case): less specific.
Categorize rook's own `DataError::Sql` failures too: useful, but beyond FR-009, which covers opening
and migrating; noted for later.

## R6: Protection that can't be read (FR-004)

**Decision**: `protectLibraries` switches on `FileProtector.inspect`'s `FolderInspection`:
`.inspected(report)` keeps today's check of every file; `.unreadable(reason)` refuses with "rook's
storage couldn't be checked. Unlock the device and retry." A small pure function,
`verifyProtection(_:)`, takes the `FolderInspection` so app-hosted tests can pass `.unreadable(…)`.

**Rationale**: The conventions' move list and FR-004. `.unreadable` was `[:]`, which today's loop
passes.

## R7: One privacy cover per scene (FR-007)

**Decision**: Apply `.coverScenesWhenInactive { RookCoverView() }` once at the root scene in
`RookApp`; remove `rookPrivacyCover()` and every per-sheet use. On the Mac scaffold, which presents no
sheets, nothing changes.

**Rationale**: kafkade-core spec 012, M9 ("Apply it once, to the scene's root view"). On iOS it keeps
one window above every sheet and alert.

## R8: Folder sorting (FR-008)

**Decision**: `library_folder_contents` returns `kafkade_store::folder`'s groups: library files,
leftovers, whether the lease's file is there, and every other name. rook's own name lists and
`LibraryPaths` matching go. A lease's file is never "unexpected".

## R9: Keychain in tests (FR-008, FR-010)

**Decision**: Debug-only `fixtureItems` uses `store.list(service:accessGroup:)` and
`removeFixtureItems` deletes each listed name with `store.delete`; the direct `SecItemCopyMatching`
and `SecItemDelete` code goes. `ScriptedKeychain` in the recovery tests adds `exists` and `list`.
Production reads stay reads: rook needs the key's bytes wherever it asks today.

## R10: Child processes in tests (FR-008)

**Decision**: The three process-termination tests in `rook-db` use `kafkade_testkit::child`: the
parent `Child::start`s the worker test, the worker calls `child::ready()` at its boundary, and the
parent `kill`s it. rook's own `Command` spawning, environment variables and boundary-file polling go.

## R11: rusqlite without default features

**Decision**: rook takes no `cache` feature (it calls no cached statement), and `Database` stops
boxing its `Connection`, whose comment said kafkade-store turned the cache on.

## R12: What needs no change

`FaceID` (rook passes none; the default is `.notRequired`), `KeyHeader`, passwords and recovery codes,
`present`, and the Keychain access group read (already from Info.plist, spec 009). A first launch
already makes the library's folder before saving its key (spec 010, R6).
