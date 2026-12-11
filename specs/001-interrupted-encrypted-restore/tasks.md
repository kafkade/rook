# Tasks: Interrupted encrypted restore

**Input**: [plan.md](plan.md) and [spec.md](spec.md). Task IDs and wording are unchanged from the original plan's implementation sequence.

## Task list

| Task | Prerequisites | Deliverable and acceptance evidence |
| --- | --- | --- |
| T1 | Design approval | Add bounded metadata/parser and filesystem/Keychain test seams; prove same-volume selector replacement, protection, and fail-closed startup states (AC-03 to AC-08, AC-10) |
| T2 | Design approval | Add schema-2 migration, transactional receipt, existing-only opening, and operation-aware APIs; test archive preservation, rollback/commit, missing/empty store rejection (AC-01, AC-02, AC-07) |
| T3 | T1, T2 | Wire repository selector, candidate preparation, key references, reconciliation, and cleanup; exhaust reported failures and termination boundaries (AC-03 to AC-08, AC-10) |
| T4 | T3 | Wire epoch/outcomes, edit quarantine, privacy-covered completion, and ordered rest reconciliation through model and existing native views (AC-08, AC-09) |
| T5 | T3, T4 | Run full cross-language/native recovery matrix and existing workout regressions; perform maintainer-operated synthetic physical-device drill; update product/security evidence only to its proven extent |

## Status

- [x] T1 Metadata, test seams, selector replacement, fail-closed startup (verified: plan Verification, AC-03 to AC-08, AC-10)
- [x] T2 Schema-2 migration, receipt, existing-only opening, operation-aware APIs (verified: plan Verification, AC-01, AC-02, AC-07)
- [x] T3 Repository selector, candidate preparation, key references, reconciliation, cleanup (verified: plan Verification, AC-03 to AC-08, AC-10)
- [x] T4 Epoch/outcomes, edit quarantine, privacy-covered completion, rest reconciliation (verified: plan Verification, AC-08, AC-09)
- [ ] T5 Full matrix and physical-device drill. Automated cross-language and native matrix passed (plan Verification); blocked: maintainer-operated physical-iPhone drill ([device readiness](../../docs/device-readiness.md) step 1, #36)
