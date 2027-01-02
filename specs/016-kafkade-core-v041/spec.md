# Feature Specification: Adopt kafkade-core v0.4.1: remove obsolete libraries through kafkade-store

**Feature Branch**: `016-kafkade-core-v041`

**Created**: 2027-01-01

**Status**: Accepted 2027-01-01, with D1 = A

**Input**: User description: "start spec with the adoption of the new version kafkade-core". kafkade-core
[`v0.4.1`](https://github.com/kafkade/kafkade-core/releases/tag/v0.4.1) (its spec 013) adds
`kafkade_store::remove`: removing a library under its lease held exclusively, the database first and the
lease's file last, and the folder only if asked and it is then empty. A stop part way leaves nothing that opens,
and removing again finishes. It adds to the interface and breaks nothing, changes no saved byte, and fixes no
security problem. rook is on `v0.4.0` (spec 013, #177).

kafkade-core's [conventions, "Using a release in an app"](https://github.com/kafkade/kafkade-core/blob/v0.4.1/docs/conventions.md#using-a-release-in-an-app)
and its [vault format](https://github.com/kafkade/kafkade-core/blob/v0.4.1/docs/vault-format.md#local-library)
(row L35, rows L39–L45) are the contract; where they disagree with this spec, they win.

**Guiding rule** (maintainer, 2026-12-27): no real-world rook data exists, so the shared standard, pattern and
format win over preserving anything rook built before. Where kafkade-core implements or specifies an aspect,
rook uses that and removes its own.

kafkade-core's spec 013 was written because rook (and kora and ldgr) each removed libraries their own way: rook
deletes an obsolete library's files, then its lease's file, then the folder, itself (kafkade-core#25, summary item
1, "case 1"). Its success criterion SC-005 expects each app to replace that with the shared removal and say so in
its pilot report.

Words used here, as in specs 010 and 013:

- **Library**: rook's encrypted database with its key check, in its own folder named after its library id.
- **Store names**: the names kafkade-store owns in a library's folder: the library files, the leftovers of a
  creation or key-check write, and the lease's file. Every other name in the folder is not the store's.
- **Obsolete library**: a library rook no longer needs after a restore: the one a restore replaced, a restore
  candidate that was never selected, or one left by an earlier retry. Removing it is part of restore cleanup.
- **Lease**: kafkade-store's hold on a library's path, exclusive or shared, across processes on one device.
- **Cleanup warning**: what rook reports when cleanup after a successful restore couldn't finish. The restored
  data stays selected and open; a warning never turns a restore into a failure (spec 001).

## User Scenarios & Testing *(mandatory)*

The people here are the lifter, whose old library must really be gone after a restore and whose current library
must never be touched, and the maintainer, who needs rook on the same shared code as the other kafkade apps.

### User Story 1 - rook runs on v0.4.1 everywhere (Priority: P1)

rook's Rust crates and its Swift package take kafkade-core from the same `v0.4.1` release, and every existing check
still passes.

**Why this priority**: Everything else builds on it, and the kafkade apps should run the same shared release.

**Independent Test**: Build and run the Rust, binding and native checks with every kafkade-core dependency on
`v0.4.1`, and confirm no `v0.4.0` reference remains.

**Acceptance Scenarios**:

1. **Given** rook's dependencies, **When** they are resolved, **Then** every kafkade-core crate and the Swift package
   come from `v0.4.1`, and none from another release.
2. **Given** the upgrade, **When** the Rust, binding, native and accessibility checks run, **Then** they pass as they
   did on `v0.4.0`.

---

### User Story 2 - After a restore, the replaced library is removed by the shared removal (Priority: P1)

The lifter restores a backup. rook selects the new library, then removes the one it replaced and any candidate
left by an earlier attempt, through kafkade-store's removal under the exclusive lease, and forgets each removed
library's key. Nothing of the old library is left, and the restored library is untouched.

**Why this priority**: It is the only place rook removes a library, and it decides whether old workout data is
really gone after a restore.

**Independent Test**: With synthetic libraries, restore over a library and retry a restore with a leftover
candidate; check that each obsolete library's store names, key and folder are gone, and that the selected library
still opens with its data.

**Acceptance Scenarios**:

1. **Given** a restore that replaced a library, **When** cleanup runs, **Then** the replaced library's store names
   are gone, its folder is gone, its key is removed, and the restored library opens unchanged.
2. **Given** a retried restore with a candidate from the earlier attempt, **When** the retry is confirmed, **Then**
   the candidate is removed the same way before the new restore begins.
3. **Given** a library held by anything else, **When** cleanup tries to remove it, **Then** nothing of it changes
   and rook reports a cleanup warning, as today.

---

### User Story 3 - A removal that stops part way is finished later and never leaves a library that opens (Priority: P1)

rook is stopped, or the phone loses power, in the middle of removing an obsolete library. At the next launch rook
finishes recovery as it does today; what was half removed never opens as a library, and removing it again
finishes.

**Why this priority**: Interruption during restore cleanup is the case spec 001 exists for.

**Independent Test**: Stop cleanup at each point of a removal in a recovery test; relaunch and check that rook opens
the selected library, that the half-removed one never opens, and that cleanup completes.

**Acceptance Scenarios**:

1. **Given** a removal stopped after any step, **When** rook launches, **Then** it opens the selected library and
   finishes removing the obsolete one.
2. **Given** a removal stopped after any step, **When** anything inspects the obsolete library's path, **Then** it
   never reports a library that opens.

---

### User Story 4 - rook keeps no removal code of its own (Priority: P2)

rook's own deletion of a library's files, leftovers, lease's file and folder goes, replaced by the shared removal.
rook keeps only its own policy: which libraries are obsolete, the checks that recovery metadata hasn't changed,
and forgetting the key.

**Why this priority**: The guiding rule, and kafkade-core's SC-005; it also removes the gap rook accepted as a
single process.

**Independent Test**: Review the storage code: no code outside kafkade-store removes a library file, leftover,
lease's file or library folder; recovery tests cover what rook's own removal covered.

**Acceptance Scenarios**:

1. **Given** rook's storage code, **When** it is reviewed, **Then** library removal goes only through the shared
   removal, and no rook code deletes a store name or a library folder.
2. **Given** the recovery tests for removing an obsolete library, **When** they run, **Then** each case rook's own
   removal covered (a held library, look-alike names, unexpected files, a folder in place of a file) has an exact
   expected result under the shared removal (D1).

### Edge Cases

- **Unexpected names beside an obsolete library**: rook puts no files of its own in a library's folder, so any
  name that isn't a store name is unexpected. What happens to the store names and the folder then is D1.
- **A store name that is a folder or a link**: the shared removal stops at a folder and reports it, and removes a
  link as a link (row L45). rook reports a cleanup warning and keeps what's left.
- **A folder kept after its library was removed**: it no longer holds a library. A later cleanup finds no library
  there; rook doesn't retry it endlessly and doesn't count it as a library folder.
- **A first launch that finds a kept folder**: spec 010's first-launch rule expects exactly one library folder; a
  kept folder with only unexpected names leads to its existing refusal ("files it doesn't recognise"), never to
  removing or creating anything.
- **The selected or open library**: never passed to removal, as today.
- **The Keychain item**: removing a library never removes its key; rook forgets each removed library's key after
  the removal succeeds, as today. The key of a library whose removal couldn't finish stays until a later cleanup removes it.
- **A locked phone**: removal needs no key, so it doesn't depend on the Keychain being available; forgetting the
  key may wait, as today.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST take every kafkade-core dependency, Rust crates and Swift package, from `v0.4.1`, with no
  other release anywhere in the build.
- **FR-002**: rook MUST remove an obsolete library only through kafkade-store's removal, with the lease it holds
  exclusively, asking for the folder to go when empty.
- **FR-003**: rook MUST NOT delete any library file, leftover, lease's file or library folder by its own code.
- **FR-004**: rook MUST keep its own checks around each removal: the recovery metadata and selected library are
  unchanged, the library is neither selected nor open, and each removed library's key is forgotten only after its
  removal succeeds.
- **FR-005**: When removal can't start because the lease is held, or stops at a name, rook MUST keep the restored
  library selected and open, leave what remains of the obsolete library and its key for a later cleanup, and report
  a cleanup warning, as today.
- **FR-006**: rook MUST handle unexpected names beside an obsolete library as D1 decides, and report any kept folder
  as a cleanup warning without the folder's path or names.
- **FR-007**: A removal interrupted at any point MUST be finished by rook's existing recovery at the next launch, and
  the obsolete library MUST never open in between.
- **FR-008**: Removal MUST need no key, open no database, and log nothing; warnings MUST hold no path, file name,
  library id or workout data.
- **FR-009**: The binding MUST expose the shared removal as a narrow call on rook's existing exclusive lease,
  checked from Rust and Swift, with its failures as typed errors that never unwind across the boundary.
- **FR-010**: The recovery tests MUST give each case of rook's current removal tests an exact expected result under
  the shared removal, and add one for a removal stopped part way and finished at the next launch.
- **FR-011**: rook's pilot report for `v0.4.1` MUST be drafted for the maintainer, who posts it on kafkade-core#25,
  saying what rook replaced and any case the shared removal didn't cover.

### Key Entities

- **Obsolete library**: a library rook's recovery metadata lists for removal; never the selected or open one.
- **Removal result**: removed, or nothing there; folder removed or kept (from kafkade-store).
- **Cleanup warning**: rook's existing report that cleanup couldn't finish; the restored data stays.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In 100% of builds, every kafkade-core dependency resolves to `v0.4.1`.
- **SC-002**: After a restore in the tests, the replaced library leaves no store name, no folder and no key, and
  the restored library opens with all its synthetic data, in 100% of runs.
- **SC-003**: For a removal stopped at each of its steps, rook's next launch opens the selected library and leaves
  no store name of the obsolete one, in 100% of the tests.
- **SC-004**: A review finds no rook code that deletes a store name or a library folder.
- **SC-005**: Every existing Rust, binding, native and recovery test passes, with the removal tests' expected
  results updated only as D1 decides.
- **SC-006**: The pilot report is drafted, and the maintainer has posted it on kafkade-core#25.

## Assumptions

- kafkade-core `v0.4.1`'s Swift package has no change rook needs; rook moves it to `v0.4.1` so both halves come
  from one release, as spec 013 did.
- rook runs as one process; the Live Activity extension never opens or removes a library. The shared removal's
  guarantees against other processes cost nothing here and keep the planned Mac app safe.
- No rook data exists outside synthetic tests, so nothing needs carrying over (guiding rule).
- Secure erasure isn't promised: a removed library's bytes become unreadable because its key is forgotten
  (SECURITY.md, unchanged).
- This is a patch release with no format change, so it raises no archive or schema version, and the app's release
  is the maintainer's choice.

## Traceability *(mandatory)*

- **Release requirements**: N-02 (encrypted storage, no reset or blank replacement) and N-05 (shared core
  boundary); R-04 (restore) must keep passing.
- **Issue**: none yet. kafkade-core#25 (stop and check, pilot reports; summary item 1), kafkade-core spec 013
  (SC-005).
- **Related ADRs**: [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md); specs 001 (interrupted
  restore), 010 (first launch) and 013 (`v0.4.0`, the lease).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-core pins | `v0.4.0` for `kafkade-crypt`, `kafkade-store`, `kafkade-testkit` and KafkadeKit | `Cargo.toml` lines 26–29; `apple/project.yml` (`exactVersion: 0.4.0`) |
| Removing an obsolete library | `RecoveryFiles.removeStore` takes the exclusive lease, lists the folder with `libraryFolderContents`, refuses (throws, keeps everything) if any unexpected name or non-file store name is there, deletes library files and leftovers itself, then the lease's file when nothing else is left, then the folder | `apple/Rook/RecoveryStorage.swift` (`removeStore`) |
| Who removes | Restore cleanup after success, and a confirmed retry discarding the earlier candidate and older obsolete libraries | `apple/Rook/Storage.swift` (`cleanup`, restore retry) |
| Keys | Each removed library's key is forgotten after its removal | `apple/Rook/Storage.swift` (`DeviceKey.remove`) |
| The lease in Swift | A UniFFI `LibraryLease` object wraps rook-db's lease, which wraps kafkade-store's | `crates/rook-ffi/src/lib.rs` (`LibraryLease`) |
| Tests | A held library, a look-alike leftover name, unexpected files, and a folder named like a shared file or a library file each throw and keep the folder | `apple/RookRecoveryTests/RecoveryTests.swift` (around line 425) |
| The gap | rook accepted removing the lease's file itself because it is one process | spec 013 research R3; kafkade-core#25 case 1 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. `v0.4.1` changes no byte of the library, key check or lease; no
  archive, schema or migration change.
- **Encryption, keys, and secrets**: Unchanged. Removal needs no key and reads nothing; rook still forgets a removed
  library's key itself, after the removal succeeds. Nothing falls back to plaintext or replaces a key.
- **Interruption and recovery**: A stop during removal leaves nothing that opens, and rook's existing recovery
  finishes it at the next launch (FR-007). The restored library stays selected throughout; cleanup problems stay
  warnings.
- **Privacy**: No logs; warnings carry no paths, names, ids or workout data.

## Out of scope

- Any other use of removal: a user-facing reset or "delete all data" (none exists today).
- Secure erasure of deleted bytes.
- kafkade-core's other stop-and-check items, and the backup format (ADR 0017 Phase 2).
- The Windows lease fix in `v0.4.1` (rook doesn't run on Windows).

## Decisions

### D1: Unexpected names beside an obsolete library

Today rook keeps the whole obsolete library, and reports a warning, if its folder holds any name that isn't a store
name, or a store name that isn't a regular file. The shared removal removes the store names in any case and keeps
every other name, and the folder with them; it stops only at a store name that is a folder.

- **Options**:
  - A: Follow the shared removal: rook calls it without its own check. The old library is gone (its data can't
    open), any unexpected name stays in a kept folder, and rook reports the kept folder as a cleanup warning. The
    tests for look-alike names and unexpected files change from "kept" to "removed, folder kept".
  - B: Keep rook's check before the shared removal: any unexpected name keeps the whole obsolete library, as today.
    No test changes, but rook keeps a rule of its own on top of the shared one, and an old library with its data
    can stay on the phone because of an unrelated file.
- **Recommendation**: A. It is the shared rule (guiding rule), it removes the old data the lifter expects gone after
  a restore, and it still never touches a name that isn't the store's.
- **Status**: Decided 2027-01-01: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Spec | Maintainer accepted the spec and chose D1 = A. Planning not yet approved. |
| 2027-01-01 | Spec revision | After `/speckit-analyze`, the maintainer approved saying that the maintainer posts the pilot report (FR-011, SC-006). Scope unchanged. |
