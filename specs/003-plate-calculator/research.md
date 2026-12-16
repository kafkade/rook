# Research: Plate calculator with bar and plate inventory

Inputs: [spec.md](spec.md) (accepted 2026-12-15; D1 = A, D2 = C, D3 = B, D4 = B, D5 = C with mockup B; calculator sheet mockup approved) and the code surveyed on 2026-12-15. Each entry records the decision, why, and what else was considered.

## R1: Where the calculation runs

- **Decision**: A new platform-free module `crates/rook-core/src/plates.rs` owns inventories, defaults, validation, and the loading calculation. `rook-ffi` exposes the calculation as a stateless exported function (like `search_exercises`, `display_load`, and `parse_duration`), taking the target, unit, bar weight, and plates from the snapshot. Swift calls it directly, without the store.
- **Rationale**: Keeps the rule in Rust (N-05, `AGENTS.md`: no duplicate rule implementations) and gives the warm-up generator (#28) the same function in Rust (FR-014). It needs no storage, so it doesn't go through `RookRepository`'s epoch-checked operations; the existing stateless exports set the precedent. The calculation is bounded (R3, R6) and takes well under a millisecond for realistic inventories, so calling it while the lifter types is safe.
- **Alternatives considered**: (a) An engine method through the repository actor: every keystroke would await a store-serialized call for a pure function, and results would race typed text. (b) Precomputing loadings into the snapshot: the snapshot can't know typed or in-sheet targets. (c) A Swift implementation: duplicates a rule Rust must also own for #28.

## R2: Exact arithmetic

- **Decision**: Work in integer hundredths of the entered unit. The target is the set's load in its entered unit rounded to two decimals (the existing `display_load` rule), converted to an integer; plate and bar weights are validated to at most two decimals (the existing `require_precision` rule) and stored as entered. No kg ↔ lb conversion happens inside a calculation.
- **Rationale**: Sets store canonical kg plus the entered unit (ADR 0005), so 225 lb is `102.0582…` kg; converting back and rounding to the two decimals the app already accepts and displays recovers 225.00 exactly. Integers then make 0.25, 1.25, and 2.5 sums exact (FR-013) and make results deterministic (FR-004).
- **Alternatives considered**: Floating-point sums with a tolerance (drifts and makes equality checks fragile); storing plate weights in kg only (an lb gym's 2.5 lb plate would become 1.133980925 kg and lose its exact identity).

## R3: The algorithm (D3 = B)

- **Decision**: Per-side target = (target − bar) / 2, which must be a whole number of hundredths. A depth-first search over plate weights in descending order tries, for each weight, the largest usable pair count first, down to zero; the first exact match wins. Failures are memoized by (plate index, remaining), so the search is bounded by the inventory size. The result is the lexicographically heaviest descending plate list: identical to greedy whenever greedy succeeds, and found by backtracking otherwise. For an unreachable target, a bounded subset-sum over achievable per-side sums (scaled by the greatest common divisor of the plate weights) gives the nearest achievable total below and above, which the same search then decomposes into plates. Reasons: `below_bar`, `beyond_inventory` (above the maximum loadable total), or `no_combination` (within range, but no exact combination).
- **Rationale**: Meets FR-004 (deterministic, heavier plates first), FR-005 (pairs and counts), FR-006 (reason plus nearest below and above). The GCD scaling keeps the subset-sum small: the default kg inventory has a GCD of 1.25 kg and a per-side capacity of 192.5 kg, so about 155 states.
- **Alternatives considered**: Pure greedy (R-17's original wording; rejected by D3); exhaustive enumeration of all combinations (exponential; unnecessary); preferring fewest plates first (would load 20 + 20 before 25 + 15 in some inventories, contrary to "heaviest first" and to what lifters expect from greedy).

## R4: Where inventories persist, and versions

- **Decision**: `Settings` gains an optional `plates` field holding the kg and lb inventories and the per-exercise bar choices. It is omitted while it equals the defaults and read as the defaults when absent. Store schema 9 → 10 through the existing `bump_schema` path (records unchanged), and archive 8 → 9; `parse_archive` reads versions 5–8 unchanged.
- **Rationale**: Inventories are preferences, already backed up and restored with settings (FR-012, SC-006), and stay inside the encrypted store. `Settings` uses `deny_unknown_fields`, so an older build would fail on the new field with a generic invalid-record error; the version bumps make it refuse with the existing "newer rook version" message instead, matching schemas 7–9 and archives 6–8 (N-04).
- **Alternatives considered**: A separate table (a new migration and archive section for a few hundred bytes of preferences); no version bump since the field is optional (rejected for the `deny_unknown_fields` reason above); always writing defaults explicitly (makes every unchanged store differ from older stores for no benefit).

## R5: Bars and bar choices (D2 = C)

- **Decision**: Each bar has a stable ID, a name, and a weight, and belongs to one unit's inventory; each inventory names its default bar. Default bars have fixed IDs (`rook:bar-20-kg`, `rook:bar-45-lb`); bars the lifter adds get UUIDs. Bar choices map exercise ID → optional kg bar ID and optional lb bar ID. Choosing a bar in the calculator stores the choice for that exercise and unit. Removing a bar removes choices that point to it (FR-010); the default bar can't be removed, and each unit keeps at least one bar. Merging exercises treats bar choices like rest defaults today: the target keeps its own; otherwise the source with the smallest ID wins, and the merge fingerprint includes them.
- **Rationale**: IDs keep choices valid across renames and weight changes. Following the rest-defaults pattern keeps merge (#18) honest and validation simple (choices must reference a known exercise and an existing bar of that unit).
- **Alternatives considered**: Keying choices by bar name (breaks on rename); one bar choice per exercise regardless of unit (a kg bar choice has no meaning for an lb set); storing choices on routine entries (ADR 0004 keys per-exercise memory on exercise ID, not routine).

## R6: Limits

- **Decision**: Per unit: 1–15 plate weights, each 0.01–100 (two decimals) with a count of 0–50 plates; 1–10 bars, each 0–100 (two decimals, so a 0 "no bar" or a counterbalanced Smith machine is allowed) with a trimmed name of 1–40 characters. Calculator targets above 2000 in either unit are reported as `beyond_inventory` without searching.
- **Rationale**: Covers home and commercial gyms with room to spare while bounding the search and subset-sum (worst case about 15 × 25 pair counts over at most 375,000 per-side hundredths) to a few milliseconds. Enforced in Rust (FR-011).
- **Alternatives considered**: No limits (unbounded work per keystroke and in archives); kg-only limits (lb weights would need conversion).

## R7: Which rows offer the calculator (D1 = A)

- **Decision**: Rust decides eligibility with an exported `offers_plate_calculator(measure, equipment)`: true only for the weight × reps measure with barbell or Smith machine equipment. Swift passes the workout row's performed measure and the catalog exercise's equipment.
- **Rationale**: The rule is a product rule, so it lives in Rust; Swift only renders.
- **Alternatives considered**: A Swift check (duplicates a rule); a field on the exercise record (eligibility depends on the performed measure, which belongs to the workout row).

## R8: The row summary line (D5 = C, mockup B)

- **Decision**: Under each eligible row, a button shows the drawn sleeve and the per-side numerals for the row's current load text (so it follows typing), in the interaction tint for sets not yet completed and in the secondary colour for completed sets. An unreachable load shows the warning glyph, "Can't make 141 · try 140 or 142.5", in the warning colour. An empty or zero load shows the plate glyph with "Plates" so the calculator still opens in one tap (FR-001). The sleeve is drawn with SwiftUI shapes whose height scales with Dynamic Type; in accessibility sizes the line sits under the weight field in the vertical layout. VoiceOver reads one label, for example "Plates per side: 25, 25, 10 kilograms", with the hint "Opens the plate calculator".
- **Rationale**: Matches the chosen mockup and the active-workout contract (Route markers, tint for interaction, no new metaphor) and DESIGN.md's Dynamic Type and native-foreground rules. Typed text is the visible target, so the line must agree with it.
- **Alternatives considered**: Summarizing only the stored value (lags behind typing until the field loses focus); an icon-only entry for empty rows (less discoverable).

## R9: The calculator sheet

- **Decision**: A sheet with medium and large detents, following the approved sheet mockup: target field (starts at the row's load, editable locally, never written back), bar menu (changing it records the choice, R5), drawn sleeve with per-side and loaded totals, or the unreachable flag with nearest loads and "Use this weight". "Use this weight" sets the row's load text and flushes it through the row's existing pending-edit path, so it can't race a typed edit, then closes the sheet (FR-007). "Edit plates and bars" pushes the same inventory screen as Settings. The mockup shows Cancel and Done; since the sheet holds nothing to discard, the plan uses Done only.
- **Rationale**: Reuses the set-edit path, so the value persists and survives termination like typed values and never completes the set (D4). One close control avoids a Cancel that cancels nothing.
- **Alternatives considered**: A new engine method that sets the weight directly (would bypass the row's pending edit and could be overwritten by it); keeping Cancel (implies discarding something).

## R10: Editing inventories

- **Decision**: Settings → Training gains "Plates and bars", a list with a kg/lb segmented control, plate rows with count steppers, add/remove plate weight, and a bars section (add, rename, change weight, set default, remove). Each change sends the unit's whole edited inventory to one engine method, which validates it, prunes affected bar choices, and writes settings in one transaction; a rejected change leaves the stored inventory and shows the Rust message.
- **Rationale**: Matches how other Settings rows apply immediately; whole-inventory replacement keeps one validation path (FR-011) and makes each change all-or-nothing.
- **Alternatives considered**: A draft with Save (unlike the rest of Settings); per-field engine methods (more surface for the same validation).

## R11: Test approach

- **Decision**: `rook-core` unit tests with a fixture table of at least 50 targets (SC-002, SC-003) over default kg and lb inventories, fractional plates, odd counts, empty inventories, the greedy-miss case, below-bar, beyond-inventory, and precision; validation tests; merge tests. `rook-db` integration tests for persistence, schema 9 → 10, archive 8 → 9 and older archives, backup and restore into a fresh store (replacement device), and bar pruning. Swift `EngineTests` call the new exports and engine methods through the real bindings. One UI test (new `plates` fixture: an active barbell back squat at 60, 140, 140, and 141 kg) covers the summary, the sheet, the unreachable flag, "Use this weight", the remembered bar after relaunch, and the inventory editor, in as few launches as possible (#126).
- **Rationale**: Puts most checks where they're cheap and exact, and keeps UI launches few (about 9 s each).

## R12: Default inventories

- **Decision**: kg: 20 kg Olympic bar; plates 25 × 8, 20 × 4, 15 × 2, 10 × 4, 5 × 4, 2.5 × 4, 1.25 × 4. lb: 45 lb Olympic bar; plates 45 × 10, 35 × 2, 25 × 4, 10 × 4, 5 × 4, 2.5 × 4.
- **Rationale**: Matches the approved mockup and reaches every 2.5 kg step up to 405 kg and every 5 lb step up to 735 lb, beyond the spec's 300 kg / 660 lb floor (tested).
