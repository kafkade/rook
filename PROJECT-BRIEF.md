# rook: decisions and current state

Updated 2026-12-10. This is the public-ready decision summary, not a security
audit or a release claim. The full earlier naming/conversation record is
preserved locally in ignored `PROJECT-HISTORY.local.md`.

## Product

rook is the approved working name: we remain eternal rookies, always learning.
Do not reopen naming unless requested. App Store reservation and legal
clearance remain unverified.

The user accepted the prototype as a first cut for code, Rust/Swift bindings,
and design language. It targets iPhone first and works offline without an
account, server, telemetry, or sync prerequisite.

Current slice: manually defined routines, in an order the lifter chooses and
optional folders, with duplication; kg/lb set/repetition logging; rest
deadlines; resumable active workouts; immutable historical snapshots; basic
separate Progress; encrypted backup and confirmed replacement restore; the
lowercase rook brand and app icons; an exercise catalog that gives each
movement one identity across routines and history; and a bundled starter
library of 166 exercises with a searchable, filterable picker.
The first run is empty, with an optional structure-only example routine.

Route markers is the approved native direction: adaptive navy/slate and brand blue,
system SF/Dynamic Type, completion markers, and native controls. Inline workout
comparison charts are deferred, not the separate basic Progress view.

On 2026-12-03 the maintainer accepted a staged roadmap
([ADR 0003](docs/adr/0003-release-stages-and-roadmap.md), `docs/roadmap.md`):
Alpha (personal daily driver), Beta, 1.0, 2.0 Endurance, and 3.0 Everywhere,
tracked as GitHub milestones. A bundled starter exercise library moves into
Alpha, superseding the earlier following-release placement. Apple Health
follows in Beta. Apple Watch, runs/races, sync, and web are planned in later
stages, not implemented scope. On 2026-12-04 the maintainer added a native
macOS review and planning app to 1.0 (ADR 0013). It opens encrypted backups in
memory only until end-to-end sync, and an unsigned scaffold target builds in
CI. The same day the maintainer approved the privacy promise in `PRODUCT.md`
as prominent product copy. ADRs 0004–0011 record the accepted model and
privacy decisions for those stages.

On 2026-12-04 the maintainer approved these exercise-catalog choices (#16,
ADR 0004):

- Until an exercise picker exists, a typed name links to the first active
  exercise with the same case- and whitespace-insensitive name, or creates a
  user exercise. Editing a routine entry's name relinks it and never renames
  the exercise.
- Equipment: barbell, dumbbell, kettlebell, machine, cable, smith machine,
  bodyweight, band, other. Muscle groups: chest, upper back, lats, lower back,
  traps, front/side/rear delts, biceps, triceps, forearms, abs, obliques,
  glutes, quads, hamstrings, adductors, abductors, calves, neck.
- Measure types follow ADR 0005 (#20).
- Progress series key on exercise ID across routines.
- Migration never merges equal names automatically; merging is an explicit
  user action (#18).

On 2026-12-05 the maintainer approved these starter-library choices (#17):

- Store schema 4 and archive version 3 mark records that may reference bundled
  `rook:` IDs, so older binaries refuse them as newer.
- Typed names link by exact normalized name only, preferring user exercises
  over bundled ones; aliases serve picker search and later import.
- Bodyweight-rep movements ship as weight × reps (weight is added load) until
  #20 moves them to bodyweight reps; timed and distance movements ship with
  #20.
- The picker lives in the routine editor; there is no separate library screen.

On 2026-12-05 the maintainer approved these exercise-management choices (#18):

- A user exercise merges into another user exercise or a library exercise;
  library entries are never a merge source and stay read-only.
- Merged exercises are removed; undo is restoring a backup made beforehand,
  which the merge screen recommends.
- Archiving is allowed while routines use the exercise; it is hidden from
  choosing and restorable. History is never deleted.
- Creating, renaming, or restoring to an active user exercise's name is
  rejected with merge guidance; library-name collisions are allowed.
- Management lives in the picker (create, edit, archive, merge) and in
  Settings › Exercises, a native list tidied in Edit mode with Archive and
  Merge in the bottom toolbar (chosen from three design proposals).

On 2026-12-05 the maintainer approved these set-model choices (#19):

- The set number opens a native menu for set type, effort, and note; working
  sets keep their number and other kinds show W, D, or F.
- Settings › Effort is Off by default, with RPE or RIR; each recorded value
  keeps its scale.
- Warm-ups are excluded from volume, Progress records, and usage counts but
  still count as completed sets for finishing a workout.
- A new workout repeats each set's kind from the last session; Add set copies
  the previous set's kind. Effort and notes are never copied.
- Notes are limited to 500 (set), 1,000 (exercise), and 2,000 (workout)
  characters, enforced in Rust.

On 2026-12-06 the maintainer approved these measure-type choices (#20):

- Each set stores its entered distance unit (m, km, mi, yd) and weight unit,
  and reads back as entered.
- Library bodyweight movements become bodyweight reps (added or assisted
  load), floor core moves become reps only, and 12 timed and distance
  entries are added.
- User exercises may change measure; this resets their routine targets and
  never rewrites history.
- Duration and distance sets accept optional added load.
- Progress charts the natural metric for each measure. Since spec 006
  (accepted 2026-12-24), weight × reps charts estimated 1RM, heaviest weight,
  best set volume, and session volume; its total reps chart is dropped.
- The tailored set rows follow the approved sketch, with a smaller completion
  mark inside the unchanged 44 pt target.

## Architecture and privacy decisions

- SwiftUI/Charts and Apple APIs for presentation, Keychain, notifications,
  accessibility, and platform lifecycle.
- Platform-independent Rust rules/models, SQLCipher persistence, and portable
  age operations behind narrow typed UniFFI bindings.
- Synchronous Rust methods called off the main actor by a serial Swift actor.
- Random 32-byte Keychain database key requiring an unlocked device, with
  device-only accessibility and complete file protection.
- SQLCipher, no plaintext fallback, no automatic key replacement or unreadable
  database reset, and transactional/versioned data operations.
- Portable age passphrase backups do not contain the device key. Confirm before
  replacing data; no passphrase reset or provider-assisted recovery.
- Exclude the working store from ordinary iCloud Backup. Portable backups and
  their passphrases are the cross-device recovery path.

On 2026-12-26 the maintainer approved the decisions kafkade-core's shared
vault format changes for rook
([ADR 0017](docs/adr/0017-adopt-shared-kafkade-vault-format.md)), with the
Standard key policy. Built in spec 008 (kafkade-core Phase 1, with rook as a
pilot): SQLCipher uses Apple's CommonCrypto instead of OpenSSL and the library
opens by the shared safe-opening rules, with kafkade-core's key, key check and
migration runner. Not yet built: backups become the shared age backup file with a tar
archive and a fixed scrypt work factor, still restored beside the current
library (Phase 2); today's backup layout is dropped, not imported; an optional
Face ID, Touch ID, or passcode lock is planned (#62); and 3.0 sync uses the
shared format. Until kafkade-core's Phase 4, use only data you can afford to
lose. rook was relicensed to AGPL-3.0-only on 2026-12-26 (see License and DevOps).

See `SECURITY.md` for actual format, resource limits, and recovery boundaries.
Local encryption is not authentication, transport encryption, or an automatic
future end-to-end sync guarantee.

## License and DevOps

On 2026-12-26 the maintainer ordered rook relicensed from MIT to AGPL-3.0-only,
following kafkade-core's licensing decision of 2026-12-25; `LICENSE` holds the
AGPL text and `TRADEMARKS.md` the names policy. Source published before the
change stays available under MIT. Outside code isn't accepted until kafkade has a
rule for it. Request a link to the original project as a courtesy, not a binding
restriction. Dependencies retain their licenses, including UniFFI's MPL-covered
files; `THIRD_PARTY.md` lists content that came from elsewhere.

The staged plan in `DEVOPS-PLAN.md` is approved. The working directory has been
moved to `rook`. Local documentation, validation, workflows, and infrastructure
preparation are authorized; Git writes and remote operations remain gated
maintainer actions.

Public `kafkade/rook` now exists as a personal-account repository. The maintainer
created it, pushed initial commit `0c6edbe`, and imported/applied its settings
through the private `github-infra/repos/rook` root.

Sole-maintainer merge policy: PRs, passing CI, squash merges, zero required
outside approvals, and emergency admin bypass. Required code PR checks include
Rust, generated bindings, Swift transport, native UI tests, and unsigned device
compilation; only explicitly classified documentation-only PRs may skip Apple.
PR/default-branch protection and the SHA-pinned Actions allowlist are active.
Main, documentation-only PR #1, and code PR #2 all passed. The maintainer
reviewed and applied the scoped required-check update; `CI Pass` is now
required on `main` with strict up-to-date checks, verified through the ruleset
and effective branch rules. PR #3's intentionally invalid title failed hygiene
and the required aggregate, producing `BLOCKED` merge readiness. Correcting
only its title passed a fresh run on the same commit and restored `CLEAN`;
no bypass or failing merge was attempted. Admin bypass is emergency-only.

Rust 1.91 minimum / 1.96.0 normal toolchain was explicitly approved after the
original 1.88 declaration failed against the existing lockfile. The normal pin
moved to 1.100.1 on 2026-12-05 to fix macOS 27 proc-macro loading (#107). CI uses a
stable Xcode 26.6 / iOS 26.5 ARM baseline, now verified in the initial hosted
main run. Private reporting, read-only workflow defaults, all-external fork
approval, secret scanning, and push protection are verified enabled.
Git writes and remote applies were performed by the maintainer, not the agent.
No signing secret, release workflow, or signed app distribution was added.

## Verification and open boundaries

The prototype's Rust tests, typed Swift transport test, native UI suite, and
simulator/unsigned-device targets have passed locally. Native test fixtures
are isolated from the normal store; this is not verification on physical
hardware. A keyboard-edit invalid-frame warning remains documented.
Local DevOps preparation also passed source-only regeneration and native
validation, nineteen gate/tooling policy tests, workflow/shell/documentation
lint, dependency policy, and scoped IaC validation. The
[initial hosted CI run](https://github.com/kafkade/rook/actions/runs/38073209917)
passed all seven jobs, including the Swift transport test, five native UI tests
without skips, unsigned device compilation, and `CI Pass`. The scoped bootstrap
apply and required-check enforcement are verified. Code PR #2 also passed all
seven jobs in run `38108441675` and merged as `17b6768`; host deployment metadata
matched macOS 14 without the previous linker warning. Twenty-three local
policy tests cover the aggregate, classification, native results, and host
deployment checks. Failure run `38152143962` and recovery run `38152230683`
provide hosted prerequisite-enforcement evidence. The infrastructure source
and proof are merged in private `github-infra/main` at `0279313`. A final
saved scoped plan reports no resource changes; unrelated infrastructure edits
were preserved. Subsequent changes follow the verified checked-PR path.

No independent security audit, physical-device/VoiceOver verification,
production signing, app-store delivery, biometric lock (planned as an
optional setting, ADR 0017), or future sync recovery design is complete. Binary redistribution also needs complete
third-party notices; source compatibility checks do not replace that work.

## References and continuation

The user accepted the first bounded spec-driven feature contract on 2026-10-11:
[`Interrupted encrypted restore`](specs/001-interrupted-encrypted-restore/spec.md).
Approved contract decisions: deliberate retry rather than automatic replacement
after interruption, and retention of an encrypted original during closed-engine
replacement until the recovered store reopens with a readable snapshot.
This is specification work, not implementation authorization or a new recovery
guarantee. A technical plan and proposed ADR are the next separate design gate.

The user authorized drafting that design gate on 2026-10-11. The
[technical plan](specs/001-interrupted-encrypted-restore/plan.md),
[ADR 0001](docs/adr/0001-select-encrypted-store-generations.md), and
[ADR 0002](docs/adr/0002-isolate-restore-lifecycle-and-outcomes.md) were approved
on 2026-10-11, along with the revised invalid-key verification approach.
Selector-based store generations, an encrypted schema-2 restore receipt, and
epoch/typed-outcome coordination are accepted design decisions. The maintainer
separately authorized the bounded implementation; verification remains required
before describing the new recovery guarantees as product behavior.

The recovery implementation is merged: encrypted restore receipts, protected
generation selection, existing-only opening, deliberate retry/retention, and
epoch/typed-outcome coordination are wired end to end and run in the required
native CI suite. The plan and `docs/ci.md` record the original evidence.
Physical-device recovery/locking and independent security verification remain
open; T5's maintainer hardware gate is not closed.

On 2026-10-31 the maintainer approved a device-readiness sequence, tracked in
[`docs/device-readiness.md`](docs/device-readiness.md): synthetic-only T5
physical verification with a temporary Personal Team, then Kafkade
organization enrollment, then a permanent bundle-identifier decision, then
daily use with Kafkade signing and regular encrypted backups. One iPhone is
available, so second-device restore remains blocked. On 2026-12-04 the
maintainer chose the permanent bundle identifier `com.kafkade.rook` and the
Keychain service `com.kafkade.rook.database.v1` (ADR 0012); Personal Team
builds keep `dev.rook.prototype`. Kafkade's organization enrollment is in
review.

On 2026-12-10 the maintainer approved adopting Spec Kit for spec-driven
development across kafkade apps, with rook as the pilot. A shared kafkade
preset in `kafkade/agentkit` customizes Spec Kit's templates. `AGENTS.md`
remains the single source of principles, and the Spec Kit constitution points
to it. Work uses the lightest safe layer: release requirement IDs, an issue,
a Spec Kit feature spec for risky or multi-PR work, and ADRs. The
maintainer approves each phase. The maintainer accepted the Alpha release
contract in `docs/release-alpha.md`, which restates approved Alpha scope with
requirement IDs, and the Spec Kit constitution on 2026-12-10. PR checks now
run only the code jobs each change can affect (`docs/ci.md`), and
`CLAUDE.md` imports `AGENTS.md` for Claude Code.

The pre-Spec Kit restore contract now lives in
`specs/001-interrupted-encrypted-restore/`.

On 2026-12-11 the maintainer accepted spec 002 (edit and delete completed
workouts, #26), its plan, and
[ADR 0015](docs/adr/0015-edit-completed-workouts-by-validated-replacement.md):
completed workouts become correctable only through an explicit, validated
edit with an "Edited" date; delete stays confirmation-only. It merged in #129
on 2026-12-13 after hosted CI passed, and is Implemented: the maintainer
accepted automated SC-001 evidence (5 taps, 7.6 s app time) instead of manual
timing.

[Toku](https://github.com/kafkade/toku) is architecture/workflow inspiration,
not a build dependency. Its plaintext local-store policy is not rook's policy.
Strong/Hevy are functional references, not sources of assets or code.
GitHub settings use the existing `github-infra` per-repo OpenTofu pattern;
do not make public app builds depend on that private sibling checkout.

Read `AGENTS.md`, this summary, `README.md`, and `docs/ci.md` before changes.
Follow the next incomplete manual gate in `DEVOPS-PLAN.md`, preserve unrelated
work, and do not stage, commit, push, provision, apply, or publish incidentally.
