# Data model: Plate calculator with bar and plate inventory

Rust types in `crates/rook-core/src/plates.rs` unless noted. Names are proposals; shapes, rules, and behavior are the design. Weights are in the inventory's unit, at most two decimals (R2).

## PlateSettings (persisted, in `Settings.plates`)

| Field | Type | Rules |
| --- | --- | --- |
| `kg` | `PlateInventory` | Unit kg. Defaults (R12) when absent. |
| `lb` | `PlateInventory` | Unit lb. Defaults (R12) when absent. |
| `bar_choices` | map exercise ID → `BarChoice` | Keys reference a known user or bundled exercise (like `rest_defaults`). Omitted when empty. |

`Settings.plates` is omitted from JSON while it equals `PlateSettings::default()` and read as the default when absent (R4).

## PlateInventory

| Field | Type | Rules |
| --- | --- | --- |
| `plates` | list of `PlateCount` | 1–15 entries (R6); weights unique; stored in descending weight order. |
| `bars` | list of `Bar` | 1–10 entries; IDs unique. |
| `default_bar` | bar ID | Must name a bar in `bars`. |

## PlateCount

| Field | Type | Rules |
| --- | --- | --- |
| `weight` | number | 0.01–100, two decimals. |
| `count` | whole number | 0–50 plates owned (not pairs). Only `count / 2` pairs are usable. |

## Bar

| Field | Type | Rules |
| --- | --- | --- |
| `id` | string | `rook:bar-20-kg` and `rook:bar-45-lb` for defaults; UUID for added bars. |
| `name` | string | Trimmed, 1–40 characters. |
| `weight` | number | 0–100, two decimals. |

## BarChoice

| Field | Type | Rules |
| --- | --- | --- |
| `kg` | optional bar ID | Must name a bar in the kg inventory. |
| `lb` | optional bar ID | Must name a bar in the lb inventory. |

An entry with neither is removed. The bar used for an exercise in a unit is its choice, otherwise that unit's `default_bar` (FR-010).

## PlateLoading (computed, never stored)

| Field | Type | Meaning |
| --- | --- | --- |
| `target` | number | Requested total, rounded to two decimals in the unit. |
| `bar_weight` | number | Bar used. |
| `outcome` | `Reachable { per_side }` or `Unreachable { reason, below, above }` | `per_side` is the descending plate list (empty means the bar alone). |
| `reason` | `below_bar`, `beyond_inventory`, `no_combination` | Why the target can't be made (FR-006). |
| `below`, `above` | optional `LoadOption { total, per_side }` | Nearest reachable totals; `below` is absent only below the bar, `above` is absent when the target exceeds the maximum loadable total. |

An empty or zero target isn't a loading; the UI asks for a target instead (spec edge cases).

## State changes

| Operation | Effect | Failure |
| --- | --- | --- |
| Replace an inventory (unit, inventory) | Validates; writes `Settings.plates`; removes bar choices for that unit whose bar no longer exists; one transaction | Validation error; nothing changes |
| Choose a bar (exercise, unit, bar ID) | Sets `bar_choices[exercise][unit]`; choosing the default bar removes the unit's entry | Unknown exercise or bar; nothing changes |
| Merge exercises (#18) | Target keeps its bar choices; otherwise the smallest source ID's choices move to the target; sources' entries are removed; included in the merge fingerprint | As merge today |
| Restore a backup | Settings, including `plates`, replaced as a whole | As restore today |
| Older store or backup | Reads with `PlateSettings::default()` | As today |
