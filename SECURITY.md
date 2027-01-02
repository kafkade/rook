# Prototype privacy and recovery

rook currently has no account, server, sync, analytics, or remote recovery
service. Local database encryption and portable backup encryption are separate
protections. This is not an independently audited implementation or a blanket
"zero knowledge" guarantee.

This document describes current behaviour.
[ADR 0017](docs/adr/0017-adopt-shared-kafkade-vault-format.md) moves rook to
kafkade-core's shared vault format. Storage and keys use it now
([spec 008](specs/008-kafkade-core-store/spec.md)), and so do the Keychain,
folder protection and app-switcher cover
([spec 009](specs/009-kafkade-core-v021/spec.md)), on release `v0.4.1`
([specs 013](specs/013-kafkade-core-v040/spec.md) and [016](specs/016-kafkade-core-v041/spec.md)). Planned, not built: backups
will use the shared backup file with a fixed scrypt work factor, and backups in
the format below won't restore after that change. An optional Face ID, Touch
ID, or passcode lock is also planned.

## Local storage

rook creates and opens its library only through kafkade-core's shared
`kafkade-store` (release `v0.4.1`), with bundled SQLCipher on Apple's
CommonCrypto; no OpenSSL ships in the app. Creating and opening are separate,
and opening never creates. Both refuse, before touching any file, unless the
database code is SQLCipher 4.21.0 or later using CommonCrypto and keeps SQLite's
temporary storage in memory, which SQLCipher doesn't encrypt. kafkade-store sets
that on every library connection, and rook never changes it. Opening checks
read-only first, gives SQLCipher the 32-byte raw key through its key call, and
compares a small key check kept beside the database (`rook.sqlite.kchk`), which
helps tell a wrong key from a damaged file. Opening first inspects the library
without changing any file and refuses a library rook won't accept (another
version, another app, or one with no rook schema at all) before anything is
touched. Every refusal leaves the database,
its journal, its key check and the Keychain as they were, and rook shows the
likely cause and points to restoring a backup. It never falls back to
plaintext SQLite, a new key, or a new library. A journal left by an interrupted
save is repaired only when the key check matches the key, and rook says so.
Because inspecting can't read a library behind such a journal, rook checks the
library again from what opening read after undoing the save, and refuses
another version's, another app's or an unfinished library in that same open;
only the undone save has changed it. A
missing or mismatched key check is rewritten after the library opens; a newer
one is left alone. A full device, a library that can't be written to and a
damaged file are told apart by kafkade-store's failure categories, and a full
device has its own message.

Every library lives in its own folder, `Rook/stores/<library_id>/rook.sqlite`,
named by a random 16-byte library id from kafkade-core's `kafkade-crypt`, and
the protected `active-store.json` selector names the one in use. First launch
makes the library's folder, saves its key, then creates the library, then
writes the selector. kafkade-store builds a new library under a temporary name
and puts it in place only once rook's schema is in it, so a blank library is
never mistaken for one that lost its data. If a first launch stops before the
selector is written, the next launch finishes it, following kafkade-core's
rule: only when nothing is selected, no restore is in progress, and storage
holds exactly one library folder and nothing else. It reuses that folder's saved
key to create the library only when none of the library's files is there, and
otherwise opens what is there with that key; it makes a new key only for a
folder with neither a key nor any library file. Anything else is refused and
kept, and a selected library that has gone missing is reported, never
recreated. Library files and kafkade-store's temporary leftovers are told apart
only by kafkade-store's own names. rook's storage work runs one call at a time
on a single actor. Every open, create and restore also takes kafkade-store's
lease on the library: exclusively while rook inspects, creates, repairs and
migrates it, then shared for as long as it is open, so two processes never
decide about one library at once. The lease is a system lock on an empty file
beside the library (`rook.sqlite.lease`), released when the library closes or
the process ends; it holds no key or content and is never backed up. A library
held past three seconds is reported busy, and nothing is changed. A library
rook no longer uses (one a restore replaced or a discarded candidate) is removed
only by kafkade-store, under its lease held exclusively: the database first, then
its journal files, the key check and the leftovers, and the lease's file last,
then the folder if nothing else is in it. Any other file stays, with its folder,
and rook says so once; a removal that stops leaves nothing that opens, and the
next launch finishes it. Its key is removed only after its files are. rook never
removes the selected or open library, and deletes none of these files itself
([spec 016](specs/016-kafkade-core-v041/spec.md)). A library
left at the root of `Rook/` by an earlier test build is never opened, moved or
replaced: rook asks for a backup restore instead.

The schema is applied by kafkade-store's migration runner as rook's migration
set (step 1 creates the schema, step 2 adds the list of imports, step 3 changes no
structure but marks libraries that may hold a Hevy import), which marks the
database as rook's. Libraries made before this,
which the runner didn't mark, are refused and left unchanged: restore a backup
to bring their data back. The database stores versioned model JSON, user
exercises, the order and folders of routines, and a local restore-operation
receipt inside encrypted pages; these are not separate plaintext workout JSON
files. The bundled starter exercise library is compiled into the app and is
never written to the database or backups; records reference its entries by
stable `rook:` IDs.
Portable archives are version 13; version 1–12 backups still restore and are
converted on import, taking units from the backup's own settings, the standard
plates, and that starting order. A version 5 or 6
archive with a loaded set but no entered unit is rejected rather than guessed.

Values are stored canonically (kilograms, metres, seconds) alongside the
entered unit. New input is limited to two decimal places and displays round to
two, so a value reads back exactly as entered.

Routine and folder names are kept only in the encrypted database and backups.
The app remembers which routine folders are collapsed in `UserDefaults`, as
random folder identifiers and a marker for "No folder", never names; this
preference isn't encrypted by rook or included in backups.

Backup reminders keep a small device record in `UserDefaults` (key
`backupReminders`): the library's random identifier, when this phone last
saved a backup or restored one and which, the reminder cadence, when reminders
were turned on, and whether the one-time suggestion was shown. It holds no
training data, names, counts, or paths, isn't encrypted by rook, and isn't
included in backups; a restore starts a new library, so the record follows the
library identifier. Reminder notifications are scheduled locally with fixed
text ("Time for a backup") and carry no workout content; the count of workouts
since the last backup is read from the encrypted database only while rook is
open and unlocked. Nothing is sent off the device.

Set, exercise, and workout notes are workout content. rook never logs them;
they are stored only inside the encrypted database and leave the device only
in encrypted backups or exports you make. Rust limits them to 500, 1,000, and
2,000 characters.

The device key comes from kafkade-core's `kafkade-crypt`, which reads the
system's random source. The iOS app keeps it only through kafkade-core's
`KafkadeKeychain`: one item per library, named `database.<library_id>`, in
rook's service and its own Keychain access group, device-only and readable
while unlocked (`kSecAttrAccessibleWhenUnlockedThisDeviceOnly`). An existing
item is never replaced, and a locked device is reported as "unavailable",
never as a missing key. Normal use does not require a master password.
Existing data with a missing, invalid, or incorrect key must fail visibly
rather than be automatically reset.

The Application Support `Rook` folder, and everything in it, gets complete
file protection and is excluded from ordinary iCloud Backup through
kafkade-core's `KafkadeProtection`, after creating or opening any library;
rook reads both back and refuses to continue if they didn't apply, or if its
storage couldn't be read back at all. SQLCipher uses a delete rollback journal,
full synchronization, and in-memory temporary storage (kafkade-store's). Keychain accessibility
and app file protection deliberately require the device to be unlocked.
Rest deadlines survive suspension; optional local notifications and the rest
Live Activity do not need a background database read. Both are visible on the
Lock Screen: by default they show only "Rest", the countdown, and its end
time. The exercise name appears only with "Show exercise on Lock Screen"
(ADR 0008). The Live Activity is on by default and can be turned off; its
widget extension has no access to the database, Keychain, or an App Group.
rook ends it at Finish and Discard and reconciles on every activation, but an
activity whose rest expired while rook was suspended stays on the Lock Screen
as "Rest finished" until rook runs again or iOS removes it.

The app covers its whole scene when inactive, sheets, alerts and dialogs
included, with kafkade-core's `coverScenesWhenInactive`: one window above
everything rook shows, so the app switcher shows rook's cover instead of your
workouts. The share sheet and the file picker are drawn by the system; rook's
content behind them is covered. Database access
closes in the background after attempting to save pending edits outside a
restore. A restore barrier prevents superseded edits from being flushed into
replacement records. Invalid
partial input cannot be treated as successfully saved.

## Portable backup format

Files use the `.rook.age` extension. They are binary **age passphrase-encrypted
files**, using the maintained `age` crate's scrypt passphrase support and
authenticated encryption, not a custom encryption protocol.

The decrypted UTF-8 JSON document has these top-level fields:

| Field | Contents |
| --- | --- |
| `version` | Integer `13` (versions `1`–`12` are still accepted) |
| `settings` | Units, effort scale, rest-alert, auto-start, Lock Screen rest and detail preferences, and remembered rest per exercise ID |
| `exercises` | User exercises with stable UUIDs, measure type, equipment, muscle groups, and an archived flag |
| `routines` | Routines whose entries reference user exercises or bundled `rook:` library IDs |
| `layout` | Routine folders, with their names, and the order of routines in each folder and in none |
| `workouts` | Active and completed workout snapshots, sets (with kind, optional effort, and notes), workout and exercise notes, pause intervals, rest start/deadline and trigger set, and timestamps |
| `imports` | Strong and Hevy imports: the app, when each was made and, for every workout it added, the file's start and workout name with a digest of its rows |

The complete record schema is defined by the serde models in
`crates/rook-core/src/lib.rs` and documented, with its version history, in
[docs/archive-format.md](docs/archive-format.md). Times are UTC milliseconds and weights are
canonical kilograms. Unknown fields and unsupported versions are rejected.
Archives are validated for record IDs, duplicates, counts, finite values,
timestamps, exercise references, at most one active workout, and an arrangement
that lists every routine exactly once. The device database key is never
part of the archive. An age-compatible passphrase decryption tool can recover
the JSON, but doing so creates plaintext outside rook's protections.

Merging exercises is the one user action that removes exercise records: the
merged exercises are deleted after their routine entries and logged sets move
to the kept exercise, in one transaction that re-checks the previewed data.
Logged sets keep the names as performed. There is no in-app undo; the app
recommends creating a backup first, and restoring that backup is the recovery
path. Archiving never deletes records.

Export requires at least 12 passphrase characters. Prefer multiple randomly
chosen words, store the passphrase separately from the file, and do not assume
the minimum length makes a predictable phrase strong.

Prototype limits: 64 MiB decrypted archive, 65 MiB encrypted input, and scrypt
restore work factor at most 20. Non-passphrase age files are unsupported.
Limits bound resource use; very large archives or age files using a higher work
factor require a later explicit format/resource-policy change.

## Strong and Hevy imports

**Settings › Your data › Import workouts** ([spec 012](specs/012-strong-csv-import/spec.md),
[spec 014](specs/014-hevy-csv-import/spec.md), [docs/csv-import.md](docs/csv-import.md))
treats the chosen file as untrusted input, whichever app it came from:

- it is read into memory, at most 32 MB and 250,000 rows, and never copied or written
  anywhere by rook; the system file picker grants access to that one file;
- the reader enforces limits on columns and value length, rejects malformed rows one by
  one, and is fuzzed; parsing and validation happen in Rust;
- nothing is written before the lifter confirms the preview; the import is one transaction
  that is refused if the library changed since the preview, and removing an import is one
  transaction too;
- imported workouts are stored in the encrypted database like any other; reasons for
  rejected rows name the line, not its contents, and nothing about an import is logged or
  sent anywhere.

## Unencrypted exports

**Settings › Your data › Export unencrypted copy** writes the JSON archive or a
Strong-compatible CSV ([docs/csv-export.md](docs/csv-export.md)) in plain text
([spec 011](specs/011-open-data-export/spec.md)). Anyone who has the file can read the
workouts in it, so:

- rook warns every time, before any file exists, and writes nothing if you cancel;
- it never exports automatically, on a schedule, or as a default;
- neither file contains the database key, a backup passphrase, or other key material;
- the file is written with complete file protection to a folder in the app's temporary
  directory, handed to the share sheet, and deleted when the share sheet closes;
  leftovers from a crash or termination are deleted at the next launch;
- nothing about an export or its contents is logged or sent anywhere.

Once you save or share the file, it is outside rook's protections. The encrypted backup
remains the way to keep and restore data. These rules follow kafkade-core's design for
unencrypted copies; rook implements them itself until it adopts kafkade-core's shared
backup code (ADR 0017).

## Restore and loss scenarios

Restore **replaces**, not merges, the local routines, settings, and workout
history. The user must confirm replacement. Keep a current backup before
restoring an older one.

Every restore follows the vault format's restoring rules: it decrypts and
validates the archive, then creates a new library under
`stores/<library_id>/` with a new library id and device key, saved as that
library's own Keychain item, leaving
the current library, its key check and its key untouched. Nothing is written
into the open library. Wrong passphrases, tampered ciphertext, invalid
archives, and unconfirmed replacements create no library and leave current
records intact. Unavailable protected storage is not treated as a missing key.

A protected `active-store.json` selector activates the prepared database/key
pair. A bounded `restore-operation.json` records intent; the selected
database's encrypted receipt and readable snapshot establish completion.
These metadata files contain structural references and random UUIDs, not
workout records, content hashes, keys, passphrases, or external backup paths.
They use same-volume atomic rename with explicit file/directory synchronization.
Keychain and filesystem operations are still not one cross-system transaction.

The original is retained until the selected replacement has reopened and its
records are readable. Cleanup errors are surfaced separately from data success.
Corrupt metadata and unknown artifacts are preserved, not interpreted as
deletion authority. Existing-only opening never initializes a missing or empty
selected store. Builds before spec 008 can't open libraries made by later
builds, and older binaries refuse newer archive versions; keep portable
backups.

After interruption, rook opens only the selected usable store; it does not
promote an orphan candidate or switch to a retained original automatically.
If recovery is incomplete, reselect the backup, enter its passphrase, and
confirm replacement again. Success waits for readable verification and an
active, uncovered UI. Rest notification errors do not invalidate restored data;
already delivered notifications and OS delivery races are not transactional.
Retain the portable backup until the recovered journal is open.

A lost device key cannot be recreated. A lost backup passphrase cannot be
reset. Without a readable device store or a decryptable portable backup,
there is no recovery mechanism. Ordinary iCloud device backup is intentionally
not the recovery path for this prototype.

## Boundaries and verification

Encryption protects stored contents, not every possible observation. File
names, sizes, library ids and operation state, export location, and notification
presence can reveal metadata.
A compromised or unlocked device, user screenshots, and memory access are
outside the at-rest guarantee. Rust uses zeroizing buffers where practical;
guaranteed wiping of Swift strings/Data and all runtime copies is not claimed.
The user controls where encrypted backups and unencrypted exports are saved or shared.

Rust and Swift transport tests cover encrypted persistence, wrong keys,
workflow/relaunch, backup restore under a different key, wrong passphrases,
tampering, malformed archives, and rollback-journal confidentiality. Rust tests
cover each case of the vault format's local-library table that rook can reach
(another crypto provider, a missing, empty, plain or damaged database, a wrong
key, a held library, creating over existing files, crash journals with and
without a matching key check, and missing, wrong or newer key checks), each
asserting that no file changed, plus libraries from earlier builds, newer
versions or another app. kafkade-core's four shared checks
(`kafkade-testkit`, in rook-db's tests only) run on rook's library code: after a
journey and a restore, no made-up content, key or passphrase is readable in
any file or message, and first launch, opening, a save and a restore into a
new library, each stopped at every step, leave a whole step and nothing
readable; after a first launch stopped at any step, the next launch finishes
it. A Release build check fails if kafkade-core's test code ships. Native
tests cover the workout loop, valid unfinished edit persistence, empty states,
editor errors, and the recovery protocol. Controlled Rust process termination
and native app termination exercise commit/preparation/key/selector/reopen
boundaries. Native repository tests use real simulator Keychain/file APIs and
synthetic fixtures, with injected errors for unavailable protection, writes,
reopen, cleanup, and notification behavior.

Simulator file-protection metadata is not hardware file-protection evidence.
Compilation is not physical-device lock or lifecycle
verification: those behaviors still need hardware testing, alongside
Keychain-loss recovery, VoiceOver, interruption/power-loss testing, and an
independent security assessment.

Private vulnerability reporting is enabled and was verified on 2026-10-10.
Use [rook's private reporting form](https://github.com/kafkade/rook/security/advisories/new)
to report vulnerabilities; do not open a public issue with exploit details.
Never include personal workout data, keys, or passphrases in a report.

Workflows use read-only tokens and no signing secrets. The repository requires
approval for all external fork contributors and SHA-pinned allowlisted Actions;
secret scanning and push protection were also verified enabled.
Dependency advisory/license checks are not an independent security audit or comprehensive
source-level scan. Test artifacts contain isolated synthetic records only.
See `docs/ci.md` for runner, reporting, and validation boundaries.
