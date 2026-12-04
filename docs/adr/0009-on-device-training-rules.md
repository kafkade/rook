# ADR 0009: On-device, explainable training rules

Status: Accepted. Date: 2026-12-03.

## Context

Leading apps differentiate on programming: progression schemes, percentage
programs, deload suggestions, and, increasingly, cloud AI coaching. Cloud
coaching conflicts with Rook's local-first and privacy constraints, and
opaque suggestions conflict with honest records.

## Decision

- Progression and programming logic runs entirely on device in `rook-core` as
  deterministic, versioned rules: linear progression, double progression
  (rep range then load), percentage of a training max or e1RM, and deload
  after repeated misses.
- Every suggestion shows the rule and the inputs that produced it ("hit 3×10
  at 60 kg last time; rule: double progression 8–10 reps, +2.5 kg"). The user
  accepts, edits, or ignores it; suggestions never rewrite history or plans
  silently.
- Programs are user-authored or built from generic structures (for example a
  push/pull/legs split). Rook does not reproduce trademarked or copyrighted
  commercial programs.
- Readiness and recovery features (3.0) follow the same rule: named inputs
  from Health, documented formulas, local computation, and no diagnosis or
  medical claims.
- No telemetry or model training on user data; no cloud inference.

## Consequences

- Rules are unit-tested in Rust with fixtures and can be shared across
  platforms (Watch, web) through the core.
- Adding a new rule is a self-contained, reviewable change.
