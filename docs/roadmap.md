# Roadmap

rook's roadmap is tracked as GitHub milestones. Each milestone has a tracking
issue listing its issues in implementation order; each issue is a single
PR-sized change. The current stage's tracking issue is the only open issue
titled `Roadmap: …` (now [#97](https://github.com/kafkade/rook/issues/97)):
it groups the remaining work by priority, holds the items as ordered
sub-issues, and keeps a "First: session handoff" slot at the top for a
`Session handoff:` issue left by the previous session. Later stages' tracking
issues are titled `Stage plan: …`; when a stage closes, the next one's is
renamed `Roadmap: …` and takes that format. Stages and ordering rules are
defined in [ADR 0003](adr/0003-release-stages-and-roadmap.md). This file is a
summary; GitHub issues are the source of truth for status. Alpha scope and
acceptance criteria, with stable requirement IDs, are in the
[Alpha release contract](release-alpha.md).

## Alpha: Daily driver

Personal daily use on the maintainer's iPhone with Kafkade signing.

[Milestone](https://github.com/kafkade/rook/milestone/1) · tracking issue [#97](https://github.com/kafkade/rook/issues/97)

1. [#15](https://github.com/kafkade/rook/issues/15) Adopt the rook brand in the iPhone app
2. [#148](https://github.com/kafkade/rook/issues/148) Adopt the new rook mark in the app
3. [#16](https://github.com/kafkade/rook/issues/16) Exercise catalog domain model and schema migration
4. [#17](https://github.com/kafkade/rook/issues/17) Bundled starter exercise library
5. [#18](https://github.com/kafkade/rook/issues/18) Custom exercise management
6. [#19](https://github.com/kafkade/rook/issues/19) Set kinds, RPE/RIR, and notes
7. [#20](https://github.com/kafkade/rook/issues/20) Exercise measure types beyond weight × reps
8. [#21](https://github.com/kafkade/rook/issues/21) Previous performance inline and autofill
9. [#22](https://github.com/kafkade/rook/issues/22) Ad-hoc workouts and live workout editing
10. [#23](https://github.com/kafkade/rook/issues/23) Rest timer v2: per-exercise defaults and auto-start
11. [#24](https://github.com/kafkade/rook/issues/24) Rest timer Live Activity and Dynamic Island
12. [#25](https://github.com/kafkade/rook/issues/25) Workout duration with pause and resume
13. [#26](https://github.com/kafkade/rook/issues/26) Edit and delete completed workouts
14. [#27](https://github.com/kafkade/rook/issues/27) Plate calculator with bar and plate inventory
15. [#28](https://github.com/kafkade/rook/issues/28) Warm-up set generator
16. [#29](https://github.com/kafkade/rook/issues/29) Estimated 1RM and personal records
17. [#30](https://github.com/kafkade/rook/issues/30) Per-exercise history and progress charts
18. [#31](https://github.com/kafkade/rook/issues/31) Routine organization: folders, reorder, duplicate
19. [#32](https://github.com/kafkade/rook/issues/32) Documented JSON archive and Strong-compatible CSV export
20. [#33](https://github.com/kafkade/rook/issues/33) Import Strong CSV
21. [#34](https://github.com/kafkade/rook/issues/34) Import Hevy CSV
22. [#35](https://github.com/kafkade/rook/issues/35) Backup reminders
23. [#151](https://github.com/kafkade/rook/issues/151) Adopt kafkade-core's shared store and keys (Phase 1 pilot)
24. [#158](https://github.com/kafkade/rook/issues/158) Adopt kafkade-core v0.2.1: KafkadeKit and the shared checks
25. [#166](https://github.com/kafkade/rook/issues/166) Adopt kafkade-core v0.3.0: inspect, and create a library only once it is migrated
26. [#36](https://github.com/kafkade/rook/issues/36) Physical-device verification (T5) and Kafkade signing
27. [#37](https://github.com/kafkade/rook/issues/37) Decide the permanent bundle identifier
28. [#38](https://github.com/kafkade/rook/issues/38) Alpha daily-driver sign-off

## Beta: Training depth

Programs, on-device progression rules, body measurements, and iOS integrations.

[Milestone](https://github.com/kafkade/rook/milestone/2) · tracking issue [#98](https://github.com/kafkade/rook/issues/98)

1. [#39](https://github.com/kafkade/rook/issues/39) Supersets, circuits, and giant sets
2. [#40](https://github.com/kafkade/rook/issues/40) Unilateral sets and tempo
3. [#41](https://github.com/kafkade/rook/issues/41) Progression rules engine
4. [#42](https://github.com/kafkade/rook/issues/42) Apply progression suggestions in workouts and routines
5. [#43](https://github.com/kafkade/rook/issues/43) Training max and percentage-based prescriptions
6. [#44](https://github.com/kafkade/rook/issues/44) Multi-week programs
7. [#45](https://github.com/kafkade/rook/issues/45) Calendar and weekly schedule
8. [#46](https://github.com/kafkade/rook/issues/46) Muscle-group volume analytics and body map
9. [#47](https://github.com/kafkade/rook/issues/47) Workout summary screen
10. [#48](https://github.com/kafkade/rook/issues/48) Body measurements and progress photos
11. [#49](https://github.com/kafkade/rook/issues/49) Apple Health: write strength workouts
12. [#50](https://github.com/kafkade/rook/issues/50) Apple Health: read body weight
13. [#51](https://github.com/kafkade/rook/issues/51) App Intents, Siri, and Shortcuts
14. [#52](https://github.com/kafkade/rook/issues/52) Interactive Live Activity controls
15. [#53](https://github.com/kafkade/rook/issues/53) Home and Lock Screen widgets
16. [#54](https://github.com/kafkade/rook/issues/54) Exercise substitutions
17. [#55](https://github.com/kafkade/rook/issues/55) Scheduled encrypted backup to a Files location
18. [#56](https://github.com/kafkade/rook/issues/56) History search and filters
19. [#57](https://github.com/kafkade/rook/issues/57) Interval and conditioning timers (EMOM, AMRAP, Tabata)

## 1.0: Public release

Apple Watch strength logging, a native macOS review and planning app, accessibility, localization, and App Store readiness.

[Milestone](https://github.com/kafkade/rook/milestone/3) · tracking issue [#99](https://github.com/kafkade/rook/issues/99)

1. [#58](https://github.com/kafkade/rook/issues/58) Apple Watch strength logging app
2. [#59](https://github.com/kafkade/rook/issues/59) Heart rate during strength workouts
3. [#60](https://github.com/kafkade/rook/issues/60) Accessibility audit and fixes
4. [#61](https://github.com/kafkade/rook/issues/61) Localization infrastructure and first additional language
5. [#62](https://github.com/kafkade/rook/issues/62) Decide and implement biometric app lock
6. [#63](https://github.com/kafkade/rook/issues/63) Onboarding and first-run experience
7. [#64](https://github.com/kafkade/rook/issues/64) iPad layout
8. [#108](https://github.com/kafkade/rook/issues/108) macOS app: open an encrypted backup for review
9. [#109](https://github.com/kafkade/rook/issues/109) macOS app: history, records, and progress review
10. [#110](https://github.com/kafkade/rook/issues/110) macOS app: plan routines and send them to iPhone by file
11. [#65](https://github.com/kafkade/rook/issues/65) Privacy manifest, App Store privacy label, and third-party notices
12. [#66](https://github.com/kafkade/rook/issues/66) Independent security review of storage and backup
13. [#67](https://github.com/kafkade/rook/issues/67) Replacement-device restore verification
14. [#68](https://github.com/kafkade/rook/issues/68) Large-history performance benchmarks
15. [#69](https://github.com/kafkade/rook/issues/69) User-initiated diagnostics export without telemetry
16. [#70](https://github.com/kafkade/rook/issues/70) TestFlight and App Store release pipeline

## 2.0: Endurance

Runs, rides, and cardio with personal Strava-style analysis and race planning.

[Milestone](https://github.com/kafkade/rook/milestone/4) · tracking issue [#100](https://github.com/kafkade/rook/issues/100)

1. [#71](https://github.com/kafkade/rook/issues/71) Generalize workouts into activities
2. [#72](https://github.com/kafkade/rook/issues/72) Manual cardio and indoor equipment logging
3. [#73](https://github.com/kafkade/rook/issues/73) GPS run, walk, and ride recording
4. [#74](https://github.com/kafkade/rook/issues/74) Route maps and privacy zones
5. [#75](https://github.com/kafkade/rook/issues/75) Audio cues and live pace guidance
6. [#76](https://github.com/kafkade/rook/issues/76) Heart-rate zones and time in zone
7. [#77](https://github.com/kafkade/rook/issues/77) Best efforts and personal segments
8. [#78](https://github.com/kafkade/rook/issues/78) Training load: fitness, fatigue, and form
9. [#79](https://github.com/kafkade/rook/issues/79) GPX, TCX, and FIT import/export
10. [#80](https://github.com/kafkade/rook/issues/80) Share to Strava and other services by file
11. [#81](https://github.com/kafkade/rook/issues/81) Decide direct Strava upload integration
12. [#82](https://github.com/kafkade/rook/issues/82) Race calendar and goal races
13. [#83](https://github.com/kafkade/rook/issues/83) Rules-based endurance training plans
14. [#84](https://github.com/kafkade/rook/issues/84) Race-day pacing plan
15. [#85](https://github.com/kafkade/rook/issues/85) Apple Watch running and cardio workouts
16. [#86](https://github.com/kafkade/rook/issues/86) Import workouts from Apple Health
17. [#87](https://github.com/kafkade/rook/issues/87) Gear tracking
18. [#88](https://github.com/kafkade/rook/issues/88) Combined weekly training view

## 3.0: Everywhere

Recovery insights, optional end-to-end encrypted sync, web viewer, and sharing.

[Milestone](https://github.com/kafkade/rook/milestone/5) · tracking issue [#101](https://github.com/kafkade/rook/issues/101)

1. [#89](https://github.com/kafkade/rook/issues/89) Read sleep, HRV, and resting heart rate from Apple Health
2. [#90](https://github.com/kafkade/rook/issues/90) On-device recovery and readiness insights
3. [#91](https://github.com/kafkade/rook/issues/91) End-to-end encrypted sync design
4. [#92](https://github.com/kafkade/rook/issues/92) Implement optional E2E encrypted sync
5. [#111](https://github.com/kafkade/rook/issues/111) macOS app: persistent encrypted store with E2E sync
6. [#93](https://github.com/kafkade/rook/issues/93) Compile rook-core to WebAssembly
7. [#94](https://github.com/kafkade/rook/issues/94) Local-only web viewer for encrypted archives
8. [#95](https://github.com/kafkade/rook/issues/95) Shareable program and routine bundles
9. [#96](https://github.com/kafkade/rook/issues/96) Coach review exports

## Decisions

| ADR | Decision |
| --- | --- |
| [0003](adr/0003-release-stages-and-roadmap.md) | Release stages and roadmap ordering |
| [0004](adr/0004-exercise-catalog-and-identity.md) | Exercise catalog and stable exercise identity |
| [0005](adr/0005-set-model-and-measures.md) | Set kinds, effort, and exercise measures |
| [0006](adr/0006-data-interchange-formats.md) | Data interchange, export, and import |
| [0007](adr/0007-derived-metrics-and-records.md) | Derived metrics and personal records |
| [0008](adr/0008-platform-integrations-privacy.md) | Privacy rules for platform integrations |
| [0009](adr/0009-on-device-training-rules.md) | On-device, explainable training rules |
| [0010](adr/0010-activity-model-for-endurance.md) | Activity model for endurance training |
| [0011](adr/0011-sync-and-multi-platform-principles.md) | Principles for sync and additional platforms |
| [0012](adr/0012-permanent-bundle-identifier.md) | Permanent bundle identifier |
| [0013](adr/0013-native-macos-app.md) | Native macOS review and planning app |
| [0014](adr/0014-brand-blue-interaction-tint.md) | Brand-blue interaction tint |
| [0015](adr/0015-edit-completed-workouts-by-validated-replacement.md) | Edit completed workouts by validated replacement |
| [0017](adr/0017-adopt-shared-kafkade-vault-format.md) | Adopt the shared kafkade vault format |

## Deliberately excluded

These conflict with product principles and are rejected, not deferred:
mandatory accounts, social feeds and kudos, public leaderboards, telemetry or
analytics, cloud AI coaching, streaks, badges, or fabricated achievements, and
paywalled core logging.
