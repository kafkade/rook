# Feature Specification: Adopt kafkade-core's shared store and keys

**Feature Branch**: `008-kafkade-core-store`

**Created**: 2026-12-27

**Status**: Accepted 2026-12-27; implemented 2026-12-27 on branch `008-kafkade-core-store`, pending the pilot report (SC-007)

**Input**: User description: issue #151 "feat: adopt kafkade-core's shared store and keys (Phase 1 pilot)". rook is one of three Phase 1 pilots in kafkade-core's roadmap, as the simplest Standard app. Adopt `kafkade-store`'s safe opening and `kafkade-crypt`'s database key and key check from the next kafkade-core release, as ADR 0017 decided. Install the release from its tag; SQLCipher on Apple's CommonCrypto. The library is always encrypted, with no plaintext fallback. Report every special case back to kafkade-core's stop and check.

[ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md) decides what changes, and
kafkade-core's [design](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md#safe-opening)
and [vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)
hold the rules for opening a library. This spec links to them and doesn't restate them. Where they
disagree with it, they win and this spec is wrong.

**Guiding rule** (maintainer, 2026-12-27): no real-world rook data exists, so the shared standard,
pattern and format win over preserving anything rook built before. Where kafkade-core implements
or specifies an aspect, rook uses that and removes its own.

Words used here:

- **Library**: rook's encrypted database on the phone, with its key check beside it.
- **Device key**: the random 32-byte key that encrypts the library, kept in the Keychain on this
  device only. The vault format calls it the database key.
- **Key check**: a small file beside the database, made from the key, that helps tell a wrong key
  from a damaged file. It is a hint, never proof, and no result of it creates, resets or replaces
  a library.
- **Safe opening**: kafkade-store's rules for opening. Creating and opening are separate, opening
  never creates, and the database code must be SQLCipher, recent enough and using the expected
  crypto provider.
- **Journal**: the file SQLite keeps beside the database while it writes. After a crash it may hold
  a change that must be undone before the database can be read. Undoing it is a **repair**.
- **Shared release**: the kafkade-core release rook uses. `v0.2.0` (2026-12-27) is the first that
  carries `kafkade-crypt` and safe opening.

## User Scenarios & Testing *(mandatory)*

The person using rook shouldn't notice this change, except that a library that can't open is
explained more precisely, and is never lost or replaced because a check failed.

### User Story 1 - My workouts open as before, through the shared code (Priority: P1)

The lifter opens rook every day. Their library opens through the shared safe opening, with the
device key from the Keychain, and everything is where they left it, including an active workout and
its rest timer.

**Why this priority**: This is the pilot. Every launch goes through it, and kafkade-core's stop and
check needs a real app using the shared code.

**Independent Test**: On a fresh install, log a workout, force-quit, relaunch, and confirm the
workout and its rest deadline are intact. Inspect the app's files: the database is encrypted, its key
check sits beside it, and nothing readable about the workout is outside the database.

**Acceptance Scenarios**:

1. **Given** a fresh install, **When** rook launches the first time, **Then** it makes a new device
   key, saves it in the Keychain, creates an empty encrypted library with its key check, and shows
   the empty start screen with the optional example routine.
2. **Given** an existing library and its device key, **When** rook launches, **Then** the library
   opens through safe opening and shows the same routines, history, settings and active workout as
   before the relaunch.
3. **Given** a build whose database code isn't SQLCipher, is older than the shared minimum, or uses
   a crypto provider other than Apple's, **When** rook launches, **Then** it opens nothing, touches
   no file, and shows that this build can't protect the data.

---

### User Story 2 - A library that won't open is explained and kept (Priority: P1)

Something has gone wrong: the device key is missing or different, the database is damaged, or a
crash left a journal. rook says which it most likely is, keeps every file as it was, and points to
restoring a backup. It never makes a blank library in its place.

**Why this priority**: Shared safe opening exists to prevent exactly this loss. N-02 forbids silent
resets or new-key fallbacks.

**Independent Test**: With synthetic libraries, run each refusal case: a missing database, a wrong
key with a mismatched key check, a damaged page with a matching key check, an unencrypted file, and a
leftover journal. Confirm each shows its message and leaves every file and Keychain item unchanged.

**Acceptance Scenarios**:

1. **Given** the device key doesn't match and the key check doesn't match it either, **When** rook
   opens, **Then** it says the key is probably wrong, changes nothing, and offers to restore a backup.
2. **Given** the database is damaged and the key check matches the key, **When** rook opens,
   **Then** it says the library is probably damaged, keeps it, and offers to restore a backup.
3. **Given** the database doesn't open and the key check is missing or unreadable, **When** rook
   opens, **Then** it says the key is wrong or the library is damaged, without guessing which.
4. **Given** a crash left a journal and the key check matches the key, **When** rook opens,
   **Then** the journal is repaired, the library opens with the last completed change, and rook
   says a repair happened (D2).
5. **Given** a journal that must be repaired and a key check that is missing or doesn't match,
   **When** rook opens, **Then** nothing is repaired or changed, and rook says the library needs
   repair it can't safely do.
6. **Given** the database is missing, **When** rook opens, **Then** no blank library is created,
   whether or not a key check, journal or device key is still there.

---

### User Story 3 - A library that opens fixes its own key check (Priority: P2)

The database opens with the device key, but its key check is missing, unreadable or made from
another key. rook opens normally and writes a fresh key check, so a later failure can be explained.

**Why this priority**: It keeps the hint useful after an interruption or a file-level copy, but the
library opens without it.

**Independent Test**: Delete or corrupt the key check of a working library, relaunch, and confirm
the library opens, the key check matches again, and nothing else changed.

**Acceptance Scenarios**:

1. **Given** a library that opens and a key check that is missing or doesn't match, **When** rook
   opens it, **Then** the library opens and the key check is replaced with one made from the key.
2. **Given** a library that opens and a key check from a newer version, **When** rook opens it,
   **Then** the library opens and the key check is left alone.

---

### User Story 4 - Restore makes a new library beside the current one (Priority: P2)

The lifter restores an encrypted backup. Following the vault format's
[restoring](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#restoring)
rules, rook always prepares a new library beside the current one, with a new device key and its own
key check, through the shared create, and switches only after confirmation and verification. The
in-place restore of an open library and the reuse of the current key are removed (D3).

**Why this priority**: Restore is how a person recovers from every refusal in Story 2, and from a
library made by an earlier build (D1), so it must work through the shared code. The backup file
itself stays rook's until Phase 2.

**Independent Test**: Restore a synthetic backup over a library with data, interrupting at every
checkpoint, and confirm each prepared library has its own new key, a key check that matches it, and
opens through safe opening, while the current library stays untouched until the switch.

**Acceptance Scenarios**:

1. **Given** a valid backup and its passphrase, **When** the lifter confirms the restore, **Then**
   rook creates a new library with a new device key through the shared create, verifies it opens
   through safe opening, and only then switches to it in one step.
2. **Given** an open, readable library, **When** the lifter restores, **Then** the restore still goes
   to a new library beside it; nothing is written into the open one.
3. **Given** a restore interrupted at any checkpoint, **When** rook relaunches, **Then** it opens
   either the original or the verified restored library, and cleanup removes the unused library's
   database, journal, key check and device key.

---

### Edge Cases

- A library from a build before this change, which the migration runner didn't mark: it is refused
  with a message to restore a backup, and left as it is (D1). Backups from those builds still
  restore, because the backup file doesn't change here.
- The device is locked when rook opens: the Keychain read fails, and rook shows the existing
  "Protected storage is unavailable" message without opening anything.
- Another connection holds the library, for example during a background close: rook reports it's
  busy and retries; it doesn't treat it as damage.
- The key check can't be written after a successful open (disk full): the library still opens, and
  rook tries again on the next open.
- Creating finds a database, a journal or a key check already at the path: creating is refused and
  nothing is changed.
- Termination between saving a new device key and creating the library: on relaunch, a key without
  a library is reported, as today, and no blank library is created.
- UI test fixtures (`ROOK_FIXTURE`) create their libraries through the same shared create.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: rook MUST create and open its library only through kafkade-store's create and safe
  opening from a tagged kafkade-core release, installed from the tag, and keep no other way to
  create or open it.
- **FR-002**: rook MUST name Apple's CommonCrypto as its crypto provider, and its build MUST link
  SQLCipher with CommonCrypto and no bundled OpenSSL.
- **FR-003**: Opening MUST never create a library. rook MUST create one only on a first launch with
  no library, no recovery files and no device key, as today.
- **FR-004**: A new device key MUST come from kafkade-crypt's database key, and rook MUST keep it in
  the Keychain under the existing service `com.kafkade.rook.database.v1`, on this device only and
  readable only when the device is unlocked (N-02, N-07).
- **FR-005**: Each library MUST have a key check beside it, named as the vault format says and
  protected like the database.
- **FR-006**: rook MUST map every refusal from safe opening to a specific message that names the
  likely cause and the next step, and MUST change no file and no Keychain item for any of them.
- **FR-007**: rook MUST NOT fall back to an unencrypted database, a new key or a new library when
  creating or opening fails, and MUST NOT delete or reset anything to recover (N-02).
- **FR-008**: When opening finds a journal that must be repaired, rook MUST let the shared code
  repair it only if the key check matches the key, and MUST tell the person when a repair happened
  (D2).
- **FR-009**: When a library opens and its key check is missing, unreadable or doesn't match, rook
  MUST replace the key check with one made from the key. It MUST leave a newer key check alone.
- **FR-010**: Every restore MUST create a new library beside the current one, with a new device key,
  through the shared create, following the vault format's restoring rules. rook MUST NOT restore
  into an open library or reuse an existing device key. Cleanup MUST remove a discarded library's
  database, journal, key check and device key together (D3).
- **FR-011**: rook MUST apply its schema only through kafkade-store's migration runner, as one
  initial step that creates the current schema, and MUST remove its own migration code. A library
  the runner refuses MUST be left unchanged, with a message to restore a backup (D1).
- **FR-012**: Messages, logs and errors MUST NOT include the key, the key check's bytes, file paths
  or workout content.
- **FR-013**: Each case where rook needed something the shared code or format doesn't provide MUST
  be recorded and reported to kafkade-core's stop and check (kafkade/kafkade-core#25) before this
  spec is marked Implemented.
- **FR-014**: `SECURITY.md` MUST describe the new opening, key check, provider, migrations, restore
  and refusal messages, and ADR 0001 MUST be marked as superseded where this changes it.
- **FR-015**: Where kafkade-core implements or specifies an aspect of storage or keys, rook MUST use
  it and remove its own version, adding no rook-only option or compatibility path.

### Key Entities

- **Library**: the encrypted database, its key check and, after a crash, its journal. rook keeps one
  in use and, during a restore, a prepared one beside it.
- **Device key**: 32 random bytes in the Keychain, one per library generation, never in a backup.
- **Key check**: a small versioned file beside the database, made from the device key. It holds no
  workout content.
- **Open result**: opened, with the key check's state, or one of the shared refusals (not found, not
  encrypted, probably wrong key, probably damaged, wrong key or damaged, needs repair, busy, unsafe
  database code, can't write).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every row of the vault format's local-library refusal table (L1 to L18) that rook can
  reach has a test, and each passes with the expected result and every file unchanged where the row
  says so.
- **SC-002**: In 100% of refusal cases, the library's files and the Keychain item are byte-for-byte
  the same afterwards.
- **SC-003**: A routine, a finished workout and an active workout with its rest deadline survive a
  relaunch on a library created by this build.
- **SC-004**: Launching to the start screen takes no longer than before the change, within 10%, on
  the same simulator.
- **SC-005**: The shipped app contains no OpenSSL, and a scan of the app's data folder after
  logging a synthetic workout finds none of its exercise names or notes in plain text.
- **SC-006**: Every interruption checkpoint from spec 001 has a passing test under the new restore,
  and in every case the original library is either still selected or replaced only by a verified one.
- **SC-007**: kafkade-core's stop and check receives rook's report, with every special case or "none".

## Assumptions

- kafkade-core `v0.2.0` provides everything this spec needs: `kafkade-crypt`'s database key and key
  check, and `kafkade-store`'s create, safe opening, key-check repair and migration runner. If the
  plan finds a gap, it goes to kafkade-core first (FR-013).
- `rusqlite` and SQLCipher versions are the ones kafkade-store accepts (SQLCipher 4.21.0 or later).
  Only one SQLite can be in the app, so rook uses kafkade-store's `rusqlite` version.
- No real rook library or backup exists (ADR 0017). rook holds only data that can be lost until
  kafkade-core's Phase 4.
- `KafkadeKeychain` and `KafkadeProtection` aren't built yet (kafkade/kafkade-core#23). rook keeps
  its own Keychain and file-protection code until they are; they are out of scope here.
- The backup file and its archive stay rook's own until kafkade-core's `kafkade-backup` replaces them
  in Phase 2 (ADR 0017). Restore already follows the format's restoring rules here (D3).
- Spec 001's guarantees for interrupted restore still hold; its in-place restore and key reuse are
  superseded, as ADR 0017 decided.
- The Keychain service, bundle identifier and file locations don't change (ADR 0012).

## Traceability *(mandatory)*

- **Release requirements**: N-02 (encrypted storage), N-04 (data-preserving change), N-05 (shared
  core boundary), N-07 (permanent identity); R-04 (restore) must keep passing.
- **Issue**: #151; kafkade/kafkade-core#26 (Phase 1 roadmap), kafkade/kafkade-core#25 (stop and check)
- **Related ADRs**: [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md),
  [ADR 0001](../../docs/adr/0001-select-encrypted-store-generations.md), [ADR 0012](../../docs/adr/0012-permanent-bundle-identifier.md)

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| SQLCipher build | Bundled SQLCipher with vendored OpenSSL | `Cargo.toml` (`rusqlite` feature `bundled-sqlcipher-vendored-openssl`) |
| Opening | rook's own `open_with_mode`: opens with SQLite flags (creating only when asked), checks `cipher_version` is non-empty, sets the key with a `PRAGMA key` SQL string, reads `sqlite_master`, then checks `user_version` | `crates/rook-db/src/lib.rs` `Database::open_with_mode` |
| Version and provider check | Only that some SQLCipher version exists; no minimum, no provider check | same |
| Key check | None | same |
| Journal | Delete rollback journal, `synchronous = FULL`; SQLite rolls back a hot journal implicitly on first read | same |
| Schema | Own `user_version` chain, schemas 1 to 12, each step transactional | same; `SECURITY.md` "Local storage" |
| Device key | 32 bytes from `SecRandomCopyBytes`, Keychain generic password, `WhenUnlockedThisDeviceOnly`, one account per key generation | `apple/Rook/Storage.swift` `DeviceKey` |
| First launch | Creates a key and a library only with no library, no recovery files and no key | `apple/Rook/Storage.swift` `reconcile(allowInitialization:)` |
| Open failure messages | Missing database, missing key, invalid key, locked device; other errors show the storage error text | `apple/Rook/Storage.swift` `StorageFailure`, `openSelected` |
| Restore | Prepares a new generation beside the current one (or a transaction in place), reusing the current key generation when one exists | `apple/Rook/Storage.swift` `restore`; spec 001 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: A key check file is added beside each library. The schema is
  applied through kafkade-store's runner as one initial step, which marks the database with rook's
  migration set; rook's schema 1 to 11 migrations are removed (D1). Libraries from earlier builds
  are refused and left unchanged; their data comes back by restoring a backup. The backup archive is
  unchanged.
- **Encryption, keys, and secrets**: Always encrypted. SQLCipher moves to Apple's CommonCrypto, and
  opening refuses any other provider, too-old SQLCipher or plain SQLite before touching a file. The
  key goes to SQLCipher through its key call, not SQL text. The device key stays in the Keychain on
  this device only. No failure falls back to plaintext, a new key or a new library.
- **Interruption and recovery**: Opening checks read-only first, so an interrupted open changes
  nothing. A crash journal is repaired only when the key check matches, and rook says so (D2).
  Restore always builds a new library with a new key beside the current one (D3), keeps spec 001's
  interruption guarantees, and is how the person recovers from every refusal.
- **Privacy**: The key check holds no workout content. Messages and errors name the result only:
  never the key, key check bytes, paths or content. Nothing leaves the device.

## Out of scope

- The shared backup file, its archive layout and its work factor (ADR 0017, kafkade-core Phase 2).
- `KafkadeKeychain`, `KafkadeProtection`, and the optional Face ID lock (#62).
- Sync and the Protected key policy.
- Any change to the Keychain service, bundle identifier or file locations.
- Import or carry-over of backups or libraries in formats ADR 0017 drops.

## Decisions

All three were settled by the maintainer's rule of 2026-12-27: "remember there is no real world
data, so accept the new standard, pattern and format over any preservation of what was previously
implemented. Always favor the implementation in kafkade-core over any implementation in rook for
the aspects cover there."

### D1: Schema migrations through kafkade-store's runner

The design records a maintainer decision of 2026-12-26 that every app migrates through
kafkade-store's runner, which marks a database with its migration set and refuses an unmarked one
that already has tables. rook's libraries carry only rook's own `user_version`.

- **Options**:
  - A: Adopt the runner now, with one initial step that creates today's schema. Remove rook's own
    migrations. A library from an earlier build is refused, left unchanged, with a message to
    restore a backup.
  - B: Adopt the runner, and mark an existing library as rook's on first open, migrating earlier
    schemas through rook's code first.
  - C: Keep rook's own migrations, and adopt the runner later.
- **Choice**: A. The shared runner replaces rook's migrations, and nothing is kept for libraries
  that don't exist. B would add the special case kafkade-core removed (its spec 006); C would keep
  rook's implementation over the shared one.
- **Status**: Decided 2026-12-27 by the maintainer's rule above

### D2: Journal repair on opening

- **Options**:
  - A: Allow repair when the key check matches the key, and say a repair happened; otherwise refuse
    and change nothing.
  - B: Always refuse, and ask the person to restore.
- **Choice**: A, as kafkade-store and the format define it (L12 to L14), and as the design asks:
  "say so instead of repairing silently". rook writes a set at a time during a workout, so a crash
  with a journal is ordinary, and refusing would lock the lifter out of a healthy library.
- **Status**: Decided 2026-12-27 by the maintainer's rule above

### D3: Restore follows the format's restoring rules now

ADR 0017 replaces ADR 0001's in-place restore of an open library and its reuse of an existing key
with the format's rule: every restore goes into a new library beside the current one, with new keys.

- **Options**:
  - A: Keep today's restore modes and key reuse until Phase 2.
  - B: Follow the format now: every restore creates a new library with a new device key beside the
    current one, and in-place restore and key reuse are removed.
- **Choice**: B. The format specifies it, and keeping rook's earlier behavior would preserve an
  implementation the shared design replaced. The backup file itself stays rook's until Phase 2.
- **Status**: Decided 2026-12-27 by the maintainer's rule above

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Spec | Accepted by the maintainer: "accept spec" |
