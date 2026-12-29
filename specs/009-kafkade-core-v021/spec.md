# Feature Specification: Adopt kafkade-core v0.2.1: KafkadeKit and the shared checks

**Feature Branch**: `009-kafkade-core-v021`

**Created**: 2026-12-28

**Status**: Accepted 2026-12-28; implemented 2026-12-29 (#159); pilot report updated 2026-12-28

**Input**: User description: "the adoption of the new version of kafkade-core" (issue #158). kafkade-core
[`v0.2.1`](https://github.com/kafkade/kafkade-core/releases/tag/v0.2.1) completes what the Phase 1
pilots adopt: the `KafkadeKit` Swift package (`KafkadeKeychain`, `KafkadeProtection`) and
`kafkade-testkit` with the four shared checks. rook adopted `v0.2.0` in spec 008 (#151, #157).

[ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md) decides the adoption.
kafkade-core's [vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md)
(keys and Keychain item names), [conventions](https://github.com/kafkade/kafkade-core/blob/main/docs/conventions.md#using-a-release-in-an-app)
and [shared checks](https://github.com/kafkade/kafkade-core/blob/main/crates/kafkade-testkit/README.md#shared-checks)
are the contract; where they disagree with this spec, they win.

**Guiding rule** (maintainer, 2026-12-27): no real-world rook data exists, so the shared standard,
pattern and format win over preserving anything rook built before. Where kafkade-core implements
or specifies an aspect, rook uses that and removes its own.

Words used here:

- **Library**: rook's encrypted database with its key check, as in spec 008.
- **Library id**: 16 random bytes the vault format gives each library when it is made, never
  reused. Keychain items and, here, the library's folder are named after it.
- **Device key**: the library's 32-byte database key, kept in a device-only Keychain item named
  `database.<library_id>`.
- **Shared checks**: kafkade-core's four Phase 1 checks every app passes: C1 nothing readable at
  rest, C2 no secret in files or text, C3 interruptions leave a library that opens, needs repair or
  is refused, never missing or replaced, C4 nothing readable after an interruption.

## User Scenarios & Testing *(mandatory)*

The person using rook sees almost nothing new: the app still opens with no password, still keeps
the key on this device only, and still hides its content in the app switcher. What changes is that
all of it now runs through the code every kafkade app shares, and rook proves it with the shared
checks.

### User Story 1 - The key is kept by the shared Keychain code (Priority: P1)

The lifter opens rook every day. The library's device key is saved and read by `KafkadeKeychain`,
named after the library's id, on this device only and readable only while the device is unlocked.
Each outcome the shared code reports (found, missing, not available now, or another failure) leads
to the right message. A locked device is never treated as a missing key.

**Why this priority**: The key is what keeps the library readable; Phase 1 pilots adopt the shared
Keychain module, and rook's own Keychain code is what it replaces.

**Independent Test**: On a fresh install, log a workout, relaunch, and confirm it's there. Then
list the app's Keychain items: one device-only item named `database.<library_id>` in rook's
service and access group, and nothing else.

**Acceptance Scenarios**:

1. **Given** a fresh install, **When** rook launches, **Then** it makes a library id and a device
   key with kafkade-core, saves the key with `KafkadeKeychain` as `database.<library_id>`, creates
   the library, and opens to the empty start screen.
2. **Given** a library and its key, **When** rook launches with the device unlocked, **Then** the
   key is read through `KafkadeKeychain` and the library opens as before.
3. **Given** the device is locked or not yet unlocked since it started, **When** rook needs the
   key, **Then** rook says protected storage is unavailable and to unlock; it never reports a
   missing key or offers a restore for that reason.
4. **Given** the library's Keychain item is missing, **When** rook launches, **Then** it explains
   that the key is missing and offers a restore, creating nothing.

---

### User Story 2 - The library's folder is protected by the shared code (Priority: P1)

The library's folder, and every file in it, get the file protection class rook chooses and are
excluded from device backups by `KafkadeProtection`, which reads both back. When rook isn't the
active app, the shared cover hides its content in the app switcher.

**Why this priority**: These are the at-rest and on-screen protections Phase 1 moves into shared
code. rook already protects each file itself; this replaces that.

**Independent Test**: Create a library, restore a backup, and inspect the folders: each library
folder and file report the chosen class (on a device) and are excluded from backup. Background the
app: the app switcher shows rook's cover, not the workout.

**Acceptance Scenarios**:

1. **Given** a new or restored library, **When** it is created, **Then** its folder and every file
   in it get rook's protection class and backup exclusion through `KafkadeProtection`, and files
   made later (journals, a rewritten key check) take the folder's class.
2. **Given** protection can't be applied, **When** rook creates or opens a library, **Then** it
   reports a fixed, actionable error, and never continues unprotected or names a path.
3. **Given** any screen or sheet is showing, **When** rook stops being the active app, **Then** the
   shared cover hides the content, including from accessibility, and rook's own lifecycle behaviour
   (saving edits and closing storage in the background) is unchanged.

---

### User Story 3 - rook passes the shared checks (Priority: P1)

rook's tests run kafkade-core's four shared checks on its own library journeys: creating, opening,
logging a workout, finishing it, and restoring a backup. Each passes on every pull request, and a
passing run is linked from the Phase 1 issue.

**Why this priority**: Phase 1 exits only when every app "encrypts by default through the shared
code and passes the shared checks".

**Independent Test**: Run rook's Rust tests: the C1–C4 tests run with made-up markers and keys and
pass; breaking encryption or leaking a key in a message makes them fail.

**Acceptance Scenarios**:

1. **Given** a journey with a made-up marker in every piece of content, **When** the library's
   folder and temporary folders are scanned, **Then** the marker isn't readable anywhere (C1).
2. **Given** the same folders and every error and message rook's tests capture, **When** they're
   checked for the made-up keys, **Then** no key appears in any form (C2).
3. **Given** creating, opening, migrating and one save, each stopped at every named point and
   counted tick, **When** rook opens what was left, **Then** it opens, needs repair, or is refused
   as expected, and the library is never missing or replaced (C3), and a scan before reopening
   finds nothing readable (C4).

---

### User Story 4 - rook runs on v0.2.1 everywhere (Priority: P2)

rook's Rust packages and its Swift package come from the same kafkade-core release, `v0.2.1`, as the
conventions require, and the exact versions are recorded so builds are reproducible.

**Why this priority**: It's the precondition for the stories above and keeps the version check
meaningful, but has no behaviour of its own.

**Independent Test**: The dependency report shows every `kafkade-*` crate and `KafkadeKit` at
`0.2.1` from the tag, and the recorded resolution files are committed.

**Acceptance Scenarios**:

1. **Given** the build, **When** dependencies resolve, **Then** `kafkade-crypt`, `kafkade-store`,
   `kafkade-testkit` (tests only) and `KafkadeKit` are all `0.2.1` from the same tag.
2. **Given** a release build, **When** it is inspected, **Then** it contains no test-only kafkade
   code (`kafkade-testkit`, `KafkadeTestSupport`).

---

### Edge Cases

- A library made by a build before this change (at the root or in a UUID folder, with its key in
  rook's old Keychain accounts): reported as files rook doesn't recognise, with a restore offered,
  and left as it is (D1). It is never renamed, moved or migrated.
- The Keychain reports "not available now" during a restore: the restore stops before anything is
  selected, and the original stays usable.
- Saving a key finds an item already there (`alreadyExists`): rook never replaces a key; it
  reports the conflict and creates nothing.
- A Keychain failure is reported as a number only; messages never include key bytes.
- File protection reports `notSupported` (the macOS scaffold or host tests): accepted only where the
  platform has no protection classes, never on iOS.
- A sheet presented above the root view: the shared cover is applied to it too.
- An interruption inside the shared create, open or runner: covered by kafkade-store's own tests;
  rook stops around those calls (shared checks, "What points and ticks reach").

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST take `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` from the
  `v0.2.1` tag and `KafkadeKit` at exactly `0.2.1`, with `kafkade-testkit` and `KafkadeTestSupport`
  in tests only, and MUST commit the files that record the resolved versions.
- **FR-002**: Every library MUST get a library id from kafkade-crypt when it is made, and its device
  key MUST be kept with `KafkadeKeychain` as `database.<library_id>` in rook's existing service
  `com.kafkade.rook.database.v1`, device-only and readable only while unlocked (N-02, N-07).
- **FR-003**: rook MUST remove its own Keychain code for the device key and use only
  `KafkadeKeychain`'s save, read and delete, mapping each of its results to a specific outcome; "not
  available now" MUST never be treated as a missing key.
- **FR-004**: rook MUST never replace an existing key item and never fall back to a new key, a new
  library or plaintext when a Keychain operation fails (N-02).
- **FR-005**: Each library's folder and the files in it MUST get rook's protection class and
  backup exclusion through `KafkadeProtection`, read back after applying, and rook MUST remove its
  own per-file protection code.
- **FR-006**: rook's app-switcher cover MUST use `KafkadeProtection`'s cover on the root view and
  every sheet, keeping rook's own cover design and its background lifecycle (saving, closing
  storage, the restore barrier).
- **FR-007**: Restore MUST keep spec 008's guarantees: a new library with a new library id and key,
  verified through the shared Keychain read and safe opening before it is selected, and cleanup
  MUST delete a discarded library's Keychain item through `KafkadeKeychain`.
- **FR-008**: rook's tests MUST run the four shared checks C1–C4 on creating, opening, logging and
  finishing a workout, and restoring a backup, using `kafkade-testkit`, on every pull request.
- **FR-009**: Messages, logs and errors MUST NOT include keys, key bytes, library ids, file paths
  or workout content (checked by C2); library ids appear only in Keychain item and folder names.
- **FR-010**: Each special case found MUST be added to the pilot report on
  kafkade/kafkade-core#25 before this spec is marked Implemented.
- **FR-011**: `SECURITY.md`, the dependency notes and a status note in ADR 0001 MUST describe the
  shared Keychain items, folder protection, the library layout, the cover and the shared checks.

### Key Entities

- **Library id**: 16 random bytes per library, from kafkade-crypt; names the library's Keychain item
  and folder. Never reused, never in a backup.
- **Device key item**: `database.<library_id>` in rook's service and access group, device-only,
  readable while unlocked.
- **Library folder**: holds one library's database, journal and key check; carries the protection
  class and backup exclusion.
- **Shared check run**: one journey under C1–C4, with made-up markers and keys; it passes or names
  what failed, without showing content.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After any journey, the app's Keychain holds exactly one device-key item per library on
  disk, named after its library id, and none for removed libraries.
- **SC-002**: All four shared checks pass for every journey in FR-008, in CI, on every pull
  request.
- **SC-003**: Every library folder and file inspected on a device reports rook's protection class
  and backup exclusion; on the simulator, backup exclusion is checked and the class is recorded as
  hardware-only evidence.
- **SC-004**: Launch time to the start screen stays within 10% of spec 008's measurement on the same
  simulator.
- **SC-005**: Every existing interrupted-restore and recovery test passes after adapting to the new
  names.
- **SC-006**: The release app contains no test-only kafkade code, and rook contains no Keychain or
  file-protection code of its own for the library.

## Assumptions

- kafkade-core `v0.2.1` changes no interface rook already uses; its fixes are Windows-only
  (release notes).
- No real rook library exists (ADR 0017); libraries from earlier builds can be refused.
- The Keychain service stays `com.kafkade.rook.database.v1` and the bundle identifier stays
  `com.kafkade.rook` (ADR 0012); only item names change, which N-07 allows because no data is
  stranded.
- rook keeps the Standard key policy: no password, no Face ID requirement; the optional lock is
  #62 and out of scope.
- File protection behaviour and Keychain lock behaviour are verified on hardware in #36; the
  simulator doesn't report protection classes.

## Traceability *(mandatory)*

- **Release requirements**: N-02 (encrypted storage), N-03 (privacy: the cover), N-05 (shared
  core boundary), N-07 (permanent identity); R-04 (restore) must keep passing.
- **Issue**: #158; kafkade/kafkade-core#26 (Phase 1 roadmap), kafkade/kafkade-core#25 (stop and
  check)
- **Related ADRs**: [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md),
  [ADR 0012](../../docs/adr/0012-permanent-bundle-identifier.md),
  [ADR 0001](../../docs/adr/0001-select-encrypted-store-generations.md); spec 008

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-core version | Rust crates from the `v0.2.0` tag; no Swift package; no testkit | `Cargo.toml` |
| Device key storage | rook's own `DeviceKey` (SecItem calls): service `com.kafkade.rook.database.v1`, accounts `database-key` and `database-key-generation-<uuid>`, `WhenUnlockedThisDeviceOnly`, no explicit access group | `apple/Rook/Storage.swift` `DeviceKey` |
| Library location | First library at `Rook/rook.sqlite`; restored ones at `Rook/stores/<uuid>/rook.sqlite`; references hold a generation UUID for files and key | `apple/Rook/RecoveryStorage.swift` |
| File protection | Folder created with complete protection; each database and key check set to complete and excluded from backup by rook | `RecoveryFiles.protect`, `protectKeyCheck`, `RookRepository.location` |
| App-switcher cover | rook's own `privacyCover` state and overlay on the root and each sheet, driven by its scene-phase handling | `apple/Rook/RookApp.swift`, `apple/Rook/AppModel.swift` |
| Plaintext and key checks | rook's own tests: no workout text in library files, refusal messages without paths | `crates/rook-db/tests/workout_store.rs`, `library.rs` tests |
| Entitlements | No explicit Keychain access group | `apple/project.yml` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: The library format and schema don't change. Each library gets
  a library id. Keychain items are renamed to the vault format's names, and library folders may be
  renamed (D1). Libraries and Keychain items from earlier builds are refused and left as they are,
  never moved or deleted.
- **Encryption, keys, and secrets**: The key stays 32 random bytes, device-only, readable while
  unlocked, now kept by the shared module with an explicit access group (D2). Failures never fall
  back to a new key, a new library or plaintext.
- **Interruption and recovery**: Restore keeps spec 008's order (new library, key saved, verified
  through the shared read and safe opening, then selected). The shared checks add interruption
  tests around create, open, migrate and save.
- **Privacy**: The cover keeps hiding content in the app switcher. Keychain results carry status
  numbers, never bytes; protection errors carry codes, never paths. Test markers and keys are
  made up.

## Out of scope

- The optional Face ID, Touch ID or passcode lock (#62), even though `KafkadeKeychain` supports it.
- iCloud Keychain, sync, recovery codes and the Protected policy.
- The shared backup file (kafkade-core Phase 2).
- Physical-device verification (#36).
- Importing or carrying over libraries or Keychain items from earlier builds.

## Decisions

### D1: Library ids and folders

The vault format makes a 16-random-byte library id with each library and names its Keychain item
after it. rook's first library has no id, and restored ones use a UUID generation (not 16 random
bytes).

- **Options**:
  - A: Every library, the first included, lives in `stores/<library_id>/`, named after its
    kafkade-crypt library id, and references name the library id. The root library layout goes
    away.
  - B: Keep the first library at the root and store its library id beside it; restored libraries
    use library ids in place of UUIDs.
- **Recommendation**: A. One layout for every library, ids from kafkade-crypt as the format
  specifies, and no special first library; the guiding rule favors it, and no data needs carrying
  over.
- **Status**: Decided 2026-12-28: A (the recommendation)

### D2: Keychain access group

`KafkadeKeychain` requires an explicit access group, so another group's item with the same name
can't be read. rook has no entitlement listing one and relies on the default.

- **Options**:
  - A: Add the `keychain-access-groups` entitlement with rook's default group
    (`$(AppIdentifierPrefix)com.kafkade.rook`) and pass it to every item.
  - B: A new, separate group for the library keys.
- **Recommendation**: A. It's the group rook already uses implicitly, it needs no new
  capability, and it stays within ADR 0012's team and identifier.
- **Status**: Decided 2026-12-28: A (the recommendation)

### D3: Where the shared checks run

- **Options**:
  - A: In rook's Rust tests, with `kafkade-testkit`'s scanner and interruption runner on the
    Rust library journeys, in CI on every pull request.
  - B: A, plus `kafkade-scan` over the simulator app container after the native tests.
- **Recommendation**: A now. It covers the four checks as the testkit's example app does and runs
  on every pull request. B adds the Keychain-and-UI path and could follow when the testkit's
  container scan is used by another pilot.
- **Status**: Decided 2026-12-28: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-28 | Spec | Accepted by the maintainer with the recommendations (D1 A, D2 A, D3 A): "accept spec with your recommendations" |
