# rook

<!-- impeccable:product-schema 1 -->

## Platform

ios

## Stack

SwiftUI and Swift Charts with a Rust core, UniFFI-generated Swift bindings,
and SQLCipher-encrypted SQLite persistence. Apple Keychain holds the random
device database key. Portable backups use age passphrase encryption.

## Users

Initially a personal iPhone app, used between sets at the gym to record
training quickly and review progress later. Source is public and AGPL-3.0-only
at `kafkade/rook`. Signed app distribution and eventual App Store publication
remain future milestones.

## Product Purpose

Record routines, sets, repetitions, and weights; manage rest; preserve workout
history; show progress. Success means completing this loop offline without
an account and being able to restore an encrypted backup on another device.

## Positioning

Local-first data ownership and native Apple interaction. rook is a working
name, not a cleared trademark or reserved App Store title.

## Operating Context

Fast, one-handed interaction between sets, often with a locked or suspended
phone during rest. Weight units must support kg and lb. Historical workouts
must remain independent of later routine edits.

## Capabilities and Constraints

- The first prototype is a usable encrypted slice, not a synthetic-data demo.
- Cover routines, workout logging, rest timer, history, and basic charts.
- Defer the inline active-workout comparison chart; a basic separate progress
  view remains in scope.
- Start with no workout history; offer an explicitly optional example routine.
- Require an unlocked device for database key access.
- Back up without an account using a user-chosen passphrase.
- Know when you last backed up: Settings › Backups shows the last backup or
  restore on this phone and how many workouts have been added since. Backup
  reminders are optional and off by default; turned on, they start monthly
  (weekly and every two weeks are offered) and come only when workouts have
  been added since the last backup, never during a workout. Once, after the
  third finished workout with no backup and reminders off, rook suggests
  backing up or turning on monthly reminders.
- Require explicit confirmation before replacing data on restore.
- Take data out without rook: an unencrypted copy as the documented JSON
  archive (everything) or a Strong-compatible CSV (completed sets, in kg or lb),
  shared from Settings after a warning every time. The encrypted backup stays
  the default.
- Bring history from Strong or Hevy: import either app's CSV export after a
  preview that writes nothing, with the units asked only when the file doesn't
  say them and every exercise name's match open to change. Imports only ever
  add; importing again adds only new workouts, a workout already imported from
  the other app is skipped, and each import can be removed with everything it
  added.
- Recognize interrupted restores without a blank-store fallback or automatic
  candidate promotion. Retry deliberately; retain an encrypted original during
  closed-store recovery until the replacement reopens.
- Report cleanup/rest-alert warnings separately from verified data restoration;
  stale edits cannot target replacement records.
- Completed workouts can be corrected from History (values, units, set types,
  effort, notes, timing, sets, and exercises) and are marked with the date of
  the last edit; previous values aren't kept. Deleting a workout asks for
  confirmation. Routine edits never change history.
- Routines keep the order you choose, in collapsible folders or in none.
  Organize arranges them by dragging or by menus, each routine's menu moves it
  to a folder, and deleting a folder keeps or deletes its routines as you
  choose, never a completed workout. Duplicate copies a routine directly
  below it, with its own identity. Backups include the arrangement.
- Barbell and Smith machine sets show the plates to load per side, from kg
  and lb plate inventories and named bars kept on the device. Loads the
  plates can't make are flagged with the nearest ones; choosing one sets the
  weight without completing the set.
- Warm-up sets toward a barbell lift's working weight are added from the
  exercise's menu, rounded to the lifter's plates, from one scheme the lifter
  sets in Settings. They're marked warm-up, so they never count as work.
- Personal records (heaviest weight, estimated 1RM, set and session volume,
  reps at a weight, and the bodyweight, time, and distance equivalents) are
  marked on the set that beats them, in the workout and History, and listed
  on the exercise's page. They're derived from history, never stored.
- Progress lists every exercise with completed work. Each has a page with
  charts (estimated 1RM, heaviest weight, best set volume, and session volume
  for weight × reps; the matching metrics for other measures), its records,
  and its workouts, combined across routines. Charts use the unit setting,
  and sets read as entered. The page also opens from the exercise's name in a
  finished workout.
- No silent plaintext or new-key fallback on storage errors.
- A native macOS review and planning app is planned for 1.0 (ADR 0013).
- A bundled starter exercise library with search and muscle/equipment
  filters ships offline in the app. Your own exercises can be created,
  renamed, archived, and merged, with a preview and a backup recommendation
  before merging. Sets can be marked warm-up, working, drop, or failure, with
  optional RPE or RIR and notes on sets, exercises, and workouts; warm-ups
  are left out of volume and records. Exercises are measured as weight ×
  reps, bodyweight reps with added or assisted load, reps, time, distance, or
  distance and time, and values read back in the units entered. Apple Watch,
  HealthKit, tracked runs, races, sync, and web support are later roadmap stages
  (`docs/roadmap.md`), not current features.
- Keep domain logic separate from platform I/O for future extensions.
- No telemetry, social feed, or server dependency.

## Brand Commitments

rook: we remain eternal rookies, always learning and improving.
The name must work in everyday use without requiring its story to be known.
The files in `brand/` are rook's lowercase name, mark, and app icons.

Privacy promise, approved 2026-12-04 and shown prominently in the app, README,
onboarding, and store copy: "Your data is yours. It stays on your device,
encrypted. No account, no servers, no tracking: there's nothing for us to see,
and we'll never sell it." Only claim end-to-end encryption once sync ships
(ADR 0011); name the actual protections (SQLCipher AES-256, device Keychain
key, age passphrase backups) rather than "industry-standard".
The user approved the Route markers direction from the visual mockups:
adaptive navy/slate with the brand-blue tint (ADR 0014), clear completion markers, and native controls.

## Evidence on Hand

`PROJECT-BRIEF.md` records approved decisions. `AGENTS.md` defines
agent policies. Toku is architecture and workflow prior art, not an app
dependency. Native simulator captures and hosted tests use isolated synthetic
stores, not user workout data. No testimonials, independently audited security
claims, or published App Store product exist.

## Product Principles

- Keep recording fast and recovery deliberate.
- Own and restore data in a documented format.
- Show honest records, not judgment or fabricated achievements.
- Use native controls and accessible layouts.
- Make failures actionable instead of pretending data was saved.
