# ADR 0010: Activity model for endurance training

Status: Accepted. Date: 2026-12-03.

## Context

The brand and name were chosen to accommodate runs and races. Endurance
leaders such as Strava, Garmin Connect, and Runna offer GPS recording, maps,
splits, heart-rate zones, best efforts, segments, training load
(fitness/fatigue/form), race planning, and gear tracking. Strava's social
feed, clubs, and public leaderboards conflict with rook's principles.

## Decision

- Generalize the persisted `Workout` into an **activity** with a kind
  (strength, run, walk, ride, row, swim, other cardio, mixed). Strength
  activities keep the current structure; endurance activities add summary
  fields and optional time-series samples (location, heart rate, cadence,
  power, elevation), stored compressed in the encrypted store.
- The migration is versioned and data-preserving; existing workouts become
  strength activities unchanged.
- Personal analysis only: splits, best efforts (for example fastest 1 km, 5 km,
  10 km), **personal** segments matched against the user's own history,
  time in heart-rate zones, and training load using named, documented
  formulas computed locally (ADR 0007).
- Interchange: GPX, TCX, and FIT import/export through the additive, previewed
  path (ADR 0006). Exports apply **privacy zones** that trim track starts and
  ends near user-defined places.
- Strava and similar services: user-initiated file export and share sheet
  first. Direct upload through OAuth is a separate network integration ADR
  (ADR 0008).
- Rejected: social feeds, kudos, clubs, and public leaderboards.

## Consequences

- Location permission and background recording are limited to active
  recording.
- Track storage size and query performance need benchmarks before 2.0.
- Combined strength and endurance views become possible from one model.
