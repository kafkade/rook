# ADR 0003: Release stages and roadmap ordering

Status: Accepted. Date: 2026-12-03.

## Context

The encrypted prototype completes the core loop: routines, kg/lb logging,
rest deadlines, resumable workouts, history, basic Progress, and encrypted
backup/restore. A competitive review of Strong, Hevy, and other leading
trackers found that the strongest differentiators for rook are fast logging,
honest records, and data ownership (no account, encrypted storage, open
formats, import from other apps), not social or cloud features.

The roadmap needs stable stages so issues can be ordered and so that later
ambitions (Watch, endurance, sync, web) do not leak into earlier releases.

## Decision

Track the roadmap as GitHub milestones, each with an ordered tracking issue:

1. **Alpha: Daily driver.** Personal daily use on the maintainer's iPhone with
   Kafkade signing (see `docs/device-readiness.md`). Strength logging depth,
   a bundled starter exercise library, previous-performance display,
   records, open export, and Strong/Hevy import. Physical-device verification
   is an exit criterion.
2. **Beta: Training depth.** Supersets, programs and on-device progression
   rules, body measurements, Apple Health, Shortcuts, widgets, and calendar.
3. **1.0: Public release.** Apple Watch strength logging, accessibility and
   localization, onboarding, iPad, a native macOS review and planning app
   (added 2026-12-04, ADR 0013), privacy/notice compliance, independent
   security review, and App Store readiness.
4. **2.0: Endurance.** A generalized activity model, GPS and indoor cardio,
   Strava-style personal analysis (training load, best efforts, segments),
   race planning, and GPX/TCX/FIT interchange.
5. **3.0: Everywhere.** On-device recovery/readiness, optional end-to-end
   encrypted sync, a WebAssembly web app, and coach/partner sharing by
   export.

Ordering rules within a milestone: data-model foundations before the
features that depend on them; export before import; data-safety and
recovery checks before features that write new data shapes.

The 2026-10 decision placing the curated exercise library after the first
release is superseded: a bundled starter library is now Alpha scope. Apple
Health remains post-Alpha.

## Consequences

- Each issue is a single self-contained PR-sized change linked to its ADR.
- Features that conflict with product principles are recorded as rejected,
  not deferred: mandatory accounts, social feeds and public leaderboards,
  telemetry, cloud AI coaching, streak guilt or fabricated achievements, and
  paywalled core logging.
- Milestone scope changes require updating this ADR and `PROJECT-BRIEF.md`.
