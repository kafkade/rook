# Feature Specification: Interrupted encrypted restore

**Feature Branch**: Not used (Spec Kit's Git extension is not installed; see `AGENTS.md`)

**Created**: 2026-10-11

**Status**: Accepted 2026-10-11. Implemented and verified on the simulator; the physical-device gate (T5) remains open.

**Input**: rook's first spec-driven feature contract, formerly `docs/specs/0001-interrupted-encrypted-restore.md`. Restructured into the Spec Kit template on 2026-12-11 at the maintainer's request; requirements, IDs, scenarios, and decisions are unchanged.

This is the first bounded spec-driven development exercise for rook. Drafting
and the contract below, including D1 and D2, were explicitly approved by the
maintainer. Acceptance does not mean the behavior is implemented and does not
authorize implementation, signing, Git writes, or remote operations.

## User Scenarios & Testing *(mandatory)*

A user restoring a portable encrypted backup must be able to understand and
recover from an interrupted operation without a silent reset, mixed records,
or a misleading success message.

This supports rook's daily training experience: workout history is worth
recording only if users can trust its recovery. It does not expand the app into
sync, accounts, or a backup service.

The scenarios and verification matrix under Success Criteria are authoritative; the stories below group them by user outcome.

### User Story 1 - A rejected or cancelled restore changes nothing (Priority: P1)

The user cancels, or picks a backup that is wrong, tampered with, unsupported, malformed, or too large. Their current data and device key stay exactly as they were.

**Why this priority**: Restore replaces everything; a failure that changes data would be the worst outcome.

**Independent Test**: AC-01.

**Acceptance Scenarios**:

1. **Given** a destination store A, **When** the user cancels selection or confirmation, or the backup is rejected, **Then** A and its persisted key are unchanged, no success is reported, and backup B is unchanged (AC-01).

---

### User Story 2 - An interrupted restore never leaves mixed data (Priority: P1)

The restore is interrupted by a failure or by the app being terminated at any step. On relaunch the user has either their old data or the restored data, never a mixture, and the app says which.

**Why this priority**: This is the core promise of the feature (RST-03, RST-06).

**Independent Test**: AC-02, AC-05, AC-06.

**Acceptance Scenarios**:

1. **Given** a restore into an open store, **When** it fails or terminates before or after commit, **Then** the store reopens as exactly A or B with no mixed archive or duplicate IDs (AC-02).
2. **Given** file replacement or reopen fails or is interrupted, **When** the app relaunches, **Then** it opens a verified store or offers recovery, makes no unsupported claim that data is unchanged, and retains the original per D2 (AC-05, AC-06).

---

### User Story 3 - Recovery works without the original device or a readable store (Priority: P1)

The original store is unreadable, its key is missing or invalid, or the destination is empty (for example on a replacement phone). The user can still recover from the portable backup and its passphrase, and can retry after an interruption.

**Why this priority**: Backups exist for exactly this case (RST-04).

**Independent Test**: AC-03, AC-04, AC-07.

**Acceptance Scenarios**:

1. **Given** a restore interrupted while preparing the replacement or saving its key, **When** the app relaunches, **Then** the destination and key are unchanged or explicitly recoverable, incomplete recovery is identified, and retry remains possible (AC-03, AC-04).
2. **Given** readable, unreadable, missing-key, invalid-key, and empty destinations, **When** the user restores B, **Then** the result is exactly B, with no dependency on the original device key, no empty fallback, and no duplicate import (AC-07).

---

### User Story 4 - Locking, pending edits, and rest alerts stay correct (Priority: P2)

The phone locks or the app goes to the background mid-restore, or the user had unsaved edits and pending rest alerts.

**Why this priority**: These are everyday conditions between sets (RST-09, RST-10).

**Independent Test**: AC-08, AC-09.

**Acceptance Scenarios**:

1. **Given** a restore in progress, **When** the device locks or the app backgrounds and later unlocks or relaunches, **Then** the privacy cover remains, unavailable Keychain access isn't treated as a missing key, and no deferred draft overwrites B or claims false success (AC-08).
2. **Given** pending edits and rest notifications for A, **When** B is restored, **Then** superseded edits never reapply, rest deadlines from B are kept, and notifications match the restored data (AC-09).

---

### Edge Cases

Cover restore into an open readable store and recovery with a closed engine:
an existing readable or unreadable database, a missing or invalid device key,
or an initially empty destination. A correctly sized but incorrect existing
key is distinct from a missing or malformed key. Locked or otherwise
unavailable Keychain access must not be classified as key loss.

Cover cancellation before confirmation, reported operation failures,
backgrounding, device locking, process termination, and subsequent relaunch.
Controlled interruption tests do not establish arbitrary hardware power-loss
safety.

## Requirements *(mandatory)*

### Functional Requirements

The requirement IDs keep their original `RST-` prefix; tests and the plan reference them.

| ID | Requirement |
| --- | --- |
| RST-01 | Selecting a file or cancelling confirmation must not replace data or change the persisted device key. A retry that would replace data requires explicit confirmation again. |
| RST-02 | A rejected backup must leave destination records and the persisted key unchanged. Validate passphrase decryption, integrity, schema, and resource limits before changing either. The source backup must never be modified or deleted. |
| RST-03 | After an interruption, a previously readable store must reopen as either the complete pre-restore archive or the complete validated backup, never a mixture. The pre-restore archive means persisted records at the start of replacement, not unsaved text. |
| RST-04 | Recovery without a readable original must remain retryable using the original portable backup and passphrase, without the original device key. Never generate a key or create a blank store merely to make an interrupted restore appear successful. |
| RST-05 | Relaunch must distinguish a completed usable store from a pending/failed recovery and genuine first use. Keychain/file mismatch or unavailable protection must lead to an actionable recovery/ unlock state, not an automatic reset. How to establish this distinction is a technical-plan decision. |
| RST-06 | Report success only after the destination is open, its restored records are readable, and the resulting snapshot can be presented while unlocked. Replacement or commit alone is not sufficient. If completion is uncertain, do not claim either success or that nothing changed. |
| RST-07 | Follow the D1 retry policy and D2 retention policy. A retained recovery artifact must not be treated as the active store or silently promoted on relaunch. Cleanup must not remove the only retained original before the agreed release point. |
| RST-08 | Keep candidates, retained originals, operation metadata, and database sidecars inside protected, backup-excluded app storage. Never persist plaintext archive contents, a backup passphrase, or device key outside Keychain. Operation metadata and diagnostics must exclude workout contents and source filenames/paths. |
| RST-09 | Serialize restore with edits and lifecycle storage operations. Confirmed successful replacement discards the superseded pending edits; failed restore must not acknowledge them as saved. The privacy cover must remain effective during interruptions; completion messaging waits until the app is active and unlocked. |
| RST-10 | Repeating recovery must not duplicate records. Preserve archive IDs, settings, historical snapshots, active-workout state, and persisted rest deadlines. Reconcile notifications to the resulting store without retaining alerts from superseded data or inventing a fresh rest interval. |
| RST-11 | Errors must distinguish invalid backup, unavailable device protection, incomplete recovery, and cleanup failure where known, with a safe next action. A cleanup or notification failure after a readable restored store must not be misreported as failed data replacement or prompt an unnecessary destructive retry. |

The user must keep the portable backup and its passphrase until the recovered
store has reopened successfully. rook cannot recover data without a readable
store or a decryptable backup, and cannot guarantee availability of a file the
user deletes or a provider withdraws.

### Key Entities

- **Portable backup (B)**: a user-held, passphrase-encrypted archive; the source of a restore, never modified.
- **Destination store (A)**: the device's encrypted working data that a restore replaces.
- **Device key**: the Keychain-held key that opens the working store.
- **Retained original**: the encrypted original kept during closed-store replacement until the replacement reopens (D2).
- **Recovery operation**: the record that lets relaunch tell a completed restore from a pending or failed one, without workout contents.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Every scenario below produces its required observation, in automated tests and, where marked in the plan, on a physical iPhone.

Use two distinct synthetic archives, A (destination) and B (backup), each
containing settings, routine IDs, completed history, and an active workout with
a rest deadline. Compare complete archives, not just counts or a success flag.
Use fresh app/process instances for relaunch checks and distinct synthetic
device keys for cross-device recovery.

| ID | Scenario or interruption boundary | Required observation | Contract |
| --- | --- | --- | --- |
| AC-01 | Cancel selection/confirmation; then try wrong passphrase, tampering, unsupported version, malformed records, and over-limit input | A and its persisted key unchanged; no success; B unchanged | RST-01, RST-02 |
| AC-02 | Fail or terminate during replacement of an open store, before commit and immediately after commit | Reopen to exactly A or B; no mixed archive or duplicate IDs | RST-03, RST-10 |
| AC-03 | Fail or terminate while preparing the candidate, and after candidate close but before key/file changes | Destination/key unchanged; incomplete recovery identified; retry remains possible | RST-02, RST-04, RST-05 |
| AC-04 | Fail generation-account Keychain save; terminate after successful key save but before selector activation, with missing and invalid original-key fixtures | No success/reset; original key item is not updated; existing readable A stays usable; otherwise explicit recovery remains possible from B | RST-03, RST-04, RST-05 |
| AC-05 | Fail file move/replacement; terminate after promotion but before reopen/snapshot delivery | No unsupported claim that data is unchanged; relaunch opens a verified store or offers recovery; original retention follows D2 | RST-05, RST-06, RST-07 |
| AC-06 | Fail reopen or candidate/original cleanup; retry, then terminate during cleanup | No success before readable reopen; distinguish usable B from cleanup trouble; no unsafe artifact deletion | RST-06, RST-07, RST-11 |
| AC-07 | Restore with a closed engine into readable A, unreadable A with a wrong key, missing/invalid key, and an empty destination; retry interrupted cases | Correct key handling; exactly B after success; no original-device key dependency, empty fallback, or duplicate import | RST-03, RST-04, RST-10 |
| AC-08 | Lock/background during candidate preparation, key/file operations, and completion; unlock/relaunch | Privacy cover remains; unavailable Keychain is not missing key; no deferred draft overwrites B or false success | RST-05, RST-06, RST-09 |
| AC-09 | Restore B with pending edits in A, future/expired rest deadlines, and notifications associated with A | Superseded edits never reapply after success; original deadline retained; notification outcomes match actual restored data | RST-09, RST-10, RST-11 |
| AC-10 | Inspect artifacts at each injected boundary and after successful cleanup | Protected encrypted databases/sidecars; no persisted plaintext, passphrase, or extra key copy; backup exclusion retained | RST-07, RST-08 |

Fault injection and native repository tests now implement the automated
verification surfaces. Cover missing-key creation and invalid-key recovery
with an untouched invalid original account and a newly saved generation account,
as approved with ADR 0001 on 2026-10-11. Exercise disk-write failures and distinguish
reported errors from abrupt termination, which does not execute cleanup code.

Use automated Rust and native Swift tests for deterministic states, plus a
maintainer-operated physical-iPhone drill with synthetic data for actual
Keychain, file-protection, locking, and lifecycle behavior. Simulator evidence
must be labeled separately. Hardware execution requires the maintainer's
signing setup and must not use irreplaceable workout data.

Implementation validation must use the narrow commands in
[`docs/ci.md`](../../docs/ci.md), including both Rust and native Swift validation for
binding changes. Record each scenario's result and environment; mark missing
hardware evidence as blocked rather than treating compilation as proof.

## Assumptions

- Controlled interruption tests do not establish arbitrary hardware power-loss safety.
- Physical-device execution needs the maintainer's signing setup and synthetic data only.
- The spec defines observable behavior; the plan and ADRs choose mechanisms.

## Traceability *(mandatory)*

- **Release requirements**: R-04 (encrypted backup and restore), N-02 (encrypted storage), N-04 (data-preserving change), N-06 (physical-device verification)
- **Issue**: None; this contract predates issue-based planning. Related: #36 (T5 physical verification), #67 (replacement-device restore verification, 1.0)
- **Related ADRs**: [ADR 0001](../../docs/adr/0001-select-encrypted-store-generations.md), [ADR 0002](../../docs/adr/0002-isolate-restore-lifecycle-and-outcomes.md)

## Current behavior and evidence *(mandatory)*

As recorded on 2026-10-11, before implementation. Implementation evidence is in the plan's Verification section.

These are implementation facts, not new requirements or proof of interruption
safety.

| Surface | Current behavior | Source |
| --- | --- | --- |
| Readable, open store | Decrypt and validate, then replace the archive in one database transaction | [`restore_backup` and `replace_archive`](../../crates/rook-db/src/lib.rs) |
| Closed engine | Prepare an encrypted temporary database, close it, save or update the device key if needed, replace or move the database file, then reopen | [`RookRepository.restore`](../../apple/Rook/Storage.swift) |
| Key handling | Reuse an accessible, correctly sized existing key; generate a key for a missing or invalid key only during explicit recovery | [`DeviceKey` and `RookRepository`](../../apple/Rook/Storage.swift) |
| User confirmation | Explain replacement of routines, history, settings, and the active workout; require explicit confirmation | [`RestoreBackupView`](../../apple/Rook/BackupsSettings.swift) |
| Presentation | Cancel the draft-save task before restore; clear pending edits after repository success; reconcile rest notifications | [`RookModel.restore`](../../apple/Rook/AppModel.swift) |
| Automated baseline | Test different-key restore, wrong passphrase, tampering, unsupported/invalid archives, and unconfirmed replacement | [`workout_store.rs`](../../crates/rook-db/tests/workout_store.rs) |
| Binding baseline | Restore an active workout through real Rust-backed Swift bindings | [`EngineTests.swift`](../../apple/RookKit/Tests/RookKitTests/EngineTests.swift) |

The existing Swift transport test does not exercise the iOS repository's
Keychain/file coordination. Neither baseline proves process termination at
restore boundaries or physical-device lock behavior. There is no explicit
durable restore-operation record in the current repository implementation.

## Data, security, and recovery *(mandatory)*

Preserve the version 1 `.rook.age` format, SQLCipher, current archive/resource
limits, unlocked-device Keychain accessibility, complete file protection, and
exclusion of the working store from ordinary iCloud Backup. Restore replaces;
it does not merge. The original device key is not required.

- **Persisted data and migrations**: unchanged backup format; restore replaces, never merges (above). Store changes are in the plan.
- **Encryption, keys, and secrets**: RST-04, RST-05, RST-08.
- **Interruption and recovery**: RST-03, RST-06, RST-07, D1, D2.
- **Privacy**: RST-08 and RST-09 (no workout contents or filenames in metadata; privacy cover during interruptions).

## Out of scope

No automatic backup, passphrase storage/reset, plaintext export, biometric
policy change, cloud recovery, new exercise features, or permanent app identity
is included. Workout autosave semantics outside restore belong to the next
slice.

## Decisions

### D1: Restart or resume interrupted recovery

Decision: **deliberate retry**. On relaunch, open a verified usable store
if one exists; otherwise explain incomplete recovery and ask the user to
reselect the backup, enter its passphrase, and confirm replacement. Do not
automatically continue replacement from an orphaned candidate.

This avoids persisting passphrases or relying on continued access to a
security-scoped external file. It still requires a reliable way to recognize
incomplete recovery; it does not mean ignoring operation state.

Alternative: resumable recovery from a validated encrypted candidate. This
could reduce repeated decryption but requires explicit candidate provenance,
key coordination, lifecycle rules, and consent semantics.

- **Status**: Resolved. Accepted by the maintainer on 2026-10-11.

### D2: Retain the original during replacement recovery

Decision: **retain an encrypted original until the replacement has
reopened and its snapshot is readable** when an original file exists. This
retention applies to the closed-engine file-replacement path, not a second
copy of every normal transactional restore.

It preserves an original that may later be diagnosable, at the cost of
temporary additional disk use and safe cleanup handling. Retaining a file
does not recover a lost key. After the release point, cleanup failures must
be surfaced without claiming that successfully restored data was lost.

Alternative: retain only until file promotion succeeds, then depend on the
portable backup for failures before successful reopen. This needs less disk
space but removes the original earlier.

- **Status**: Resolved. Accepted by the maintainer on 2026-10-11.

## History and learning notes

The technical plan and ADRs define coordination across database files,
Keychain, durable operation state, and presentation/lifecycle work. Their
approval and implementation authorization were separate gates from this
contract's acceptance.

The [technical plan](plan.md),
[ADR 0001](../../docs/adr/0001-select-encrypted-store-generations.md), and
[ADR 0002](../../docs/adr/0002-isolate-restore-lifecycle-and-outcomes.md) are now drafted
and accepted on 2026-10-11. The maintainer separately authorized implementation;
acceptance does not establish implemented recovery guarantees. The plan records
automated evidence and the still-blocked physical-device verification gate.

The specification defines observable behavior; it deliberately does not
select a marker format, key/file update order, or fault-injection mechanism.
The ADR will explain why a design satisfies it. Tests and recorded drills
must then demonstrate whether it does.

Keep this feature contract current when an approved behavior changes. Preserve
decision history through superseding ADRs rather than rewriting their rationale.
Update `PRODUCT.md` and `SECURITY.md` only when behavior is implemented and its
verification boundaries are known; do not promote this contract into product
truth.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-10-11 | Spec | Maintainer accepted the contract, including D1 and D2. |
| 2026-10-11 | Plan | Maintainer accepted the plan with ADR 0001 and ADR 0002, and separately authorized implementation (see plan). |
| 2026-12-11 | Restructure | Maintainer requested moving this spec into `specs/` and the Spec Kit template; content unchanged. |
