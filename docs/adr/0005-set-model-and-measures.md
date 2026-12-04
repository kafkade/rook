# ADR 0005: Set kinds, effort, and exercise measures

Status: Accepted. Date: 2026-12-03.

## Context

A set is currently weight in kilograms, repetitions, and completion. Leading
trackers also record warm-up, drop, and failure sets, effort (RPE or RIR),
notes, and non-weighted measures such as bodyweight, time, and distance.
Records and volume are only honest if these distinctions are stored.

## Decision

Extend the set model in `rook-core`:

- **Set kind:** `warmup`, `working` (default), `drop`, `failure`. Warm-up sets
  are excluded from records and working volume.
- **Effort:** optional, one of RPE (1–10 in 0.5 steps) or RIR (0–10 whole
  numbers), selected per user setting; never inferred.
- **Notes:** optional plain text per set, per exercise in a workout, and per
  workout, with documented length limits.
- **Measure type per exercise:** weight × reps, bodyweight reps (with
  optional added or assisted load), reps only, duration, distance, and
  distance × duration. Validation in Rust rejects fields that do not apply.
- **Units:** keep canonical storage (kilograms, metres, seconds) and also
  store the unit the value was entered in, so 225 lb is displayed as entered
  rather than as a converted approximation. Rounding rules are documented
  and implemented once in Rust.
- **Per-side sets** (unilateral left/right) and **tempo** are optional fields
  added in Beta through the same versioned migration path.

## Consequences

- One schema migration plus an archive version increment for Alpha fields.
- Analytics consume the explicit kind and measure instead of guessing.
- Old records migrate as `working` sets in weight × reps, entered in the
  user's unit setting at migration time.
