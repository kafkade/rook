# ADR 0007: Derived metrics and personal records

Status: Accepted. Date: 2026-12-03.

## Context

Records, estimated one-rep max (e1RM), and volume are among the most valued
features of leading trackers, but they can mislead when formulas are hidden,
warm-ups are counted, or achievements are invented to drive engagement.
rook's principle is honest records without judgment.

## Decision

- Compute derived metrics in `rook-core` from stored sets on demand; do not
  persist them as facts. Edits and imports therefore update records
  consistently.
- **e1RM:** Epley, `weight × (1 + reps / 30)`, for 1–12 reps; a single equals
  its weight; sets above 12 reps produce no e1RM. The formula is named in
  the UI and documented.
- **Records per exercise:** heaviest weight, best e1RM, most reps at a given
  weight, best set volume, and best session volume. Only `working`, `drop`,
  and `failure` sets count; warm-ups never do. Bodyweight, duration, and
  distance measures get measure-appropriate records.
- A record is shown when it happens and in history, with the set that set it.
  There are no streaks, badges, scores, or comparisons with other people.
- Endurance metrics (training load, best efforts) follow the same rules:
  named formulas, documented inputs, computed locally (ADR 0010).

## Consequences

- Charts and records stay consistent after corrections and imports.
- Performance needs care on large histories; benchmark before 1.0.
