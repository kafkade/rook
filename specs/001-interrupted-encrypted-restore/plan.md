# Implementation Plan: Interrupted encrypted restore

**Branch**: Not used | **Date**: 2026-10-11 | **Spec**: [spec.md](spec.md)

**Status**: Accepted for implementation 2026-10-11. T1–T4 implemented; T5's physical-device gate remains open.

**Input**: Formerly `docs/specs/0001-interrupted-encrypted-restore-plan.md`. Restructured into the Spec Kit template on 2026-12-11; design, decisions, and evidence are unchanged. Tasks moved to [tasks.md](tasks.md).

The [feature specification](spec.md) is accepted.
This plan and [ADR 0001](../../docs/adr/0001-select-encrypted-store-generations.md) /
[ADR 0002](../../docs/adr/0002-isolate-restore-lifecycle-and-outcomes.md) were explicitly
approved on 2026-10-11, including the invalid-key verification clarification.
The maintainer separately authorized implementation. Approval is not evidence
that the recovery guarantees have been implemented or verified.

## Summary

Preserve the two restore paths. An open store replaces records transactionally.
A closed store prepares a separately located encrypted generation, then
activates its database/key pair through a protected selector. Both paths use
a write-ahead operation record and an encrypted database receipt to reconcile
completion. No orphaned candidate is activated on launch.

The design avoids trying to make Keychain and file replacement one transaction:
persist any new key first under a separate account, then select the prepared
pair. Keep the original untouched until readable verification of the selected
replacement. No copying or renaming an original journal away from its database
is required.

Unchanged: offline operation, SQLCipher, age/archive version 1 and its limits,
unlocked-device accessibility, complete protection, optional generic rest
alerts, and native presentation. No product features, dependency changes,
signed distribution, infrastructure, or cloud recovery are planned.

## Technical Context

**Language/Version**: Rust core and storage (`rook-db`, `rook-ffi`); Swift for the iOS app, through UniFFI bindings

**Primary Dependencies**: SQLCipher, age, UniFFI

**Storage**: SQLCipher database files and recovery metadata in protected, backup-excluded app storage; device keys in Keychain

**Testing**: Rust unit and integration tests; Swift transport tests; app-hosted native recovery tests; UI tests with a DEBUG-only interruption harness

**Target Platform**: iOS (simulator for automated evidence; physical iPhone for T5)

**Project Type**: Mobile app with a Rust core

**Performance Goals**: Not a goal of this feature; existing archive/resource limits are preserved

**Constraints**: Offline; unlocked-device Keychain accessibility; no plaintext persistence; no Keychain/file atomicity assumed

**Scale/Scope**: One pending operation, one prepared candidate, the selected store, and the retained original

### Repository evidence motivating the design

| Existing surface | Relevant limitation |
| --- | --- |
| [`Storage.swift`](../../apple/Rook/Storage.swift), `open` | A missing database with a persisted key can enter create-if-missing opening; recovery artifacts are not reconciled first |
| `Storage.swift`, `restore` | Temporary file, canonical key update, file replacement, and reopen have no durable operation identity |
| [`rook-db`](../../crates/rook-db/src/lib.rs), `Database::open` | Opens with `SQLITE_OPEN_CREATE`; schema 0 initializes a store; schema 1 has no restore receipt |
| `rook-db`, `replace_archive` | Transaction already gives record replacement a useful commit boundary |
| [`rook-ffi`](../../crates/rook-ffi/src/lib.rs), `restore_backup` | Snapshot construction follows commit; a throwing return alone does not prove rollback |
| [`AppModel.swift`](../../apple/Rook/AppModel.swift) | Await boundaries allow old lifecycle/edit work; privacy-covered updates are skipped; restore is a Boolean |
| [`project.yml`](../../apple/project.yml) and [`check-apple.sh`](../../scripts/check-apple.sh) | Native UI tests exist; an app-hosted repository unit-test target and restore interruption harness do not |

## Constitution Check

This plan predates the Spec Kit constitution (ratified 2026-12-10). It was approved under `AGENTS.md`, which the constitution adopts, so no separate constitution gate was run.

## Project Structure

### Documentation (this feature)

```text
specs/001-interrupted-encrypted-restore/
├── spec.md
├── plan.md
└── tasks.md
```

### Source Code (repository root)

```text
crates/rook-db/        schema-2 receipt, existing-only opening, operation-aware restore
crates/rook-ffi/       typed restore APIs and errors for Swift
apple/Rook/            repository selector, recovery storage, epoch/outcomes in the model
apple/RookRecoveryTests/   app-hosted recovery tests
scripts/ci-policy.py   required native test identities
```

The protected on-device layout is under "Data, security, and recovery design".

## Complexity Tracking

None recorded.

## Architecture decisions

- ADR 0001: persistent selector/generation layout, schema-2 receipt, and
  generation-specific keys rather than overwriting the original account.
- ADR 0002: explicit epoch/barrier and typed completion/maintenance outcomes.
- AC-04/AC-07 clarification: the accepted spec mentions invalid-key update.
  The proposed mechanism instead tests an untouched invalid legacy account
  plus a new generation-account save. This verification wording change was
  explicitly approved; the missing/invalid-key recovery contract is not relaxed.

Design approval and bounded T1-T5 implementation authorization were both
given on 2026-10-11. If a feasibility test
contradicts an ADR assumption, revisit it before proceeding.

## Data, security, and recovery design *(mandatory)*

### Protected local state

Implemented layout inside the existing protected, backup-excluded Rook directory:

```text
rook.sqlite                       legacy store; unchanged until retired
rook.sqlite-journal               legacy sidecar, when present
active-store.json                 persistent selector, once generation-based
restore-operation.json            at most one pending operation
stores/<UUID>/rook.sqlite          prepared or selected generation
stores/<UUID>/rook.sqlite-journal  that generation's sidecar, when present
```

The selector references `legacy` or a validated generation UUID and a key
reference: the legacy account or a generation UUID. Derive all paths/accounts
internally from these constrained values and the normal/test store context.
Do not accept arbitrary paths, follow symlinks, or print filesystem inventory.

Operation metadata contains format version, operation UUID, restore mode,
retained original reference (including legacy/absent/unknown), currently selected and
target references, key-reference intent, and phase. It contains no snapshot, content hash,
record count, user timestamp, source path, passphrase, or key. Bound each
metadata document to 8 KiB; reject unsupported versions, unknown fields,
invalid references, and conflicting operations.

Write metadata to a protected sibling temporary file, synchronize it, rename
atomically on the same volume, and synchronize the containing directory.
Surface every failure. Check protection/backup exclusion at creation, not
only after writing. A marker phase can lag completed work: never treat it as
commit proof.

Atomic name replacement and durable persistence are different properties.
Before adopting the concrete helper, exercise termination before/after each
write, synchronization, and rename on the supported Apple environment.
If file/directory synchronization is unsupported or its required guarantees
cannot be established, stop and revise the proposed protocol rather than
silently downgrade durability. This work does not claim arbitrary power-loss
protection.

### Encrypted database receipt and opening

Schema version 2 has a single local metadata row holding the last
restore UUID, initially absent. Migrate version 1 transactionally without
changing its routines, settings, or workouts. Set the receipt in the same
transaction that imports B. Keep it out of `Archive` and portable exports.

Add existing-only opening with no `SQLITE_OPEN_CREATE` and no schema-0
initialization. A selected missing/empty/unrecognized database is a recovery
error. SQLite may recover its own hot journal; do not delete sidecars to make
opening succeed. Supported migrations must remain data-preserving.

Expose receipt reading and operation-aware restore/candidate creation through
typed UniFFI APIs. Reuse Rust archive validation and SQLCipher configuration.
Do not serialize plaintext archives through Swift or duplicate archive rules.
An operation-aware transaction error is reconciled by reading the receipt;
never assume every error occurs before commit.

### Protocol and interruption boundaries

Each phase below is a write-ahead intent recorded before its irreversible
side effect. A pending operation excludes concurrent restore and normal
mutations until reconciled. Failure preserves the original and sufficient
evidence to classify the outcome.

#### Open-store transactional path

1. Enter the epoch barrier, freeze old edits, and persist transaction intent.
2. Drain old notification scheduling and withdraw the old rest request.
3. Rust decrypts/validates B, then commits B and the operation receipt together.
4. Close and reopen the selected database using existing-only opening. Verify
   the receipt, full archive validation, and snapshot readability.
5. Return typed completion; reconcile notifications and clear operation state
   only after verification. Cleanup/notification errors remain warnings.

If decryption/validation rejects B, prove no replacement and reconcile alerts
to A. If commit or subsequent calls fail ambiguously, reopen and inspect the
receipt before releasing the mutation barrier.

#### Closed-store generation path

1. Enter the barrier; close owned handles. Inspect selector, pending state,
   files, and Keychain without initializing storage. Persist preparation intent
   before creating a candidate.
2. Reuse an accessible valid-length key, even if it could not open the original.
   Otherwise generate a key only in memory for confirmed recovery. An
   unavailable Keychain stops work without classifying key loss.
3. Rust decrypts/validates B before creating the candidate. Import B and its
   receipt, validate/read it, close, and synchronize candidate storage. Original
   files and persisted keys remain unchanged if B is rejected.
4. When needed, persist key-save intent and add the generated key under its
   generation account. Read it back through Keychain to verify availability.
   Never replace the legacy account. Existing valid-length keys need no write.
5. Drain old notification scheduling. Persist activation intent, then atomically
   replace the selector to select the candidate and key reference. Candidate
   sidecars stay with that generation; original sidecars stay with A.
6. Open the selected database existing-only, verify receipt and readable
   records/snapshot, then record verified intent. This is the original's release
   point, not selector rename or key-save success.
7. Release superseded edits, return completion, and clean only the obsolete
   original file set, unused candidate artifacts, and unreferenced key accounts.
   Delete the operation marker last; never delete the persistent selector.

Candidate/key preparation can be abandoned; selector activation cannot be
called rolled back merely because subsequent reopen failed. No unselected
candidate is a usable active store, even if it decrypts successfully.

### Relaunch reconciliation

Inspect protection, selector, operation record, and known recovery artifacts
before any database/key creation. Open only the selected store. When no
selector has ever existed, legacy opening is allowed only if the operation's
original reference and artifact inventory do not indicate a lost selector.

| Observed state | Action |
| --- | --- |
| No selector/operation/artifacts and no legacy database | Existing genuine-first-use initialization remains allowed |
| Legacy database, no conflicting recovery state | Existing-only legacy open; key/open failure offers recovery, not reset |
| Valid selected store and matching pending operation receipt | Verify readable state; report replacement when unlocked; cleanup may be retried |
| Valid selected original and receipt does not match the pending operation | Keep original usable; report incomplete/not-applied recovery; never activate candidate |
| Selected file/key unavailable or unreadable | Keep evidence; offer unlock or explicit backup retry; do not switch to retained A |
| Malformed/unsupported metadata, dangling selector, or generation artifacts without a valid selector | Actionable recovery state; no first-use initialization, fallback, or automatic deletion |

If an open-path operation committed before marker cleanup, its receipt identifies
completion. For the closed path the selector must also select the recorded
target. A candidate receipt alone never authorizes promotion or cleanup.

A deliberate retry reads and validates a reselected backup with renewed
confirmation. If B is invalid, preserve prior recovery artifacts. If the
selected store can be verified, settle the old operation first. Otherwise,
continue the pending recovery with a fresh attempt UUID, keeping its retained
original reference rather than relabeling an unverified intermediate as the
original. Record the currently selected target separately; it must not be
deleted before the new selector activates.

After activation, a superseded unverified intermediate may be retired, but the
retained original stays until readable verification. Bound normal recovery to
one operation, one newly prepared candidate, the selected store, and the retained
original. Failures retiring an intermediate must be resolved before accumulating
another candidate. Test termination during this retry-record transition and
cleanup, not only during a first attempt. No readable original is needed for
recovery from a valid backup.

Malformed metadata cannot authorize deletion, but it must not permanently
prevent backup recovery. After validating a newly confirmed backup, preserve
the fixed-location malformed metadata and existing store artifacts, record
unknown original provenance, and select a fresh generation. Do not derive
cleanup paths/accounts from the malformed contents. Report retained unknown
artifacts as a maintenance issue; cleanup needs separate reviewed provenance.
These exceptional preserved artifacts are not an automatic generation sweep.

Legacy `restore-<UUID>.sqlite` leftovers lack operation provenance. Preserve
them and block blank-store initialization; never infer consent from their
names. A newly confirmed valid-backup recovery may proceed without deleting
them, using the same unknown-provenance policy.

### Lifecycle, outcomes, and notifications

Use ADR 0002's epoch/barrier for every command that can touch the engine,
including routine/settings/history mutations, export, open, and background
flush/close. Keep synchronous storage work off the main actor. Avoid introducing
awaits inside the critical repository file/key protocol; lifecycle messages
must not reenter it as mutations.

Notification awaits sit outside the synchronous file/key steps but inside the
logical restore barrier. If the model backgrounds between preparation and
activation, leave preparation pending and reconcile on unlock; do not invoke
activation later as an automatic continuation.

Define typed Swift outcomes for verified replacement with separate warnings,
proven non-replacement, and recovery-required/uncertain completion. Add narrow
typed Rust/FFI error categories for invalid backup, storage failure, and
existing-store failure as needed; never classify errors by localized strings.

Freeze old edits before the first restore await. Proven rejection returns
unsaved edits to A; verified replacement discards them; ambiguity quarantines
them. Retain covered completion in memory, then reconcile and present only on
foreground/unlock. A stale epoch fails explicitly before a write even when B
contains set IDs identical to A.

Serialize notification scheduling so delayed old adds finish before the
withdrawal barrier. Remove app-owned pending/delivered rest requests where
supported, then schedule only from the resulting store's original future
deadline. Reconcile on failure and launch, not only success. Already delivered
notifications and OS delivery races are not transactionally retractable;
preserve that boundary in user-facing assurances.

### Cleanup and failure policy

Do not permit another destructive restore while unresolved cleanup could lose
the retained original. After verified replacement, ordinary use may continue
with a maintenance warning and cleanup retried on unlocked launch.

Before every deletion, reread valid selector/operation state and exclude the
selected generation and every referenced key. A legacy key reused by the new
selector must survive cleanup of the legacy database. Malformed or conflicting
state does not authorize cleanup. Close handles first; remove only a known
obsolete database/sidecar set, with each failure surfaced. Preserve unexpected
files for diagnosis rather than recursively removing a broad directory.

Disk exhaustion before activation must leave A selected. A partial key save,
selector synchronization failure, or marker-write failure is reconciled from
actual selected state and receipts. No catch may reset storage or return
success-shaped defaults.

## Verification *(mandatory)*

T1-T4 are implemented. T5 combines automated evidence with a separate physical
device gate; do not treat simulator execution as completion of that gate. The task list is in [tasks.md](tasks.md).

Use Rust unit/integration tests to compare complete A/B archives, migration
records, receipt/transaction consistency, and encrypted sidecars. Extend the
existing Swift transport tests to cover the new APIs. Add an app-hosted native
repository test target through `apple/project.yml`, and include it in the
existing Rook scheme. Regenerate the project/bindings; never patch generated
files.

Add a bounded DEBUG-only interruption harness requiring the existing valid
isolated test-store UUID. Production must not honor failure/termination flags.
Pause at labeled boundaries, let the controller terminate the app/process,
then relaunch with the same synthetic store and a fresh worker. A thrown error
that executes cleanup is not evidence for abrupt termination. For Rust commit
boundaries use a test-only worker controlled from an integration test; do not
expose fault controls through production bindings.

Add tests for corrupt/truncated metadata, missing selector with leftover
generations, unexpected sidecars, low-space writes, lost keys, expired deadlines,
duplicate retries, covered success, warning-only cleanup, and same-ID stale
edits. Capture synthetic evidence only; do not collect application containers,
keys, passphrases, or private diagnostic payloads as CI artifacts.

Use the existing commands in [`docs/ci.md`](../../docs/ci.md): repository checks for
documentation/config/tooling, `bash scripts/check-rust.sh` for Rust changes,
and `SIMULATOR_UDID=<available-iPhone-UUID> bash scripts/check-apple.sh` for the
binding/native changes. Run targeted selectors during development, then these
covering checks before review. Adding a native target may require updating
native-result policy tests; keep the same required `CI Pass`, not a second
aggregate or unreviewed infrastructure change.

The current native-result policy checks a minimum of five passing tests, not
the presence of a repository test target. Extend result verification to require
the new recovery tests as well as the existing UI suite; a misconfigured scheme
that runs only the old tests must fail, even if its total count is green.

Record each AC scenario's environment and result during implementation.
Hardware locking/Keychain/file-protection evidence remains a separate
maintainer gate with synthetic data and maintainer-controlled signing.
Unavailable hardware leaves that evidence blocked, not silently satisfied by
the simulator or unsigned build.

### Implementation evidence

The local Apple environment is Xcode 27 / iPhone 17 Pro simulator on iOS 26.5.
The hosted baseline remains Xcode 26.6; the new source has not been pushed or
verified in hosted CI. Existing keyboard-edit runtime warnings remain.
The covering native run passed all 20 required tests without skips and the
test-identity gate. Rust formatting/Clippy/tests, Swift transport, unsigned
device/Release compilation, repository lint/policy, and dependency policy also
passed. Release test controls were absent from the compiled binary.

| Contract scenario | Evidence | Boundary |
| --- | --- | --- |
| AC-01 | Rust malformed/version/duplicate/tamper/passphrase cases; native rejected backup/cancelled barrier; exact 64/65 MiB limit tests | Source backup remains unchanged; no claim about arbitrary external file-provider availability |
| AC-02 | Rust test worker is terminated immediately before/after transaction commit; full archives and receipts are compared after reopening | Controlled process termination, not arbitrary physical power loss |
| AC-03 to AC-05 | Native metadata write/sync/rename failures, candidate/key/selector checkpoints, and app termination/relaunch | Real simulator filesystem/Keychain plus injected failures; no physical lock or actual disk-exhaustion proof |
| AC-06 | Reopen interruption retains original; cleanup errors remain warnings; prior receipts cannot acknowledge new attempts | Known-provenance cleanup only; unknown artifacts remain retained |
| AC-07 | Missing/invalid simulator keys, cross-key restore, repeated recovery, existing-only opening, and whole-archive comparisons | Replacement-device semantics with synthetic keys, not a signed physical replacement-device drill |
| AC-08 | Epoch checks, covered completion, invalid edit quarantine, and fresh app processes | Device-lock/file-protection enforcement still needs hardware |
| AC-09 | Same-ID stale-set rejection; serialized notification fake drains delayed adds, tests expired deadlines and warning-only scheduling failure | System notification delivery races/already displayed alerts are not transactional |
| AC-10 | Rust encrypted database/journal checks; native bounded/strict metadata, symlink rejection, atomic updates, and backup exclusion | Simulator cannot attest complete file-protection enforcement |

Covering commands and final result-bundle evidence are recorded in
[`docs/ci.md`](../../docs/ci.md). No personal store, passphrase, or device key was used
as a fixture or included in published artifacts.

### Remaining maintainer hardware gate

Follow step 1 of [`docs/device-readiness.md`](../../docs/device-readiness.md).

Use a disposable synthetic store, never irreplaceable workout data. The
maintainer selects their signing team and physical iPhone in Xcode locally;
no signing or permanent product identity is chosen by the agent. Run the Rook
scheme's UI and recovery targets on that device, then check actual lock/unlock,
privacy covering, protected-key access, rest alerts, interrupted recovery,
and restore on a second device with a different device key.

Keep a portable encrypted backup until readable reopen. Record device/iOS,
scenario, and result without keys, passphrases, filenames, or workout contents.
Physical-device, VoiceOver, arbitrary power-loss, and independent security
assessment remain unverified. T5 is not fully closed while this gate is blocked.

## Revisions

- 2026-12-11: Moved from `docs/specs/` into the Spec Kit layout and template, and split tasks into `tasks.md`. No design, decision, or evidence change.

## Notes

The spec says what users can rely on; the ADRs compare why these mechanisms
are preferred; this plan connects those decisions to code surfaces and exact
evidence. A proposed ADR is not an approved decision, and a green implementation
test is not automatically a physical-device or security assurance.

Reference: SQLite's [atomic commit](https://www.sqlite.org/atomiccommit.html)
and [rollback-journal locking](https://www.sqlite.org/lockingv3.html) explain
why a receipt belongs in the replacement transaction and why database
sidecars must remain paired. These references do not verify rook's protocol.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-10-11 | Plan | Maintainer accepted this plan, ADR 0001, and ADR 0002, including the invalid-key verification clarification. |
| 2026-10-11 | Implementation | Maintainer authorized the bounded T1–T5 implementation. |
