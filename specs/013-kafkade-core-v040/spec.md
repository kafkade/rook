# Feature Specification: Adopt kafkade-core v0.4.0: the pilots' fixes, and rook's own copies removed

**Feature Branch**: `013-kafkade-core-v040`

**Created**: 2026-12-31

**Status**: Accepted 2026-12-31; implemented 2026-12-31 (#177); pilot report posted 2027-01-01; quickstart 4.1 by hand deferred to kafkade/kafkade-core#64

**Input**: User description: "adopt kafkade-core v0.4.0". kafkade-core
[`v0.4.0`](https://github.com/kafkade/kafkade-core/releases/tag/v0.4.0) (its specs 011 and 012) fixes
the cases the three pilot apps reported on kafkade/kafkade-core#25, most of them reported by rook: a
library behind a rollback journal classified in the same open, the migration runner's "busy" and
SQLite failures reported by category, a lease that serializes launching, Keychain `exists` and
`list`, a folder sort, a protection report that can't silently come back empty, a privacy cover for
every scene, `FaceID.notRequired`, and `rusqlite` without its default features. It breaks callers.
rook is on `v0.3.0` (spec 010, #165).

[ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md) decides the adoption.
kafkade-core's [conventions, "Using a release in an app"](https://github.com/kafkade/kafkade-core/blob/v0.4.0/docs/conventions.md#using-a-release-in-an-app)
(including "Moving from 0.3.x to 0.4.0"), its [vault format](https://github.com/kafkade/kafkade-core/blob/v0.4.0/docs/vault-format.md#local-library)
(rows L29–L38) and its shared checks are the contract; where they disagree with this spec, they win.

**Guiding rule** (maintainer, 2026-12-27): no real-world rook data exists, so the shared standard,
pattern and format win over preserving anything rook built before. Where kafkade-core implements or
specifies an aspect, rook uses that and removes its own.

Words used here, as in specs 009 and 010:

- **Library**: rook's encrypted database with its key check, in its own folder named after its
  library id.
- **Launch decision**: what rook does at launch from what kafkade-store reports about the selected
  library's path: open, create (first launch only), or refuse (spec 010).
- **Lease**: kafkade-store's hold on a library's path, exclusive or shared, across processes on one
  device, released when the process ends. It needs no key.
- **Rollback**: SQLite undoing a write that a stopped process left half done, from the library's
  rollback journal, when rook opens it with repair allowed.
- **Privacy cover**: what the app switcher shows instead of rook's content while rook isn't active.

## User Scenarios & Testing *(mandatory)*

The lifter sees almost nothing new. A few failures that were silent or vague become actionable, the
privacy cover can no longer miss a screen, and rook drops code it kept only because kafkade-core
lacked it.

### User Story 1 - rook runs on v0.4.0 everywhere (Priority: P1)

rook's Rust packages and its Swift package come from the same kafkade-core release, `v0.4.0`, and
rook builds, opens, creates, restores and passes the shared checks with that release's interfaces.

**Why this priority**: Every other story depends on it, and `v0.4.0` breaks the interfaces rook
calls, so nothing else can be built until it compiles and behaves as before.

**Independent Test**: The dependency report shows every `kafkade-*` crate and `KafkadeKit` at
`0.4.0` from the tag; every existing storage, recovery, restore and shared-check test passes
unchanged in meaning; the release app contains no test-only code.

**Acceptance Scenarios**:

1. **Given** the build, **When** dependencies resolve, **Then** `kafkade-crypt`, `kafkade-store`,
   `kafkade-testkit` (tests only) and `KafkadeKit` are all `0.4.0` from the same tag, and the files
   that record the resolved versions are committed.
2. **Given** each launch, restore and refusal path that passes today, **When** it runs on `v0.4.0`,
   **Then** the person sees the same outcome and message, except where a later story improves one.
3. **Given** rook's shared checks C1–C4, **When** they run on `v0.4.0`, **Then** they pass, with no
   key, library id, path or workout content in any message.

---

### User Story 2 - Storage rook can't check is never treated as protected (Priority: P1)

At launch rook confirms its storage folder is protected and excluded from device backups. If that
folder can't be read, rook says so and stops, instead of finding nothing to check and carrying on.

**Why this priority**: Today a folder kafkade-core's protection check can't read comes back as an
empty report, and rook's check passes over an empty report. It is the one place in this release
where rook could silently skip a security check (spec 009, FR-005).

**Independent Test**: Make the storage folder unreadable to the protection check (with a test
double where the simulator can't produce it) and confirm rook refuses with an actionable message and
changes nothing.

**Acceptance Scenarios**:

1. **Given** a storage folder whose protection can't be read, **When** rook launches or finishes a
   restore, **Then** it refuses with a message saying its storage couldn't be checked, opens nothing,
   and changes no file apart from kafkade-store's lease file.
2. **Given** a readable, correctly protected folder, **When** rook launches, **Then** it opens as
   today.

---

### User Story 3 - A library behind a rollback is accepted or refused in the same open (Priority: P1)

The phone died while rook was saving, leaving a rollback journal. On the next launch rook rolls the
half-done write back and, in the same step, checks that the library is one it accepts. A library
from a newer rook, or not rook's, is refused right there, with only the rollback changed.

**Why this priority**: rook reported this (item M1, rook 5). Today rook learns a library is newer or
not its own only when its migrations fail after the rollback, a path kafkade-core now replaces with
one shared step and a vault-format row (L29) saying exactly what may have changed.

**Independent Test**: With synthetic libraries behind a hot rollback journal at each standing (part
way, complete, newer, another app's, never migrated), launch and confirm rook opens the first two
and refuses the rest with today's messages, and that a refused library differs from before only by
the rollback.

**Acceptance Scenarios**:

1. **Given** a rook library behind a hot rollback journal whose key check matches, **When** rook
   launches, **Then** the rollback happens, rook classifies the restored header, and opens it.
2. **Given** a newer rook's library, another app's, or one with no rook migrations behind a hot
   journal, **When** rook launches, **Then** it refuses with the same message as for that library
   without a journal, and only the rollback has changed it, apart from kafkade-store's lease file.

---

### User Story 4 - rook's launch and library changes are serialized by the shared lease (Priority: P2)

rook holds the library's lease while it decides at launch, creates, repairs or removes a library, and
while a library is open, as kafkade-core's conventions require, so no second process of rook can
decide about the same library at the same time.

**Why this priority**: The conventions make the lease the way apps serialize their launch from
`v0.4.0`. rook runs as one process today, so this guards against future processes (a Mac app, an
extension, a second scene's process) more than against a present failure; D1 decides its scope.

**Independent Test**: In two-process tests (the shared child-process helper), confirm a second rook
process waits for, or is refused by, the first's exclusive hold within its limit, and that a killed
holder releases the lease.

**Acceptance Scenarios**:

1. **Given** one rook process deciding at launch, **When** a second tries to decide about the same
   library, **Then** the second waits up to the limit and then reports the library busy, changing
   nothing.
2. **Given** the holder is killed, **When** another process asks, **Then** it gets the lease.
3. **Given** the lease's file beside a library, **When** rook sorts the folder, **Then** it treats
   that file as kafkade-store's, never as unexpected. **When** rook cleans up an obsolete library
   (never a selected or open one), **Then** it removes the lease's file and the folder last, while
   holding the exclusive lease, and only when nothing else is left (plan research R3).

---

### User Story 5 - The privacy cover hides every screen, sheets included (Priority: P2)

When the lifter switches apps, the app switcher shows rook's cover over everything, including any
sheet that is open, without each screen having to remember to add it.

**Why this priority**: rook reported it (item M9). Today every sheet must apply the cover itself;
one forgotten sheet shows workout content in the app switcher. `v0.4.0` covers each scene once,
above every sheet.

**Independent Test**: Open each kind of sheet rook presents (workout, restore, routine editor, save
routine, exercise picker, note and plate sheets), move the app to the background, and confirm the
cover hides the sheet in the app-switcher state.

**Acceptance Scenarios**:

1. **Given** any sheet open, **When** rook becomes inactive, **Then** the cover hides all content,
   sheet included, and disappears when rook is active again.
2. **Given** the change, **When** rook's code is searched, **Then** no screen applies the cover
   itself.

---

### User Story 6 - rook keeps no copy of what kafkade-core now provides (Priority: P2)

rook removes the code it wrote because kafkade-core lacked it: its own folder sort, its Debug-only
Keychain queries, its own reduction of SQLite errors, and its own child-process test helpers. It uses
kafkade-core's instead, and messages for a full disk, a read-only library and a damaged one come from
kafkade-store's error categories.

**Why this priority**: The guiding rule, and kafkade-core's spec 011/012 success criterion that each
pilot removes its own copies when it adopts `v0.4.0`. It changes little the lifter sees beyond more
specific messages.

**Independent Test**: Search rook for the removed code; run the tests that covered it against the
shared replacements; confirm a full disk, a read-only library and a damaged library each produce
their own actionable message, with no path or content.

**Acceptance Scenarios**:

1. **Given** a library's folder, **When** rook sorts it, **Then** it uses kafkade-store's folder
   sort, and its own sorting code is gone.
2. **Given** a Debug-only test that checks which Keychain items exist, **When** it runs, **Then** it
   uses `KafkadeKeychain`'s `exists` and `list`, and rook's own Keychain query code is gone.
3. **Given** the disk is full, the library is read-only, or it is damaged, **When** opening or a
   migration fails, **Then** rook shows a message for that category, not a generic failure.

### Edge Cases

- The migration runner meets another connection's lock: it reports busy; rook waits as kafkade-store
  allows and then says the library is busy, never "damaged" and never a raw SQLite code.
- A rollback restores a header that is newer than rook: refused; the rollback stays (row L29). The
  person is told to update rook, as today.
- The lease can't be taken within its limit at launch: rook says the library is busy and to try
  again, opening nothing.
- The lease's file is missing, or left by a process that ended: kafkade-store takes it afresh. rook
  deletes it only with an obsolete library's folder, under the exclusive lease (plan research R3).
- The protection report is unreadable only for one file in the folder: refused as for the folder.
- The app becomes inactive while an alert, a confirmation dialog, the share sheet or the system file
  picker is up: the cover hides rook's own content and its alerts and dialogs; the share sheet and
  the file picker are drawn by other processes and stay the system's (quickstart 4.1 checks each).
- A restore's new library is created under the lease and then selected: spec 001 and spec 008
  guarantees hold; the lease never outlives the process.
- Statement caching: rook gets none from kafkade-store any more and uses none unless it turns it on.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST take `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` from the
  `v0.4.0` tag and `KafkadeKit` at exactly `0.4.0`, with test-only code in tests only, and MUST
  commit the files that record the resolved versions.
- **FR-002**: Every launch, create, restore and refusal outcome that rook has today MUST be kept,
  apart from the improvements FR-004, FR-005 and FR-009 make and the lease's file FR-006 adds.
- **FR-003**: rook's shared checks C1–C4 MUST pass on `v0.4.0`, and no new message, log or error MAY
  contain a key, library id, path or workout content.
- **FR-004**: When the protection check can't read rook's storage folder or any file in it, rook
  MUST refuse with an actionable message, open nothing and change nothing. Here and throughout,
  "changes nothing" allows kafkade-store's lease file, which taking the lease may create (vault
  format L35, L36).
- **FR-005**: After a rollback in opening, rook MUST classify the library from the header that
  opening returns, accept or refuse it in that same open as today's rules say, and MUST remove its
  own path that learned the standing only from failed migrations.
- **FR-006**: rook MUST hold the library's lease as D1 decides and MUST report a lease it can't take
  within the limit as busy without changing anything. It MUST never delete the lease's file of a
  selected or open library; it removes an obsolete library's lease file last, with its folder, while
  holding the exclusive lease (plan research R3).
- **FR-007**: rook MUST apply the privacy cover once per scene with kafkade-core's scene cover,
  above every sheet, and MUST remove the cover from individual screens.
- **FR-008**: rook MUST use kafkade-store's folder sort instead of its own, `KafkadeKeychain`'s
  `exists` and `list` instead of its own Keychain queries, and kafkade-testkit's child process
  instead of its own test helpers, removing each of its own.
- **FR-009**: rook MUST map kafkade-store's busy report and failure categories (out of space,
  read-only, damaged, input/output, other) to specific actionable messages, removing its own
  reduction of SQLite codes.
- **FR-010**: Every `KeychainStore` rook implements, in tests included, MUST provide `exists` and
  `list`.
- **FR-011**: Each special case found MUST be added to rook's pilot report on kafkade/kafkade-core#25
  before this spec is marked Implemented, recording what rook removed.
- **FR-012**: `SECURITY.md`, `docs/dependencies.md` and the changelog's `Unreleased` section MUST
  describe the version, the lease, the unreadable-protection refusal and the new messages.

### Key Entities

- **Lease**: a hold on one library's path, exclusive or shared, with a wait limit; held by a process
  and released when it ends. Holds no key and no content.
- **Folder sort**: every name in a library's folder, as library files, leftovers, kafkade-store's own
  names (the lease's file), and the rest.
- **Failure category**: what kind of storage failure happened (busy, out of space, read-only,
  damaged, input/output, other), never with SQL text or a path.
- **Protection report**: for each file in rook's storage folder, its protection class and backup
  exclusion, or that the folder couldn't be read.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every existing storage, recovery, restore, shared-check and UI test passes on `v0.4.0`
  on every pull request, with no change to what it expects except where FR-004, FR-005 or FR-009
  improve an outcome, or where a folder comparison ignores the lease's file FR-006 adds.
- **SC-002**: An unreadable storage folder produces a refusal and no opened library in 100% of tests.
- **SC-003**: For a library behind a hot rollback journal at each of five standings, rook opens
  exactly the two it accepts and refuses the other three, and a refused library differs from its
  original only by the rollback and kafkade-store's lease file.
- **SC-004**: In two-process tests, at most one rook process ever holds a library's lease
  exclusively, and no wait exceeds its limit.
- **SC-005**: With each sheet rook presents open, the app-switcher state shows only the cover.
- **SC-006**: rook contains no folder-sorting code, Keychain query, SQLite-code reduction or
  child-process helper of its own, and the release app contains no test-only kafkade code.
- **SC-007**: Launch time to the start screen stays within 10% of spec 010's measurement on the same
  simulator.

## Assumptions

- No real rook library exists (ADR 0017). The library format, schema, archive version, Keychain
  service and item names, and backup format don't change; `v0.4.0` changes no byte of any format.
- rook's library lives in the app's own container, not an app group, so the conventions' rule to
  release a shared lease before suspension doesn't apply (#57 confirms that rule on a device).
- rook's Live Activity extension never opens the library, and rook runs as one process today.
- rook uses no prepared-statement cache, so it doesn't turn on `rusqlite`'s `cache` feature.
- rook doesn't use `FaceID`, `KeyHeader`, recovery codes or passwords; those changes need nothing.
- rook already reads its Keychain access group from its Info.plist and refuses a missing or
  unexpanded one (spec 009), and already makes a library's folder before saving its key (spec 010):
  both match `v0.4.0`'s conventions unchanged.

## Traceability *(mandatory)*

- **Release requirements**: N-02 (encrypted storage, no reset or blank replacement), N-03 (privacy:
  the cover), N-05 (shared core boundary), N-07 (permanent identity, unchanged); R-04 (restore) must
  keep passing.
- **Issue**: none yet. kafkade/kafkade-core#25 (stop and check, pilot reports), kafkade/kafkade-core#26
  (Phase 1 roadmap).
- **Related ADRs**: [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md); specs 001,
  008, 009 and 010.

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-core version | Rust crates from the `v0.3.0` tag; `KafkadeKit` at exactly `0.3.0` | `Cargo.toml`, `apple/project.yml`, committed `Package.resolved` |
| Opening behind a rollback | Inspects (no header behind a hot journal), opens with repair, then lets rook's migrations refuse a newer or another app's library | `crates/rook-db/src/lib.rs` `Database::open`, `prepare` |
| Runner busy and failures | `StoreError::Database` / `StepFailed` carry `rusqlite::Error`; rook checks SQLite's busy codes itself and maps the rest to `Failed` | `crates/rook-db/src/library.rs` `From<StoreError> for LibraryRefusal`, `busy` |
| Busy at launch | Retried once after 0.3 s, then refused with the busy message | `apple/Rook/Storage.swift` `library(_:)` |
| Serializing launch | One process, one serial storage actor; no lease or lock file | `apple/Rook/Storage.swift` `RookRepository` |
| Protection check | Loops over `FileProtector.inspect`'s result; an unreadable folder returns an empty result and the loop passes | `apple/Rook/RecoveryStorage.swift` `protectLibraries` |
| Privacy cover | `coverWhenInactive` on the root and `rookPrivacyCover()` on each sheet | `apple/Rook/RookApp.swift`, `apple/Rook/Theme.swift` |
| Folder sorting | rook's own sort into library files, leftovers and unexpected names | `crates/rook-db/src/library.rs` `library_folder_contents` |
| Keychain in tests | Debug-only `SecItemCopyMatching` to list and remove fixture items; a scripted `KeychainStore` in recovery tests | `apple/Rook/Storage.swift` `fixtureItems`, `removeFixtureItems`; `apple/RookRecoveryTests/RecoveryTests.swift` `ScriptedKeychain` |
| Child processes in tests | Three tests spawn the test executable themselves | `crates/rook-db/src/lib.rs` process-termination tests |
| Statement cache | `Connection` boxed because kafkade-store turned the cache on; rook calls no cached statement | `crates/rook-db/src/lib.rs` `Database` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. No schema, archive, Keychain or backup change; rook's
  migration set is unchanged. The lease adds kafkade-store's lease file beside each library; it holds
  nothing, is never backed up, and is deleted by rook only with an obsolete library's folder.
- **Encryption, keys, and secrets**: Unchanged keys and items. The Keychain `exists` check reads no
  bytes and shows no prompt. Storage that can't be checked for protection is now refused (FR-004),
  never assumed protected. No failure falls back to a new key, a blank library or plaintext.
- **Interruption and recovery**: A rollback is classified in the same open; a refused library keeps
  only the rollback (L29). The lease is released when the process ends, so a crash never leaves rook
  locked out. Restore keeps spec 001's and spec 008's guarantees.
- **Privacy**: The cover hides every sheet. Failure categories and messages carry no SQL text, path,
  key or content.

## Out of scope

- The optional Face ID, Touch ID or passcode lock (#62), and `KeyHeader::verify`.
- The shared backup file (kafkade-core Phase 2), sync and recovery codes.
- Physical-device verification (#36), including the lease on a device (#57).
- Any new screen, or showing failure categories beyond their messages.
- Carrying over libraries left by earlier builds.

## Decisions

### D1: How much of the launch rook serializes with the lease

`v0.4.0`'s conventions say an app holds the lease exclusively while it inspects, creates, repairs or
removes its library, and shared while it is open. rook runs as one process with one serial storage
actor, its Live Activity extension never opens the library, and its library isn't in an app group.

- **Options**:
  - A: Follow the conventions fully: exclusive for the launch decision, creating (first launch and
    restore), repair and removing a library; shared for as long as a library is open.
  - B: Exclusive only around the launch decision, creating and removing; nothing while open. Less
    code, but a second process could open the library while rook has it open.
  - C: No lease: rook is one process. Least code, but departs from the conventions and leaves the
    planned Mac app (ADR 0013) and any future extension unguarded.
- **Recommendation**: A. It is the shared rule (guiding rule), costs little in one process, and keeps
  rook correct when a second process appears.
- **Status**: Decided 2026-12-31: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Spec | Maintainer accepted the spec and chose D1 = A. |
| 2026-12-31 | Spec revision | After `/speckit-analyze`, the maintainer approved aligning the spec with the approved plan: rook removes an obsolete library's lease file under the exclusive lease (FR-006, US4, Edge Cases, Data section), "changes nothing" allows kafkade-store's lease file (FR-004, US2, US3, SC-003), and which overlays the cover hides. Scope unchanged. |
| 2026-12-31 | Spec revision | After a second `/speckit-analyze`, the maintainer approved allowing the lease's file in FR-002 and SC-001. Scope unchanged. |
