# Feature Specification: Adopt kafkade-core v0.3.0: inspect, and create a library only once it is migrated

**Feature Branch**: `010-kafkade-core-v030`

**Created**: 2026-12-29

**Status**: Accepted 2026-12-29; implemented 2026-12-29 (#165); pilot report posted 2026-12-29

**Input**: User description: "adopt the new version of kafkade-core". kafkade-core
[`v0.3.0`](https://github.com/kafkade/kafkade-core/releases/tag/v0.3.0) (its spec 010) lets an app
inspect what is at a library's path without changing any file, and creates a library that appears
at its path only once it is migrated. It breaks `create`, which now takes the migration set and the
creation step. rook is on `v0.2.2` (#161), after specs 008 and 009.

[ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md) decides the adoption.
kafkade-core's [vault format](https://github.com/kafkade/kafkade-core/blob/v0.3.0/docs/vault-format.md#local-library)
(library files, leftovers, creating, inspecting, reusing a saved key, rows L21–L28),
[conventions](https://github.com/kafkade/kafkade-core/blob/v0.3.0/docs/conventions.md#using-a-release-in-an-app)
(the launch decision) and [shared checks](https://github.com/kafkade/kafkade-core/blob/v0.3.0/crates/kafkade-testkit/README.md#shared-checks)
are the contract; where they disagree with this spec, they win.

**Guiding rule** (maintainer, 2026-12-27): no real-world rook data exists, so the shared standard,
pattern and format win over preserving anything rook built before. Where kafkade-core implements
or specifies an aspect, rook uses that and removes its own.

Words used here:

- **Library**: rook's encrypted database with its key check, in its own folder named after its
  library id, as in spec 009.
- **Library files**: the database, its rollback journal, its write-ahead log and that log's index,
  and the key check. If any is there, a library is there (vault format).
- **Leftovers**: the exact temporary names kafkade-store uses while creating a database or writing
  a key check. They are never a library, and creating removes them.
- **Creation step**: the migration step a new library has reached when it appears; for rook, the
  last step of its migration set at the time.
- **Inspecting**: asking kafkade-store what is at a library's path, changing no file.
- **First launch**: launching with no library selected and nothing of a restore in progress, when
  rook makes its first library.

## User Scenarios & Testing *(mandatory)*

The person using rook sees almost nothing new: a fresh install still opens to the empty start
screen, and an existing library still opens as before. What changes is that a new library is never
blank on disk, rook decides what to do at launch from what the shared code reports, and a first
launch that was cut short no longer leaves rook stuck.

### User Story 1 - A new library is complete before it exists (Priority: P1)

The lifter installs rook and opens it. The library appears on disk already holding rook's whole
schema, so nothing on disk ever looks like a library that lost its data. The same holds for the new
library a restore prepares.

**Why this priority**: It is what `v0.3.0` changes and why rook adopts it: today a stop between
creating and migrating leaves a blank library indistinguishable from one whose data was lost.

**Independent Test**: Interrupt rook's library creation at every point the shared checks can stop
it, then inspect the library's folder: either none of the library's files is there, or a library at
rook's creation step is.

**Acceptance Scenarios**:

1. **Given** a fresh install, **When** rook launches, **Then** it creates its library through
   kafkade-store with rook's migration set and creation step, and opens to the empty start screen.
2. **Given** creating is stopped before the library appears, **When** the folder is inspected,
   **Then** none of the library's files is there, only leftovers or nothing.
3. **Given** creating is stopped after the library appears and before its key check is written,
   **When** rook opens it, **Then** it opens at the creation step and its key check is repaired.
4. **Given** a restore, **When** it prepares the new library, **Then** that library also appears
   only once migrated, and spec 001's and spec 008's restore guarantees are unchanged.

---

### User Story 2 - An interrupted first launch finishes on the next launch (Priority: P1)

The lifter's first launch is cut short: the phone dies, or iOS ends rook, after the key was saved
and before the library was selected. Next time rook opens, it finishes the job instead of reporting
files it doesn't recognise. It never makes a blank library where a library's files already are.

**Why this priority**: Today this case strands a new user on a recovery screen with nothing to
restore; the only way out is deleting the app. `v0.3.0`'s launch rule and key-reuse rule exist to
resolve exactly this, safely.

**Independent Test**: Stop the first launch at each step (after saving the key, after creating the
folder, during creation, after the library appears, before the selector is written), relaunch, and
confirm rook reaches the empty start screen with one library and one Keychain item, or refuses
with an actionable message when the files are not what an interrupted first launch leaves.

**Acceptance Scenarios**:

1. **Given** a first launch stopped after saving the key and before any library file appeared,
   **When** rook launches again, **Then** it reuses that saved key and library id, creates the
   library, selects it and opens to the empty start screen (D1).
2. **Given** a first launch stopped after the library appeared and before it was selected, **When**
   rook launches again, **Then** it opens that library with the saved key, selects it and opens to
   the empty start screen (D1).
3. **Given** a first-launch folder whose library doesn't open with the saved key, is not encrypted,
   or needs a repair rook can't make safely, **When** rook launches, **Then** it refuses with the
   same messages as today and changes nothing.
4. **Given** a selected library whose files are all gone, **When** rook launches, **Then** it still
   reports the library missing and offers a restore; it never creates a blank library in its place.

---

### User Story 3 - rook decides at launch from the shared inspection (Priority: P2)

At launch rook asks kafkade-store what is at the selected library's path and acts on that: open
it, allow the journal repair the key check agrees with, or refuse. It recognises library files and
leftovers only by the names kafkade-store gives, and no longer keeps its own lists.

**Why this priority**: The guiding rule: kafkade-core now names the library files and leftovers and
reports what is at a path, so rook removes its own copy. It has little behaviour of its own beyond
Stories 1 and 2.

**Independent Test**: Build each state the vault format lists (no library, leftovers only, a
library, a hot journal, a stray journal, a name that only starts like a leftover) in a library
folder, launch, and confirm the outcome and that only the intended files changed.

**Acceptance Scenarios**:

1. **Given** each state above, **When** rook inspects the library's folder at launch, **Then** no
   file changes, and rook opens, creates (first launch only, D1) or refuses as the conventions say.
2. **Given** a file whose name only starts like a leftover, **When** rook cleans up a discarded
   library, **Then** that file is kept and the folder is reported as holding unexpected files.
3. **Given** a library with no rook migrations at all, **When** rook opens it, **Then** it is
   handled as D2 decides.

---

### User Story 4 - rook runs on v0.3.0 everywhere (Priority: P2)

rook's Rust packages and its Swift package come from the same kafkade-core release, `v0.3.0`, and
rook passes the shared checks with that release's expectations.

**Why this priority**: It is the precondition for the stories above, with no behaviour of its own.

**Independent Test**: The dependency report shows every `kafkade-*` crate and `KafkadeKit` at
`0.3.0` from the tag, the shared checks pass, and the release app contains no test-only code.

**Acceptance Scenarios**:

1. **Given** the build, **When** dependencies resolve, **Then** `kafkade-crypt`, `kafkade-store`,
   `kafkade-testkit` (tests only) and `KafkadeKit` are all `0.3.0` from the same tag.
2. **Given** rook's interrupted first launch under the shared checks, **When** it is stopped
   anywhere before the library is linked into place, **Then** "not found" is the expected result,
   and after it, a library that opens.

---

### Edge Cases

- Creating fails at a migration step: nothing appears at the path; rook reports a fixed message
  and the next launch tries again with the same key (D1).
- Creating fails after the library appeared, with or without its key check: rook reports it, and
  the next launch opens that library rather than creating again (D1).
- The saved key is missing for an unselected first-launch folder with no library files: no data
  can exist there; rook treats it as a fresh first launch (D1).
- More than one unselected library folder, or any restore or preserved file beside it: not what an
  interrupted first launch leaves; refused as today, nothing changed.
- The Keychain reports "not available now" while deciding: rook says to unlock, never treats it
  as a missing key, and creates nothing.
- A restore stopped between creating its library and writing the backup's contents: the prepared
  library is at the creation step without a receipt; spec 001's recovery handles it as today.
- Another process or connection writes during the launch decision: rook serializes its own launch,
  as the conventions require; nothing else touches the library then.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST take `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` from the
  `v0.3.0` tag and `KafkadeKit` at exactly `0.3.0`, with test-only code in tests only, and MUST
  commit the files that record the resolved versions.
- **FR-002**: rook MUST create every library, first and restored, through kafkade-store's create
  with rook's migration set and its last step, and MUST remove its separate migration after
  creating.
- **FR-003**: rook MUST map each creation failure kafkade-store reports (nothing created, a
  migration step failed, published without its key check, published) to a specific outcome with a
  fixed message, never naming a path, key or content.
- **FR-004**: At launch, rook MUST decide from kafkade-store's inspection of the library's path:
  open (allowing a journal repair only when the key check matches), create only on a first launch
  as D1 allows, or refuse with an actionable message. It MUST never create where any library file
  is present.
- **FR-005**: rook MUST reuse a saved key only when inspection, after the failed attempt, finds
  none of the library's files, and only for an unselected first-launch library (D1); a selected
  library that is missing MUST still be reported missing with a restore offered.
- **FR-006**: rook MUST recognise library files and leftovers only through the names kafkade-store
  provides, removing its own lists and its prefix matching of leftovers; a name that merely starts
  like a leftover MUST be kept.
- **FR-007**: rook MUST serialize its launch and create at one path at a time, as kafkade-store's
  inspecting and opening require.
- **FR-008**: rook MUST handle a library with no rook migrations at all as D2 decides.
- **FR-009**: Restore MUST keep spec 001's and spec 008's guarantees (new library id and key,
  verified before it is selected, receipts, cleanup) on the new create.
- **FR-010**: rook's shared checks C1–C4 MUST pass on `v0.3.0`, with the interrupted first launch
  expecting "not found" until the library is linked into place, and MUST cover resuming an
  interrupted first launch (Story 2).
- **FR-011**: rook MUST NOT include keys, library ids, file paths or workout content in any new
  message, log or error (checked by C2).
- **FR-012**: Each special case found MUST be added to the pilot report on
  kafkade/kafkade-core#25 before this spec is marked Implemented.
- **FR-013**: `SECURITY.md`, `docs/dependencies.md`, the release contract's N-02 note and the
  changelog's `Unreleased` section MUST describe the new create, the launch decision and the
  interrupted-first-launch behaviour.

### Key Entities

- **Library**: as in spec 009; now appears on disk only at or past rook's creation step.
- **Inspection report**: what kafkade-store says is at a library's path: library files and
  leftovers present, the key check's state, whether a journal needs repair, and where the library
  stands against rook's migrations. Holds no content.
- **First-launch library**: the one unselected library folder an interrupted first launch leaves,
  with its device key saved under its library id.
- **Creation outcome**: nothing created, a migration step failed, published without its key check,
  or published; each leads to one launch behaviour.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Across every stop point of a first launch, the next launch reaches the start screen
  with exactly one library and one device-key item in 100% of runs, or refuses with an actionable
  message where the files are not what a first launch leaves; none ends on "files it doesn't
  recognise" for an interrupted first launch.
- **SC-002**: In no run of any test does rook create a library where any of the library's files
  was present, or replace a missing selected library with a blank one.
- **SC-003**: No interruption of creating, first or restored, leaves a library on disk below rook's
  creation step.
- **SC-004**: All four shared checks and every existing interrupted-restore and recovery test pass
  on every pull request.
- **SC-005**: Launch time to the start screen stays within 10% of spec 009's measurement on the
  same simulator.
- **SC-006**: rook contains no list of library file names or leftover prefixes of its own, and the
  release app contains no test-only kafkade code.

## Assumptions

- `v0.3.0` changes no Swift interface rook uses; `KafkadeKit` moves only to keep one release
  (its release notes list Rust changes only).
- No real rook library exists (ADR 0017); libraries left by earlier builds can be refused.
- The library layout, schema, Keychain service and item names, and backup format don't change.
- rook already serializes storage work on one worker; the launch decision runs there.
- Whether the launch decision is made in Rust or in Swift, and the UniFFI surface that needs, is a
  plan choice within N-05.
- The fixes in `v0.3.0` (opening no longer releases rook's own locks, no stray log files on open)
  need no change in rook beyond the update.

## Traceability *(mandatory)*

- **Release requirements**: N-02 (encrypted storage, no reset or blank replacement), N-05 (shared
  core boundary), N-07 (permanent identity, unchanged); R-04 (restore) must keep passing.
- **Issue**: #166 (`v0.2.2` was #161).
  kafkade/kafkade-core#26 (Phase 1 roadmap), kafkade/kafkade-core#25 (stop and check).
- **Related ADRs**: [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md); specs 001,
  008 and 009.

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-core version | Rust crates from the `v0.2.2` tag; `KafkadeKit` at exactly `0.2.2` | `Cargo.toml`, `apple/project.yml` |
| Creating a library | `kafkade_store::create`, then rook's own `MIGRATIONS.migrate` in `prepare`: the library appears empty, then is migrated | `crates/rook-db/src/lib.rs` `Database::create`, `prepare` |
| Opening an unmigrated library | Accepted as "a first launch that stopped before its schema", and migrated | `crates/rook-db/src/lib.rs` `Database::open` |
| First launch | New library id and key, key saved, folder made, library created, then the selector written | `apple/Rook/Storage.swift` `reconcile` |
| Interrupted first launch | No selector and a folder under `stores/` counts as unrecognised files: refused, restore offered | `RecoveryFiles.hasArtifacts`, `reconcile` |
| Missing selected library | Refused: "The selected database is missing…"; nothing created | `Storage.swift` `openSelected` |
| Library files and leftovers | rook's own suffix list and `rook.sqlite.creating-` / `.kchk.tmp-` prefix matching | `apple/Rook/RecoveryStorage.swift` `librarySuffixes`, `sharedWritePrefixes` |
| Restore | Decrypts, creates a new library, writes the archive and receipt in one transaction | `crates/rook-db/src/lib.rs` `create_restored_inner` |
| Shared checks | Interrupted first launch expects "not found" only before it starts | `crates/rook-db/src/shared_checks.rs` `c3_c4_an_interrupted_first_launch` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: The library format, schema and layout don't change. A new
  library appears only at rook's creation step. A library with no rook migrations is handled as D2
  decides; none exists outside tests.
- **Encryption, keys, and secrets**: Unchanged keys and Keychain items. A saved key is reused only
  for an unselected first-launch library with none of its files present, the vault format's rule.
  Failures never fall back to a new key over existing files, a blank library or plaintext.
- **Interruption and recovery**: An interrupted first launch finishes on the next launch (D1). An
  interrupted creation leaves only leftovers or a library at the creation step. A missing selected
  library is still reported, never recreated. Restore keeps spec 001's recovery.
- **Privacy**: Inspection reports carry no content. New messages name a stage only, never a path,
  key, library id or content.

## Out of scope

- The optional Face ID, Touch ID or passcode lock (#62).
- The shared backup file (kafkade-core Phase 2), sync and recovery codes.
- Physical-device verification (#36).
- Showing inspection details to the person, or any new screen.
- Carrying over libraries left by earlier builds.

## Decisions

### D1: Resuming an interrupted first launch

`v0.3.0`'s conventions say to create when none of the library's files is there, reusing a key saved
before an earlier stopped attempt, and to open a library that reads. Whether a saved key could
belong to a library elsewhere is the app's rule. rook writes its selector last, so an interrupted
first launch leaves an unselected folder that rook refuses today.

- **Options**:
  - A: Keep refusing an interrupted first launch as unrecognised files. Simplest; a new user who
    hits it must delete the app.
  - B: When nothing is selected, no restore is in progress, and storage holds exactly one library
    folder and nothing else: if inspection finds none of its files, reuse its saved key (or, with
    no key saved, start a fresh first launch) and create; if it finds a library that opens with the
    saved key, open it; then select it. Anything else is refused as today. A selected library is
    never recreated.
  - C: B, but only the "no library files" half; a library that appeared but wasn't selected is
    still refused.
- **Recommendation**: B. It is kafkade-core's launch rule applied to the one case where rook can
  know the library is its own new one, needs no new rook file, and fixes the stranded first launch.
  C leaves the "published, not selected" stop stranded for no safety gain, since that library
  opens only with this install's key.
- **Status**: Decided 2026-12-29: B (the recommendation)

### D2: A library with no rook migrations

`v0.3.0` never publishes a library below its creation step, so a library at the path with no rook
migrations can no longer come from a rook first launch. rook's open accepts one today.

- **Options**:
  - A: Refuse it as not a library rook made, changing nothing, so a blank library is never mistaken
    for rook's own.
  - B: Keep migrating it on open, as today.
- **Recommendation**: A. It matches the format's promise that a library at the path has reached its
  creation step, and no real data exists to carry over (guiding rule).
- **Status**: Decided 2026-12-29: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Spec | Accepted by the maintainer with the recommendations (D1 B, D2 A): "accept spec with your recommendations" |
