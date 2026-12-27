# ADR 0017: Adopt the shared kafkade vault format

Status: Accepted. Date: 2026-12-26.

Amends: ADR 0001 (restore keys and the in-place path), ADR 0006 (what the
backup contains), ADR 0011 (sync format).

## Context

[kafkade-core](https://github.com/kafkade/kafkade-core) holds the privacy
design that every kafkade app shares: the
[design](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md) and
the [vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md),
approved by the maintainer on 2026-12-25. Its roadmap lists the
[accepted decisions it reopens](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md#accepted-decisions-this-reopens).
For rook the change is small: Apple's crypto instead of OpenSSL, and an
optional Face ID lock. The format's
[changes for each app](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#what-changes-in-each-app)
keep rook's age backups with limits and its restore beside the current
library, and change the archive layout and the work factor.

rook already encrypts its database with SQLCipher and a random device-only
Keychain key, and makes age passphrase backups. kafkade-core's planned
`kafkade-backup` is to start from rook's backup code.

Of the shared code, only `kafkade-store`'s migration runner is built
(`v0.1.0`). Everything below is a decision, not shipped behaviour. rook's
current storage and backups are described in `SECURITY.md`.

No real rook library or backup exists, so nothing needs a migration or an
import path.

## Decision

rook adopts the shared vault format with the **Standard** key policy
([two key policies](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md#two-key-policies)).
The format lives in kafkade-core. rook links to it and doesn't copy it.
rook adds no options beyond what the format defines.

### Kept

- **Encryption at rest is always on.** There is no setting to turn it off,
  and no failure falls back to plaintext
  ([encryption is always on](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md#encryption-is-always-on)).
- **A random database key on this device only**: 32 bytes in the Keychain,
  never in a backup
  ([keys](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#keys)).
- **Backups are age files with a passphrase** of at least 12 characters, with
  limits on size and work, so a hostile file can't exhaust the phone.
- **Restore goes beside the current library**, which stays untouched until the
  person confirms and rook switches in one step (ADR 0001).
- **An unencrypted export is a separate choice** (ADR 0006), made only by the
  person, after a warning, and never with keys.
- rook's data, archive contents, merge rules and screens stay in rook.

### Changed

- **SQLCipher uses Apple's CommonCrypto instead of OpenSSL** on Apple
  platforms. The shared
  [safe opening](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md#safe-opening)
  refuses a library that isn't using the expected crypto provider.
- **Opening follows the shared safe-opening rules.** Opening never creates. A
  small key check beside the database helps tell a wrong key from a damaged
  file. It is a hint, and no result of it creates, resets or replaces a
  library
  ([local library](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)).
- **The backup file becomes the shared one**
  ([backup file](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#backup-file)):
  - Inside the age file is the shared restricted tar archive, with a manifest
    first. rook's JSON archive becomes a file listed in it.
  - When saving, rook sets the scrypt work factor to the fixed value the
    format names. It stops letting the age library choose.
  - When reading, rook refuses a higher work factor before doing any work
    (refusal A1), as the format says. It keeps no exception for backups made
    before.
  - Every restore follows the shared
    [restoring](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#restoring)
    rules: into a new library beside the current one, with new keys. This
    replaces ADR 0001's in-place restore of an open store and its reuse of an
    existing key for a new generation.
- **Backups in today's `.rook.age` layout are dropped.** rook won't read them
  once it adopts the shared file, whatever archive version they hold. There is
  no import or compatibility path, because no real backups exist.
- **An optional Face ID, Touch ID or passcode lock** is planned as a setting
  ([#62](https://github.com/kafkade/rook/issues/62)). The design leaves
  asking for Face ID to each app. Its default and timing are decided in #62.

### Sync

rook has no sync before 3.0. When it comes
([#91](https://github.com/kafkade/rook/issues/91)), it uses the shared format,
including its recovery code and device QR code, in its own plan after
kafkade-core's
[Phase 3](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md#phase-3-sync).
ADR 0011's principles still apply.

### When it lands

rook adopts the shared code in kafkade-core's phases:

- **Storage and keys** in
  [Phase 1](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md#phase-1-storage-and-keys),
  where rook is one of three pilot apps. This includes CommonCrypto and safe
  opening.
- **Backups** in
  [Phase 2](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md#phase-2-backups-and-deletion),
  which removes rook's own backup code.

Alpha requirements N-02 (encrypted storage) and R-04 (backup and restore) now
depend on those phases (`docs/release-alpha.md`). Nothing waits for
kafkade-core's Phase 4, which fixes the format. Until then, rook holds only
data you can afford to lose. Each adoption step that changes a saved format
gets its own spec.

## Consequences

- Positive: rook gets storage, keys and backups shared with six other apps,
  instead of building and reviewing its own. A backup still opens with ordinary
  `age` and `tar` tools.
- Positive: on Apple platforms the app no longer bundles OpenSSL.
- Negative: backups made by earlier rook builds won't restore. That is
  acceptable only because no real data exists.
- Negative: Alpha storage and backup work waits for kafkade-core's Phases 1
  and 2.
- Neutral: the 1.0 macOS app (ADR 0013) opens the shared backup file instead of
  today's layout.
- Neutral: rook was relicensed to AGPL-3.0-only on 2026-12-26, as
  kafkade-core's roadmap planned. That is not part of this decision.
- A change to any of this is a change to the shared format, made in
  kafkade-core with the maintainer's approval.

## Alternatives considered

Keeping rook's own storage opening and backup layout: no waiting on shared
code, but a format that only rook reads, and a work factor chosen by the
library, which a fast Mac could set higher than an iPhone can open.

## Approval

| Date | Decision |
| --- | --- |
| 2026-12-26 | Approved by the maintainer: "I approve the decisions the shared design overturns for brega, ldgr and rook" |

## References

- kafkade-core: [design](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md),
  [vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md),
  [roadmap](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md)
- ADR 0001, ADR 0006, ADR 0011, ADR 0013
- Issues: [#62](https://github.com/kafkade/rook/issues/62),
  [#91](https://github.com/kafkade/rook/issues/91)
