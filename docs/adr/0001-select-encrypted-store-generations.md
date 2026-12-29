# ADR 0001: Select encrypted store generations during recovery

Status: Accepted. Date: 2026-10-11.

Amended 2026-12-26 by [ADR 0017](0017-adopt-shared-kafkade-vault-format.md),
and built on 2026-12-27 by [spec 008](../../specs/008-kafkade-core-store/spec.md)
(decision D3): every restore goes into a new library beside the current one,
with a new key. That supersedes this ADR's in-place transactional restore of an
open readable store and its reuse of an existing key for a new generation. The
store generations, selector, operation record and receipt below still describe
the code; each generation now also has a key check beside its database.

Since [spec 009](../../specs/009-kafkade-core-v021/spec.md) (2026-12-28), a
generation is a library named by its 16-byte library id: every library,
including the first, lives in `stores/<library_id>/`, and its key is the
Keychain item `database.<library_id>` kept through kafkade-core's
`KafkadeKeychain`. There is no root ("legacy") library and no generation-specific
Keychain account; a root library from an earlier build is only reported.

## Context

The accepted [restore contract](../../specs/001-interrupted-encrypted-restore/spec.md)
requires deliberate retry, retention of an encrypted original until successful
reopen, and no blank-store fallback. Those requirements are approved; the
mechanism here was explicitly approved on 2026-10-11.

Today closed-engine recovery prepares a temporary database, saves or updates
the canonical Keychain key, replaces the canonical file, and reopens.
Keychain and filesystem changes are not one transaction. A process can die
between them. Replacing only a database file also requires care with its
rollback journal and other sidecars.

A readable restored database alone does not identify which restore committed:
an interrupted transaction can leave a perfectly readable original. An
operation record outside the database cannot independently prove commit.

## Decision

For closed-engine recovery, create a new encrypted **store generation** in a
separate protected directory and leave the original database, sidecars, and
key untouched. Once prepared and validated, activate the new database/key
pair by atomically replacing a small protected store selector.

The selector contains only a format version and constrained references to a
local generation and Keychain account. It contains no key, passphrase, workout
content, or external backup path. Missing selectors resolve to the existing
legacy location only when there is no conflicting recovery state. Unknown,
malformed, or dangling selectors fail closed.

Reuse an accessible valid-length device key without modifying its Keychain
item. When that key is missing or invalid, save the newly generated key under
a generation-specific account after backup validation. Do not update/delete
the original account before verification. An unavailable Keychain is neither
missing nor invalid. Keep the existing accessibility class.

Maintain one bounded, versioned write-ahead operation record for both restore
paths. It records a random operation ID, mode, original/target references, and
phase; phases describe intent, not proof. Persist it before candidate creation
or transactional replacement. Inspect it before any first-use initialization.

Add a local encrypted restore receipt through a transactional database schema
1-to-2 migration. The last restore operation UUID is committed in the same
transaction as replacement records. A candidate carries the same receipt.
The version 1 portable archive stays unchanged; receipts are not exported.

Retain normal in-place transactional restore for an open readable store.
Reopen the selected store without create-if-missing behavior and check its
receipt and validated snapshot before reporting success or releasing an
original. A closed-path receipt proves preparation; **selector activation plus
the selected database's receipt and readable records** proves completion.

Relaunch may open the already selected usable store. It must not activate an
unselected candidate, revert the selector to a retained original, or complete
a destructive retry without renewed confirmation. Retain evidence when state
is ambiguous.

## Alternatives considered

| Alternative | Benefit | Reason not preferred |
| --- | --- | --- |
| Canonical file replacement plus an operation marker | Smaller layout change | Still coordinates key overwrite, original retention, and multiple sidecars across interruption points |
| Copy original, change canonical key, replace main file | Familiar rollback approach | Additional copying and compensating key/file actions; a copy alone does not preserve a coherent live journal |
| Automatic resume from the candidate | Avoids repeated decryption | Conflicts with approved deliberate retry unless consent and resume policy are changed |
| Generation selection for every restore | One filesystem protocol | Unnecessary extra storage/layout work for a transaction that already replaces records atomically |
| Operation marker without an encrypted receipt | No schema migration | Cannot distinguish committed B from readable A after a crash between commit and marker update |

## Consequences

The selector is the only new cross-file commit point; activation does not
require a simultaneous Keychain write. Separate generation paths prevent old
sidecars from being paired with the new database. Original retention needs no
database copy, though both generations temporarily consume disk space.

This introduces persistent local selector metadata, a small database migration,
generation-account cleanup, and dual legacy/generation opening. It is more
structural change than adding a marker to the existing code. It is limited to
recovery, not a general snapshot/versioning framework.

Selector replacement must use a verified same-volume atomic rename protocol
with explicit file/directory synchronization and surfaced errors, not assume
that a Foundation write helper establishes durability. Filesystem and device
behavior require implementation evidence; this ADR does not establish
arbitrary power-loss guarantees.

Retained files do not recreate missing keys. Cleanup deletes only an obsolete
file set and unreferenced Keychain account after readable verification.
Malformed metadata never authorizes deletion. Cleanup failure is a maintenance
warning, not failure of an already verified restore.

An explicit retry preserves the pending recovery's original while retiring
unverified intermediate targets only after selector activation. Corrupt
metadata must not permanently prevent a newly confirmed valid-backup restore:
preserve unknown artifacts without using their contents as cleanup authority.

Old binaries cannot safely understand the new selector/schema. Downgrade after
using this design is unsupported; preserve portable backups. A missing selector
with generation artifacts must not expose the legacy store as if recovery
never happened.

## Approval and evidence gates

The maintainer approved selector-based generation recovery, the local schema
migration/receipt, generation-specific Keychain accounts, and the invalid-key
verification clarification in the technical plan on 2026-10-11, and separately
authorized implementation.

The implementation must demonstrate atomic selector replacement, existing-only
opening, receipt consistency, protection/backup exclusion, migration
preservation, and error/termination behavior before claiming the contract is
satisfied. Acceptance is not verification evidence.
