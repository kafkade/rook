# Agent Instructions

## Start Here

Read [PROJECT-BRIEF.md](PROJECT-BRIEF.md) before starting work. It preserves the
product context, approved decisions, open questions, and reference projects.
This file defines how agents should work; the brief records what has been
decided. Keep both consistent when the user approves a change.

This is the single agent-instruction entry point for all coding agents,
including GitHub Copilot and Claude Code. Do not add tool-specific copies of
these instructions such as `.github/copilot-instructions.md`; duplicated
instructions drift. `CLAUDE.md` only imports this file for Claude Code
versions that don't read `AGENTS.md` directly; keep it that way. Generated
Spec Kit command skills in `.claude/skills/` are workflow commands, not
instructions, and are allowed (see Spec-Driven Workflow).

Use the narrowest relevant commands in [docs/ci.md](docs/ci.md).

Do not turn a recommendation into an approved decision. Ask before resolving
choices that materially affect scope, architecture, security, or recovery.

## Current Project State

- Working name: **rook**, approved for now. Its story is that we remain
  eternal rookies: always learning and improving. Do not reopen naming unless
  requested. App Store reservation and legal clearance remain unverified.
- The prototype source is public at `kafkade/rook`. The maintainer performed
  the initial commit/push and scoped infrastructure bootstrap. Commits and
  remote applies remain maintainer-only actions (see Git Policy).
- The encrypted full-loop iPhone slice is implemented. Build instructions and
  recovery boundaries are in `README.md` and `SECURITY.md`.
- Approved visual direction: Route markers. Preserve native controls,
  adaptive navy/slate and brand blue (ADR 0014), SF/Dynamic Type, and completion markers.
  The inline workout chart is deferred; separate basic Progress is implemented.
  Read `DESIGN.md` for the built tokens and `.impeccable/surfaces/active-workout.md`
  for the active-workout contract; sidecar previews are illustrative only.
- Brand (logo, app icon, lockups): `brand/brand-guidelines.md`. Every other file in
  `brand/` is generated in kafkade's private brand repository and copied in; never
  edit, regenerate, or add them here. CI checks them against `brand/SHA256SUMS`.
  Ask the maintainer for any change to the mark.
- Historical name proposals are preserved in ignored local history, not an
  active task. rook is the working name.
- Ease of typing and finding the app on a phone is a primary naming constraint.
  Abstract meaning must not require cryptic spelling. Favor predictable
  letter-only spelling and memorable pronunciation; evaluate suggested names
  against this constraint rather than assuming short names are easy to find.
- The user approved a name-first approach: assess everyday use ("Open X",
  "I logged it in X") before explaining etymology or backstory. A meaningful
  reference must not be used to justify a name the user does not enjoy using.
- Approved stack: **Swift/SwiftUI + Rust core + SQLite**.
- Spec-driven development uses Spec Kit with the kafkade preset (approved
  2026-12-10); see Spec-Driven Workflow. The Alpha release contract
  `docs/release-alpha.md` and the Spec Kit constitution were accepted
  2026-12-10.
- Approved bindings: **UniFFI**, with synchronous Rust methods called off the
  main thread through a serial Swift worker.
- Approved initial privacy direction: **app-level database encryption,
  Keychain-protected keys, and encrypted export/restore**.
- First release: iOS, initially for personal use, with possible App Store
  distribution. No account, server, or cloud sync required.
- Essentials: routines, sets/reps/weight, rest timer, history, progress charts.
- A bundled starter exercise library is Alpha scope (ADR 0004); Apple Health
  follows in Beta. The roadmap and its stages are in `docs/roadmap.md` and
  ADR 0003; ADRs 0003–0011 were accepted on 2026-12-03.
- Apple Watch support is planned; a web interface is a later possibility.
- A native macOS review and planning app is planned for 1.0 (ADR 0013): it
  opens encrypted backups in memory only until E2E sync (3.0). The scaffold
  target `apple/RookMac` exists; never add Mac destinations to the iPhone
  target.
- The privacy promise in `PRODUCT.md` is approved product copy. Do not claim
  end-to-end encryption before sync ships.
- Keep naming broad enough for strength training, future runs, and possible
  race tracking. Do not add those future activities to the initial release
  scope merely because the brand should accommodate them.
- Approved storage: **SQLCipher**, with a random Keychain-protected key
  accessible when unlocked. Portable backups use **age passphrase encryption**.
  On 2026-12-26 the maintainer approved adopting kafkade-core's shared vault
  format (ADR 0017): Apple's CommonCrypto instead of OpenSSL and shared safe
  opening (Phase 1, built in spec 008), and the shared backup file with a fixed
  work factor (Phase 2, not built yet; today's backup layout is dropped, not
  imported).
- The prototype starts empty with an optional example routine, supports kg/lb,
  and requires confirmation before replacing data during restore.
- rook is licensed AGPL-3.0-only with the names policy in `TRADEMARKS.md`
  (ordered by the maintainer on 2026-12-26, following kafkade-core's licensing
  decision); outside code isn't accepted yet, and dependencies must pass
  `deny.toml`. Ask for an original-project link as a courtesy,
  not a binding extra condition. An optional Face ID, Touch ID, or passcode
  lock is planned (ADR 0017, #62); production distribution remains open.

Local prototype implementation is authorized. The permanent bundle identifier
is `com.kafkade.rook` (ADR 0012); do not change it, the signing team, or the
Keychain service without a new ADR and migration plan. Do not provision
infrastructure or publish anything as a side effect. Resolve material prototype and security choices before implementing
them.

The staged DevOps plan in `DEVOPS-PLAN.md` was approved on 2026-10-10.
Local preparation is authorized after the license discussion. Repository
creation, initial Git push, and scoped OpenTofu applies are maintainer steps;
provide exact commands and wait for confirmation at each manual gate.
The directory move and license discussion are complete. Rust minimum 1.91 /
pinned 1.100.1 is approved. `docs/ci.md` records the passing initial hosted
main and documentation/code PR runs on Xcode 26.6, and the verified branch
protections and Actions policy. `CI Pass` is required on `main` with strict
up-to-date checks. Negative/recovery proof, the infrastructure PR merge, and
the final scoped no-drift plan are verified. New changes must follow the checked
PR path; admin bypass is emergency-only.

## Product Constraints

1. **Local-first:** core workout functionality must work fully offline and
   without an account. Future integrations must not become prerequisites.
2. **User data ownership:** provide portable export and restore without vendor
   lock-in. Encryption must not remove the user's ability to recover data.
3. **Privacy by design:** keep workout data on-device unless the user explicitly
   requests an export or opts into a future network feature. Do not introduce
   telemetry or third-party data collection without approval.
4. **Apple-first experience:** use native UI and platform APIs. Rust code
   sharing is not a requirement to share UI across platforms.
5. **Incremental delivery:** build the requested slice end to end. Avoid
   speculative servers, CLI products, plugin systems, or platform scaffolds.
6. **Open source:** keep publishable code and documentation public-ready, but
   never include personal data, secrets, or signing credentials.

Strong and Hevy are functional references, not sources of proprietary code,
branding, or assets. Toku's CLI-first and book-specific policies do not apply.

## Architecture Boundaries

- **Swift:** SwiftUI, presentation state, Swift Charts, notifications,
  accessibility, Keychain, and later HealthKit and WatchConnectivity.
- **Rust core:** domain models, workout rules, validation, session transitions,
  and calculations. Keep platform-independent logic free of platform I/O.
- **Persistence:** encrypted SQLite, versioned migrations, transactions, and
  portable data operations behind a clear boundary.
- **Bindings:** a narrow, explicit interface between Swift and Rust. Define
  ownership, thread safety, cancellation, and error propagation; never let a
  Rust panic unwind across the foreign-language boundary.

Keep business rules out of views and avoid duplicate implementations across
Swift and Rust. Generated bindings must be reproducible rather than manually
patched. UniFFI is the selected binding mechanism.

Future web support may reuse domain logic through WebAssembly, but native
database, Keychain, and UI code will need platform-specific adapters. Do not
build those adapters until requested.

## Security and Data Boundaries

Treat local encryption, backup encryption, transport security, authentication,
and future end-to-end encrypted sync as separate guarantees. Never claim that
one automatically supplies the others, or describe planned protection as
implemented, audited, or verified.

- Generate keys with a cryptographically secure random source and protect
  device key material using Keychain.
- Use maintained cryptographic libraries and established encrypted-storage
  implementations. Do not design custom encryption or authentication protocols.
- Include database journals, sidecars, temporary files, and exports in the
  storage threat model; do not protect only the main database file.
- Never silently fall back to a plaintext database or a key stored in a file
  when encryption or Keychain access fails. Surface an actionable error.
- Never replace a missing key, erase an unreadable database, or reset storage
  automatically to make a failed open look successful.
- Keep keys, credentials, and workout contents out of logs, diagnostics, crash
  reports, source control, and test fixtures. Use synthetic fixtures.
- Select key accessibility and device-lock behavior deliberately. Consider
  locked-screen timers and background work without silently weakening security.
- Design recovery with encryption: a device-only key cannot restore onto a
  replacement phone. Do not assume ordinary iCloud Backup solves this.
- Encrypted backups must have a documented, versioned format and a tested
  restore path. Make any plaintext export explicit and clearly warn the user.

Future sync and provider-assisted recovery require a separate design decision.
Authentication recovery must not be confused with permission to decrypt data.
Document who can decrypt contents and what metadata remains visible.

Use private vulnerability reporting when available; do not publish exploit
details or sensitive data in public issues.

## Implementation and Quality

- Inspect existing code and prior art before editing. Make focused changes;
  preserve unrelated work and do not fix unrelated issues.
- Prefer simple modules and explicit types over premature abstractions.
- Use typed errors in Rust libraries, following Toku's `thiserror` pattern
  where appropriate. Avoid `unwrap()`/`expect()` in user-facing paths and
  forced unwraps in Swift. Propagate failures into useful UI states.
- Keep schema changes versioned and data-preserving. Do not use database
  deletion as a migration strategy.
- Treat stable IDs, active-workout recovery, historical records independent of
  routine edits, and persisted timer deadlines as design requirements to
  resolve when implementing those features.
- Use accessible native controls, localization-ready strings, and explicit
  unit handling. Respect platform lifecycle and background execution limits.
- Update directly related documentation with behavior and architecture changes.
  Record significant approved trade-offs in ADRs once that structure exists.

Run the smallest relevant checks using tooling actually present in the
project. Include Rust tests/checks, formatting and Clippy when Rust is changed,
and relevant simulator builds/tests when Swift or bindings are changed.
Changes to bindings must be checked from both languages, not Rust alone.

Test encryption and recovery against wrong or missing keys, tampered backups,
replacement-device restore, and interrupted operations. Test persistence and
timer behavior across suspension and relaunch. Report blocked checks honestly.

Do not claim commands, schemes, CI jobs, or tests exist until they have been
introduced and verified. `PRODUCT.md` records current product truth.

## Spec-Driven Workflow

rook uses [Spec Kit](https://github.com/github/spec-kit) v1.5.0 with the
kafkade preset (`presets/kafkade` in `kafkade/agentkit`), approved
2026-12-10. `.specify/memory/constitution.md` points back to this file; this
file stays authoritative. The Claude integration's skills in `.claude/skills/`
serve both Claude Code and Copilot CLI.

Choose the lightest layer that is safe:

1. **Release contract:** requirement IDs in `docs/release-alpha.md`. Scope
   changes need maintainer approval and the updates ADR 0003 requires.
2. **Issue:** the default for one PR-sized change, with scope, requirement
   IDs, and acceptance criteria.
3. **Spec Kit feature** in `specs/NNN-short-name/`, created with
   `/speckit-specify`, `/speckit-plan`, `/speckit-tasks`, and
   `/speckit-implement`. Required when a change touches persisted data,
   migrations, or file formats; encryption, keys, backup, or recovery; the
   UniFFI surface; adds a user journey; spans several PRs; or has open
   decisions with real trade-offs. Issues that meet a trigger carry the
   `spec` label; the issue forms' "Needs a spec?" checklist lists the
   triggers, and triage applies the label.
4. **ADR** for lasting trade-offs found while planning; `Proposed` until the
   maintainer accepts it.

Run one Spec Kit command per maintainer request, then stop. The maintainer
accepts the spec before planning and the plan before tasks, and separately
authorizes implementation. Record an approval in an artifact's Approval
table only when the maintainer states it. Optional `/speckit-clarify`,
`/speckit-analyze`, and `/speckit-checklist` runs do not replace approval.

Each Spec Kit feature lives on its own branch. `/speckit-specify` creates
it through Spec Kit's Git extension, from the default branch, with the same
`NNN-short-name` as its spec directory. Use `/speckit-kafkade-switch` to move
between features: it stashes unfinished work under the branch's name,
switches, fast-forwards, restores that branch's stash, and points
`.specify/feature.json`, which Git ignores, at the branch's spec. The preset
replaces the extension's auto-commit with `/speckit-git-commit`, which stages
the work and proposes a commit without making it. All specs live in
`specs/NNN-short-name/`; the pre-adoption restore contract was moved there as
`specs/001-interrupted-encrypted-restore/` on 2026-12-11. Do not edit
generated files under `.specify/` or `.claude/skills/` by hand; change the
preset in agentkit and update it with `specify preset update`. Spec Kit's
scripts need a Python with PyYAML: if a command reports that PyYAML is
required, set `SPECKIT_PYTHON_EXECUTABLE` as the preset README describes
rather than installing packages into the system Python.

## Git Policy

**Agents never create a commit; the maintainer makes every one.** Within
that rule, agents may:

- read Git state, and `git fetch`;
- stage with `git add`;
- create and switch branches with `git switch`, `/speckit-specify`, and
  `/speckit-kafkade-switch`;
- `git stash push` with a message, and `git stash pop` or `git stash apply`;
- update with `git pull --ff-only`;
- push a feature branch the maintainer has committed to, with
  `git push -u origin <branch>` the first time.

Agents never commit or amend, merge, rebase, cherry-pick, revert, reset,
restore or check out files over changes, clean, tag, drop or clear stashes,
delete branches, force-push, or push the default branch. They don't create or
change pull requests, issues, or milestones unless the maintainer asks.

After each change, stage it and propose a commit as `/speckit-git-commit`
describes: show the staged files and a ready `git commit -m '…'` command with
a message in this repository's commit style, then stop. The maintainer
reviews, edits, and runs it.

## CI and Release Policies

- Follow Toku's PR title convention: `feat:`, `fix:`, `docs:`, `test:`,
  `refactor:`, or `chore:`.
- Once a changelog exists, put normal user-facing changes under `Unreleased`.
  Version bumps and release stamping belong to an explicitly requested release.
- A spec is not a release. Specs and issues add `Unreleased` entries as they
  merge; the maintainer cuts a release when a coherent set is ready (a roadmap
  or release-contract stage, or a build worth installing). Choose the bump from
  what accumulated: before 1.0, features or incompatible changes are minor and
  fixes-only releases are patch; after 1.0, follow SemVer (incompatible changes
  major). Release notes name the specs they include and call out any persisted
  format change that older builds can't read. Schema and archive versions stay
  independent of the app version.
- Do not tag, publish releases, upload to TestFlight/App Store, or run
  infrastructure applies as an incidental part of development.
- Keep signing, store credentials, and other secrets outside source control.

A pull request runs the key UI journeys and the UI tests it edits; every UI test
runs nightly on `main`, with the label `full-ui`, or by hand, and must have
passed on a release commit. See "Which UI tests run" in `docs/ci.md`. A new UI
or app-hosted test (in `RookUITests` or `RookRecoveryTests`) also needs its
identity in `REQUIRED_NATIVE_TESTS` (`scripts/ci-policy.py`); accessibility
audits don't.

GitHub settings belong in the existing `github-infra` project, using OpenTofu
root modules under `repos/<name>/`, independent state, and `modules/oss-repo`.
Inject credentials through 1Password CLI; never commit secrets or state.
Required status checks must match actual CI job names. Flag and coordinate
changes to merge gates with the corresponding IaC configuration.

No application cloud infrastructure is needed for the initial local-only app.

## Reference Projects

The public reference is `kafkade/toku`; infrastructure belongs in the
maintainer's private `github-infra` checkout. Inspect available references as
needed, but do not make building this app depend on sibling repositories.

Toku provides useful Rust/Swift boundaries, error handling, migration,
documentation, Git, and CI conventions. Its documented working database is
plaintext despite encrypted sync: do not copy that storage policy into this
project or assume its cryptographic implementation has been audited.
