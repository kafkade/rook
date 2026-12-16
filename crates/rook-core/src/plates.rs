//! Plate inventories and the plate calculator (spec 003).
//!
//! Each weight unit keeps its own inventory: the plates owned, counted
//! individually and loaded in pairs, and named bars. A calculation never
//! converts between kg and lb: it works in integer hundredths of the
//! inventory's unit, the precision the app accepts and displays, so 0.25,
//! 1.25, and 2.5 sums are exact. The search tries the heaviest plates first
//! and backtracks when that fails, so it matches greedy loading whenever
//! greedy succeeds and reports a target unreachable only when no exact
//! combination exists.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    Equipment, MeasureType, ValidationError, WeightUnit, require, require_precision, validate_id,
};

/// Plate weights an inventory may list.
pub const MAX_PLATE_WEIGHTS: usize = 15;
/// Plates of one weight an inventory may hold.
pub const MAX_PLATE_COUNT: u32 = 50;
pub const MAX_BARS: usize = 10;
pub const MAX_BAR_NAME_CHARS: usize = 40;
/// The heaviest plate or bar, in its unit.
pub const MAX_PLATE_WEIGHT: f64 = 100.0;
/// Targets above this, in either unit, are beyond any inventory.
pub const MAX_PLATE_TARGET: f64 = 2_000.0;
pub const DEFAULT_KG_BAR_ID: &str = "rook:bar-20-kg";
pub const DEFAULT_LB_BAR_ID: &str = "rook:bar-45-lb";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlateCount {
    pub weight: f64,
    /// Plates owned, not pairs; an odd one is left over.
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    pub id: String,
    pub name: String,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlateInventory {
    /// Descending by weight, weights unique.
    pub plates: Vec<PlateCount>,
    pub bars: Vec<Bar>,
    pub default_bar: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lb: Option<String>,
}

impl BarChoice {
    fn get(&self, unit: WeightUnit) -> Option<&String> {
        match unit {
            WeightUnit::Kg => self.kg.as_ref(),
            WeightUnit::Lb => self.lb.as_ref(),
        }
    }

    fn slot(&mut self, unit: WeightUnit) -> &mut Option<String> {
        match unit {
            WeightUnit::Kg => &mut self.kg,
            WeightUnit::Lb => &mut self.lb,
        }
    }

    fn is_empty(&self) -> bool {
        self.kg.is_none() && self.lb.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlateSettings {
    #[serde(default = "PlateInventory::default_kg")]
    pub kg: PlateInventory,
    #[serde(default = "PlateInventory::default_lb")]
    pub lb: PlateInventory,
    /// The bar remembered per exercise ID and unit, when not the default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bar_choices: BTreeMap<String, BarChoice>,
}

impl Default for PlateSettings {
    fn default() -> Self {
        Self {
            kg: PlateInventory::default_kg(),
            lb: PlateInventory::default_lb(),
            bar_choices: BTreeMap::new(),
        }
    }
}

fn plates(pairs: &[(f64, u32)]) -> Vec<PlateCount> {
    pairs
        .iter()
        .map(|&(weight, count)| PlateCount { weight, count })
        .collect()
}

impl PlateInventory {
    /// A 20 kg bar; reaches every 2.5 kg step up to 405 kg.
    pub fn default_kg() -> Self {
        Self {
            plates: plates(&[
                (25.0, 8),
                (20.0, 4),
                (15.0, 2),
                (10.0, 4),
                (5.0, 4),
                (2.5, 4),
                (1.25, 4),
            ]),
            bars: vec![Bar {
                id: DEFAULT_KG_BAR_ID.into(),
                name: "Olympic bar".into(),
                weight: 20.0,
            }],
            default_bar: DEFAULT_KG_BAR_ID.into(),
        }
    }

    /// A 45 lb bar; reaches every 5 lb step up to 735 lb.
    pub fn default_lb() -> Self {
        Self {
            plates: plates(&[
                (45.0, 10),
                (35.0, 2),
                (25.0, 4),
                (10.0, 4),
                (5.0, 4),
                (2.5, 4),
            ]),
            bars: vec![Bar {
                id: DEFAULT_LB_BAR_ID.into(),
                name: "Olympic bar".into(),
                weight: 45.0,
            }],
            default_bar: DEFAULT_LB_BAR_ID.into(),
        }
    }

    pub fn bar(&self, id: &str) -> Option<&Bar> {
        self.bars.iter().find(|bar| bar.id == id)
    }

    /// The default bar; `None` only for an invalid inventory without bars.
    pub fn default_bar(&self) -> Option<&Bar> {
        self.bar(&self.default_bar).or(self.bars.first())
    }

    /// Sorts plates heaviest first and trims bar names, so equal inventories
    /// entered in any order store the same way.
    pub fn normalize(&mut self) {
        self.plates
            .sort_by(|left, right| right.weight.total_cmp(&left.weight));
        for bar in &mut self.bars {
            bar.name = bar.name.trim().to_owned();
        }
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        require(
            (1..=MAX_PLATE_WEIGHTS).contains(&self.plates.len()),
            &format!("List between 1 and {MAX_PLATE_WEIGHTS} plate weights."),
        )?;
        validate_plates(&self.plates)?;
        require(
            self.plates
                .windows(2)
                .all(|pair| pair[0].weight > pair[1].weight),
            "List plate weights from heaviest to lightest.",
        )?;
        require(
            (1..=MAX_BARS).contains(&self.bars.len()),
            &format!("Keep between 1 and {MAX_BARS} bars."),
        )?;
        let mut ids = HashSet::new();
        for bar in &self.bars {
            validate_bar_id(&bar.id)?;
            require(ids.insert(bar.id.as_str()), "Two bars share an identifier.")?;
            let chars = bar.name.chars().count();
            require(
                bar.name.trim() == bar.name && (1..=MAX_BAR_NAME_CHARS).contains(&chars),
                &format!("Bar names need between 1 and {MAX_BAR_NAME_CHARS} characters."),
            )?;
            validate_weight(bar.weight, 0.0, "Bar weight")?;
        }
        require(
            self.bar(&self.default_bar).is_some(),
            "The default bar must be one of the bars.",
        )
    }

    /// Plates per side for `target` on `bar_weight` with these plates.
    pub fn loading(&self, target: f64, bar_weight: f64) -> Result<PlateLoading, ValidationError> {
        plate_loading(target, bar_weight, &self.plates)
    }
}

fn validate_bar_id(id: &str) -> Result<(), ValidationError> {
    if id == DEFAULT_KG_BAR_ID || id == DEFAULT_LB_BAR_ID {
        Ok(())
    } else {
        validate_id(id)
    }
}

fn validate_weight(value: f64, minimum: f64, what: &str) -> Result<(), ValidationError> {
    require(
        value.is_finite() && value >= minimum && value <= MAX_PLATE_WEIGHT,
        &format!("{what} must be between {minimum} and {MAX_PLATE_WEIGHT}."),
    )?;
    require_precision(value)
}

fn validate_plates(plates: &[PlateCount]) -> Result<(), ValidationError> {
    require(
        plates.len() <= MAX_PLATE_WEIGHTS,
        &format!("List at most {MAX_PLATE_WEIGHTS} plate weights."),
    )?;
    let mut weights = HashSet::new();
    for plate in plates {
        validate_weight(plate.weight, 0.01, "Plate weight")?;
        require(
            plate.count <= MAX_PLATE_COUNT,
            &format!("Count at most {MAX_PLATE_COUNT} plates of one weight."),
        )?;
        require(
            weights.insert(hundredths(plate.weight)),
            "Each plate weight can be listed only once.",
        )?;
    }
    Ok(())
}

impl PlateSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn inventory(&self, unit: WeightUnit) -> &PlateInventory {
        match unit {
            WeightUnit::Kg => &self.kg,
            WeightUnit::Lb => &self.lb,
        }
    }

    /// The exercise's remembered bar for `unit`, otherwise the unit's default;
    /// `None` only for an invalid inventory without bars.
    pub fn bar_for(&self, exercise_id: &str, unit: WeightUnit) -> Option<&Bar> {
        let inventory = self.inventory(unit);
        self.bar_choices
            .get(exercise_id)
            .and_then(|choice| choice.get(unit))
            .and_then(|id| inventory.bar(id))
            .or_else(|| inventory.default_bar())
    }

    /// Validates inventories and that every bar choice names an existing bar;
    /// `known` checks that choices refer to an exercise in the catalog.
    pub fn validate(
        &self,
        known: impl Fn(&str) -> Result<(), ValidationError>,
    ) -> Result<(), ValidationError> {
        self.kg.validate()?;
        self.lb.validate()?;
        for (exercise_id, choice) in &self.bar_choices {
            known(exercise_id)?;
            require(!choice.is_empty(), "A bar choice names no bar.")?;
            for unit in [WeightUnit::Kg, WeightUnit::Lb] {
                if let Some(id) = choice.get(unit) {
                    require(
                        self.inventory(unit).bar(id).is_some(),
                        "A bar choice refers to a missing bar.",
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Replaces one unit's inventory; exercises whose remembered bar is gone
    /// fall back to the new default.
    pub fn replace_inventory(
        &mut self,
        unit: WeightUnit,
        mut inventory: PlateInventory,
    ) -> Result<(), ValidationError> {
        inventory.normalize();
        inventory.validate()?;
        for choice in self.bar_choices.values_mut() {
            let slot = choice.slot(unit);
            if slot
                .as_deref()
                .is_some_and(|id| inventory.bar(id).is_none())
            {
                *slot = None;
            }
        }
        self.bar_choices.retain(|_, choice| !choice.is_empty());
        match unit {
            WeightUnit::Kg => self.kg = inventory,
            WeightUnit::Lb => self.lb = inventory,
        }
        Ok(())
    }

    /// Remembers `bar_id` for the exercise in `unit`; the default bar needs no entry.
    pub fn choose_bar(
        &mut self,
        exercise_id: &str,
        unit: WeightUnit,
        bar_id: &str,
    ) -> Result<(), ValidationError> {
        let inventory = self.inventory(unit);
        require(
            inventory.bar(bar_id).is_some(),
            "That bar no longer exists.",
        )?;
        let is_default = inventory.default_bar == bar_id;
        let choice = self.bar_choices.entry(exercise_id.to_owned()).or_default();
        *choice.slot(unit) = (!is_default).then(|| bar_id.to_owned());
        if choice.is_empty() {
            self.bar_choices.remove(exercise_id);
        }
        Ok(())
    }
}

/// Whether a workout row with this performed measure and catalog equipment
/// offers the plate calculator: barbell or Smith machine weight × reps (D1).
pub fn offers_plate_calculator(measure: MeasureType, equipment: Option<Equipment>) -> bool {
    measure == MeasureType::WeightReps
        && matches!(
            equipment,
            Some(Equipment::Barbell | Equipment::SmithMachine)
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreachableReason {
    /// The target is lighter than the bar.
    BelowBar,
    /// The target exceeds what the bar and every usable pair can make.
    BeyondInventory,
    /// Within range, but no combination of pairs makes it exactly.
    NoCombination,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadOption {
    pub total: f64,
    /// Plates for one side, heaviest first; empty means the bar alone.
    pub per_side: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlateOutcome {
    Reachable {
        per_side: Vec<f64>,
    },
    Unreachable {
        reason: UnreachableReason,
        below: Option<LoadOption>,
        above: Option<LoadOption>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlateLoading {
    pub target: f64,
    pub bar_weight: f64,
    pub outcome: PlateOutcome,
}

fn hundredths(value: f64) -> i64 {
    (value * 100.0).round() as i64
}

fn units(value: i64) -> f64 {
    value as f64 / 100.0
}

/// Usable plates per side as (weight in hundredths, pairs), heaviest first.
struct Pairs(Vec<(i64, i64)>);

impl Pairs {
    fn new(plates: &[PlateCount]) -> Self {
        let mut pairs: Vec<(i64, i64)> = plates
            .iter()
            .filter(|plate| plate.count >= 2)
            .map(|plate| (hundredths(plate.weight), i64::from(plate.count / 2)))
            .collect();
        pairs.sort_by_key(|pair| std::cmp::Reverse(pair.0));
        Self(pairs)
    }

    fn capacity(&self) -> i64 {
        self.0.iter().map(|(weight, pairs)| weight * pairs).sum()
    }
}

/// A fixed-length set of bits.
#[derive(Clone)]
struct Bits {
    words: Vec<u64>,
    len: usize,
}

impl Bits {
    /// Holds only zero.
    fn only_zero(len: usize) -> Self {
        let mut bits = Self {
            words: vec![0; len.div_ceil(64)],
            len,
        };
        bits.words[0] = 1;
        bits
    }

    fn get(&self, index: usize) -> bool {
        index < self.len && self.words[index / 64] >> (index % 64) & 1 == 1
    }

    /// Adds `shift` to every member, keeping the existing members.
    fn add(&mut self, shift: usize) {
        let (word_shift, bit_shift) = (shift / 64, shift % 64);
        for index in (word_shift..self.words.len()).rev() {
            let source = index - word_shift;
            let mut moved = self.words[source] << bit_shift;
            if bit_shift > 0 && source > 0 {
                moved |= self.words[source - 1] >> (64 - bit_shift);
            }
            self.words[index] |= moved;
        }
        let spare = self.words.len() * 64 - self.len;
        if spare > 0
            && let Some(last) = self.words.last_mut()
        {
            *last &= u64::MAX >> spare;
        }
    }
}

/// Which per-side sums each suffix of the plates can make, in steps of the
/// plates' greatest common divisor. Pair counts are split into powers of two,
/// so building it costs a few bitwise passes per plate weight.
struct Reach<'a> {
    pairs: &'a Pairs,
    step: i64,
    /// `suffix[i]` holds the sums plates `i..` can make; the last is `{0}`.
    suffix: Vec<Bits>,
}

impl<'a> Reach<'a> {
    fn new(pairs: &'a Pairs) -> Self {
        let step = pairs
            .0
            .iter()
            .fold(0, |divisor, (weight, _)| gcd(divisor, *weight))
            .max(1);
        let len = (pairs.capacity() / step) as usize + 1;
        let mut suffix = vec![Bits::only_zero(len)];
        for &(weight, count) in pairs.0.iter().rev() {
            let mut bits = suffix.last().expect("seeded").clone();
            let (mut left, mut chunk) = (count, 1);
            while left > 0 {
                let take = chunk.min(left);
                bits.add((weight / step * take) as usize);
                left -= take;
                chunk *= 2;
            }
            suffix.push(bits);
        }
        suffix.reverse();
        Self {
            pairs,
            step,
            suffix,
        }
    }

    fn reachable(&self, side: i64) -> bool {
        side % self.step == 0 && self.suffix[0].get((side / self.step) as usize)
    }

    /// The heaviest-first exact decomposition of `side`: at each weight, the
    /// most pairs that still leave a remainder the lighter plates can make.
    /// This is greedy's answer whenever greedy succeeds.
    fn decompose(&self, side: i64) -> Option<Vec<i64>> {
        if !self.reachable(side) {
            return None;
        }
        let mut left = side;
        let mut taken = Vec::new();
        for (index, &(weight, available)) in self.pairs.0.iter().enumerate() {
            let count = (0..=available.min(left / weight)).rev().find(|count| {
                let rest = left - count * weight;
                self.suffix[index + 1].get((rest / self.step) as usize)
            })?;
            taken.extend(std::iter::repeat_n(weight, count as usize));
            left -= count * weight;
        }
        (left == 0).then_some(taken)
    }

    /// The nearest makeable per-side sums whose totals fall below and above
    /// `extra`, the target's load beyond the bar.
    fn nearest(&self, extra: i64) -> (Option<i64>, Option<i64>) {
        let sums = self.suffix[0].len;
        let side = |index: usize| index as i64 * self.step;
        let below = (0..sums)
            .rev()
            .find(|&index| self.suffix[0].get(index) && 2 * side(index) < extra)
            .map(side);
        let above = (0..sums)
            .find(|&index| self.suffix[0].get(index) && 2 * side(index) > extra)
            .map(side);
        (below, above)
    }
}

fn gcd(left: i64, right: i64) -> i64 {
    if right == 0 {
        left
    } else {
        gcd(right, left % right)
    }
}

fn option(bar: i64, per_side: Vec<i64>) -> LoadOption {
    let side: i64 = per_side.iter().sum();
    LoadOption {
        total: units(bar + 2 * side),
        per_side: per_side.into_iter().map(units).collect(),
    }
}

/// Plates per side for `target` on a `bar_weight` bar, all in one unit.
pub fn plate_loading(
    target: f64,
    bar_weight: f64,
    plates: &[PlateCount],
) -> Result<PlateLoading, ValidationError> {
    require(
        target.is_finite() && target >= 0.0,
        "Enter a weight of zero or more.",
    )?;
    require_precision(target)?;
    validate_weight(bar_weight, 0.0, "Bar weight")?;
    validate_plates(plates)?;
    let pairs = Pairs::new(plates);
    let bar = hundredths(bar_weight);
    let loading = |outcome| PlateLoading {
        target: units(hundredths(target)),
        bar_weight,
        outcome,
    };
    let maximum = || {
        let all: Vec<i64> = pairs
            .0
            .iter()
            .flat_map(|&(weight, count)| std::iter::repeat_n(weight, count as usize))
            .collect();
        option(bar, all)
    };
    if target > MAX_PLATE_TARGET {
        return Ok(loading(PlateOutcome::Unreachable {
            reason: UnreachableReason::BeyondInventory,
            below: Some(maximum()),
            above: None,
        }));
    }
    let wanted = hundredths(target);
    if wanted < bar {
        return Ok(loading(PlateOutcome::Unreachable {
            reason: UnreachableReason::BelowBar,
            below: None,
            above: Some(option(bar, Vec::new())),
        }));
    }
    let extra = wanted - bar;
    if extra > 2 * pairs.capacity() {
        return Ok(loading(PlateOutcome::Unreachable {
            reason: UnreachableReason::BeyondInventory,
            below: Some(maximum()),
            above: None,
        }));
    }
    let reach = Reach::new(&pairs);
    if extra % 2 == 0
        && let Some(per_side) = reach.decompose(extra / 2)
    {
        return Ok(loading(PlateOutcome::Reachable {
            per_side: per_side.into_iter().map(units).collect(),
        }));
    }
    let (below, above) = reach.nearest(extra);
    let near = |side: Option<i64>| {
        side.and_then(|side| reach.decompose(side))
            .map(|per_side| option(bar, per_side))
    };
    Ok(loading(PlateOutcome::Unreachable {
        reason: UnreachableReason::NoCombination,
        below: near(below),
        above: near(above),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display_load;

    fn kg() -> PlateInventory {
        PlateInventory::default_kg()
    }

    fn lb() -> PlateInventory {
        PlateInventory::default_lb()
    }

    fn inventory(pairs: &[(f64, u32)]) -> PlateInventory {
        PlateInventory {
            plates: plates(pairs),
            ..kg()
        }
    }

    fn side(inventory: &PlateInventory, target: f64, bar: f64) -> Option<Vec<f64>> {
        match inventory.loading(target, bar).expect("loading").outcome {
            PlateOutcome::Reachable { per_side } => Some(per_side),
            PlateOutcome::Unreachable { .. } => None,
        }
    }

    fn unreachable(
        inventory: &PlateInventory,
        target: f64,
        bar: f64,
    ) -> (UnreachableReason, Option<f64>, Option<f64>) {
        match inventory.loading(target, bar).expect("loading").outcome {
            PlateOutcome::Unreachable {
                reason,
                below,
                above,
            } => (
                reason,
                below.map(|option| option.total),
                above.map(|option| option.total),
            ),
            PlateOutcome::Reachable { per_side } => panic!("{target} loaded as {per_side:?}"),
        }
    }

    /// Greedy with inventory, for comparison: the heaviest usable pair first.
    fn greedy(inventory: &PlateInventory, target: f64, bar: f64) -> Option<Vec<f64>> {
        let mut left = hundredths(target) - hundredths(bar);
        if left < 0 || left % 2 != 0 {
            return None;
        }
        left /= 2;
        let mut taken = Vec::new();
        for (weight, pairs) in Pairs::new(&inventory.plates).0 {
            let count = pairs.min(left / weight);
            taken.extend(std::iter::repeat_n(units(weight), count as usize));
            left -= count * weight;
        }
        (left == 0).then_some(taken)
    }

    #[test]
    fn defaults_validate_and_match_the_documented_inventories() {
        let settings = PlateSettings::default();
        settings.validate(|_| Ok(())).expect("defaults validate");
        assert!(settings.is_default());
        assert_eq!(
            settings.bar_for("any", WeightUnit::Kg).expect("bar").weight,
            20.0
        );
        assert_eq!(
            settings.bar_for("any", WeightUnit::Lb).expect("bar").weight,
            45.0
        );
        let weights = |inventory: &PlateInventory| -> Vec<(f64, u32)> {
            inventory
                .plates
                .iter()
                .map(|plate| (plate.weight, plate.count))
                .collect()
        };
        assert_eq!(
            weights(&kg()),
            [
                (25.0, 8),
                (20.0, 4),
                (15.0, 2),
                (10.0, 4),
                (5.0, 4),
                (2.5, 4),
                (1.25, 4)
            ]
        );
        assert_eq!(
            weights(&lb()),
            [
                (45.0, 10),
                (35.0, 2),
                (25.0, 4),
                (10.0, 4),
                (5.0, 4),
                (2.5, 4)
            ]
        );
    }

    #[test]
    fn default_inventories_reach_every_standard_step() {
        let mut target = 20.0;
        while target <= 405.0 {
            assert!(side(&kg(), target, 20.0).is_some(), "{target} kg");
            target += 2.5;
        }
        let mut target = 45.0;
        while target <= 735.0 {
            assert!(side(&lb(), target, 45.0).is_some(), "{target} lb");
            target += 5.0;
        }
    }

    #[test]
    fn invalid_inventories_are_refused() {
        type Change = Box<dyn Fn(&mut PlateInventory)>;
        let cases: Vec<(&str, Change)> = vec![
            ("no plates", Box::new(|inventory| inventory.plates.clear())),
            (
                "too many plate weights",
                Box::new(|inventory| {
                    inventory.plates = (1..=16)
                        .rev()
                        .map(|weight| PlateCount {
                            weight: f64::from(weight),
                            count: 2,
                        })
                        .collect();
                }),
            ),
            (
                "zero weight",
                Box::new(|inventory| inventory.plates[6].weight = 0.0),
            ),
            (
                "negative weight",
                Box::new(|inventory| inventory.plates[6].weight = -1.0),
            ),
            (
                "too heavy",
                Box::new(|inventory| inventory.plates[0].weight = 100.5),
            ),
            (
                "three decimals",
                Box::new(|inventory| inventory.plates[6].weight = 1.125),
            ),
            (
                "too many plates",
                Box::new(|inventory| inventory.plates[0].count = 51),
            ),
            (
                "duplicate weight",
                Box::new(|inventory| inventory.plates[1].weight = 25.0),
            ),
            (
                "ascending order",
                Box::new(|inventory| inventory.plates.reverse()),
            ),
            ("no bars", Box::new(|inventory| inventory.bars.clear())),
            (
                "too many bars",
                Box::new(|inventory| {
                    inventory.bars.extend((0..10).map(|index| Bar {
                        id: crate::new_id(),
                        name: format!("Bar {index}"),
                        weight: 15.0,
                    }));
                }),
            ),
            (
                "blank bar name",
                Box::new(|inventory| inventory.bars[0].name = " ".into()),
            ),
            (
                "padded bar name",
                Box::new(|inventory| inventory.bars[0].name = " Bar".into()),
            ),
            (
                "long bar name",
                Box::new(|inventory| inventory.bars[0].name = "b".repeat(41)),
            ),
            (
                "heavy bar",
                Box::new(|inventory| inventory.bars[0].weight = 101.0),
            ),
            (
                "negative bar",
                Box::new(|inventory| inventory.bars[0].weight = -1.0),
            ),
            (
                "bar precision",
                Box::new(|inventory| inventory.bars[0].weight = 20.001),
            ),
            (
                "bar identifier",
                Box::new(|inventory| inventory.bars[0].id = "bar".into()),
            ),
            (
                "duplicate bar",
                Box::new(|inventory| {
                    let copy = inventory.bars[0].clone();
                    inventory.bars.push(copy);
                }),
            ),
            (
                "missing default",
                Box::new(|inventory| inventory.default_bar = crate::new_id()),
            ),
        ];
        for (name, change) in cases {
            let mut inventory = kg();
            change(&mut inventory);
            assert!(inventory.validate().is_err(), "{name} was accepted");
        }
        let mut allowed = kg();
        allowed.bars[0].weight = 0.0;
        allowed.plates[0].count = 0;
        allowed.plates[6].weight = 0.01;
        allowed
            .validate()
            .expect("zero bar, zero count, and 0.01 plates");
    }

    #[test]
    fn reachable_loads_are_heaviest_first_and_match_greedy() {
        let table: &[(&PlateInventory, f64, f64, &[f64])] = &[
            (&kg(), 20.0, 20.0, &[]),
            (&kg(), 60.0, 20.0, &[20.0]),
            (&kg(), 100.0, 20.0, &[25.0, 15.0]),
            (&kg(), 140.0, 20.0, &[25.0, 25.0, 10.0]),
            (&kg(), 142.5, 20.0, &[25.0, 25.0, 10.0, 1.25]),
            (&kg(), 22.5, 20.0, &[1.25]),
            (&kg(), 25.0, 20.0, &[2.5]),
            (&kg(), 47.5, 20.0, &[10.0, 2.5, 1.25]),
            (&kg(), 70.0, 20.0, &[25.0]),
            (&kg(), 180.0, 20.0, &[25.0, 25.0, 25.0, 5.0]),
            (&kg(), 220.0, 20.0, &[25.0, 25.0, 25.0, 25.0]),
            (&kg(), 300.0, 20.0, &[25.0, 25.0, 25.0, 25.0, 20.0, 20.0]),
            (
                &kg(),
                405.0,
                20.0,
                &[
                    25.0, 25.0, 25.0, 25.0, 20.0, 20.0, 15.0, 10.0, 10.0, 5.0, 5.0, 2.5, 2.5, 1.25,
                    1.25,
                ],
            ),
            (&kg(), 75.0, 15.0, &[25.0, 5.0]),
            (&kg(), 140.0, 15.0, &[25.0, 25.0, 10.0, 2.5]),
            (&kg(), 0.0, 0.0, &[]),
            (&lb(), 45.0, 45.0, &[]),
            (&lb(), 135.0, 45.0, &[45.0]),
            (&lb(), 225.0, 45.0, &[45.0, 45.0]),
            (&lb(), 315.0, 45.0, &[45.0, 45.0, 45.0]),
            (&lb(), 185.0, 45.0, &[45.0, 25.0]),
            (&lb(), 155.0, 45.0, &[45.0, 10.0]),
            (&lb(), 50.0, 45.0, &[2.5]),
            (&lb(), 115.0, 45.0, &[35.0]),
            (&lb(), 405.0, 45.0, &[45.0, 45.0, 45.0, 45.0]),
            (&lb(), 135.0, 35.0, &[45.0, 5.0]),
        ];
        for &(inventory, target, bar, expected) in table {
            let found = side(inventory, target, bar);
            assert_eq!(found.as_deref(), Some(expected), "{target} on {bar}");
            assert_eq!(
                found,
                greedy(inventory, target, bar),
                "{target} differs from greedy"
            );
            let side_sum: f64 = expected.iter().sum();
            assert_eq!(bar + 2.0 * side_sum, target);
        }
    }

    #[test]
    fn backtracking_finds_loads_greedy_misses() {
        let plates = inventory(&[(15.0, 2), (10.0, 4)]);
        assert_eq!(greedy(&plates, 60.0, 20.0), None);
        assert_eq!(side(&plates, 60.0, 20.0), Some(vec![10.0, 10.0]));
        let plates = inventory(&[(25.0, 2), (20.0, 4)]);
        assert_eq!(greedy(&plates, 100.0, 20.0), None);
        assert_eq!(side(&plates, 100.0, 20.0), Some(vec![20.0, 20.0]));
    }

    #[test]
    fn counts_are_never_exceeded_and_odd_plates_stay_unused() {
        let plates = inventory(&[(20.0, 3), (5.0, 4)]);
        assert_eq!(side(&plates, 70.0, 20.0), Some(vec![20.0, 5.0]));
        assert_eq!(
            side(&plates, 100.0, 20.0),
            None,
            "needs a second pair of 20s"
        );
        let plates = inventory(&[(25.0, 1), (10.0, 2)]);
        assert_eq!(side(&plates, 40.0, 20.0), Some(vec![10.0]));
        assert_eq!(side(&plates, 70.0, 20.0), None);
        for target in [60.0, 100.0, 140.0, 202.5, 300.0] {
            let per_side = side(&kg(), target, 20.0).expect("reachable");
            for plate in &kg().plates {
                let used = per_side
                    .iter()
                    .filter(|weight| **weight == plate.weight)
                    .count();
                assert!(
                    used as u32 * 2 <= plate.count,
                    "{target}: {} used {used}",
                    plate.weight
                );
            }
        }
    }

    #[test]
    fn identical_inputs_give_identical_loadings() {
        let first = kg().loading(141.0, 20.0).expect("loading");
        for _ in 0..5 {
            assert_eq!(kg().loading(141.0, 20.0).expect("loading"), first);
        }
    }

    #[test]
    fn fractional_plates_add_up_exactly() {
        let kg_small = inventory(&[(2.5, 2), (1.25, 2), (0.5, 2), (0.25, 2)]);
        assert_eq!(
            side(&kg_small, 29.0, 20.0),
            Some(vec![2.5, 1.25, 0.5, 0.25])
        );
        assert_eq!(side(&kg_small, 21.0, 20.0), Some(vec![0.5]));
        assert_eq!(side(&kg_small, 20.5, 20.0), Some(vec![0.25]));
        assert_eq!(side(&kg_small, 23.5, 20.0), Some(vec![1.25, 0.5]));
        let lb_small = PlateInventory {
            plates: plates(&[(2.5, 2), (1.25, 2), (0.5, 2), (0.25, 2)]),
            ..lb()
        };
        assert_eq!(
            side(&lb_small, 54.0, 45.0),
            Some(vec![2.5, 1.25, 0.5, 0.25])
        );
        assert_eq!(side(&lb_small, 45.5, 45.0), Some(vec![0.25]));
        for entered in [225.0, 227.5, 137.5, 46.25] {
            let stored = WeightUnit::Lb.to_kg(entered);
            let target = display_load(stored, WeightUnit::Lb);
            assert_eq!(target, entered);
            let total = |inventory: &PlateInventory| {
                inventory.loading(target, 45.0).expect("loading").target
            };
            assert_eq!(total(&lb_small), entered);
        }
        assert_eq!(
            side(
                &lb(),
                display_load(WeightUnit::Lb.to_kg(225.0), WeightUnit::Lb),
                45.0
            ),
            Some(vec![45.0, 45.0])
        );
    }

    #[test]
    fn invalid_targets_are_refused() {
        assert!(kg().loading(f64::NAN, 20.0).is_err());
        assert!(kg().loading(-5.0, 20.0).is_err());
        assert!(kg().loading(100.001, 20.0).is_err());
        assert!(kg().loading(100.0, f64::INFINITY).is_err());
        assert!(plate_loading(100.0, 20.0, &plates(&[(25.0, 2), (25.0, 2)])).is_err());
    }

    #[test]
    fn unreachable_targets_give_a_reason_and_the_nearest_loads() {
        type Row<'a> = (
            &'a PlateInventory,
            f64,
            f64,
            UnreachableReason,
            Option<f64>,
            Option<f64>,
        );
        use UnreachableReason::{BelowBar, BeyondInventory, NoCombination};
        let empty = inventory(&[(25.0, 0), (10.0, 1)]);
        let heavy = inventory(&[(20.0, 4)]);
        let table: &[Row] = &[
            (&kg(), 101.0, 20.0, NoCombination, Some(100.0), Some(102.5)),
            (&kg(), 141.0, 20.0, NoCombination, Some(140.0), Some(142.5)),
            (&kg(), 21.0, 20.0, NoCombination, Some(20.0), Some(22.5)),
            (&kg(), 20.01, 20.0, NoCombination, Some(20.0), Some(22.5)),
            (&kg(), 100.01, 20.0, NoCombination, Some(100.0), Some(102.5)),
            (&kg(), 404.0, 20.0, NoCombination, Some(402.5), Some(405.0)),
            (&kg(), 10.0, 20.0, BelowBar, None, Some(20.0)),
            (&kg(), 0.0, 20.0, BelowBar, None, Some(20.0)),
            (&kg(), 19.99, 20.0, BelowBar, None, Some(20.0)),
            (&kg(), 407.5, 20.0, BeyondInventory, Some(405.0), None),
            (&kg(), 2_000.5, 20.0, BeyondInventory, Some(405.0), None),
            (&kg(), 73.0, 15.0, NoCombination, Some(72.5), Some(75.0)),
            (&lb(), 232.0, 45.0, NoCombination, Some(230.0), Some(235.0)),
            (&lb(), 137.0, 45.0, NoCombination, Some(135.0), Some(140.0)),
            (&lb(), 40.0, 45.0, BelowBar, None, Some(45.0)),
            (&lb(), 740.0, 45.0, BeyondInventory, Some(735.0), None),
            (&lb(), 46.0, 45.0, NoCombination, Some(45.0), Some(50.0)),
            (&empty, 40.0, 20.0, BeyondInventory, Some(20.0), None),
            (&heavy, 50.0, 20.0, NoCombination, Some(20.0), Some(60.0)),
            (&heavy, 90.0, 20.0, NoCombination, Some(60.0), Some(100.0)),
            (&heavy, 120.0, 20.0, BeyondInventory, Some(100.0), None),
        ];
        assert_eq!(
            side(&empty, 20.0, 20.0),
            Some(vec![]),
            "the bar alone needs no plates"
        );
        for &(inventory, target, bar, reason, below, above) in table {
            assert_eq!(
                unreachable(inventory, target, bar),
                (reason, below, above),
                "{target} on {bar}"
            );
        }
        let loading = kg().loading(101.0, 20.0).expect("loading");
        let PlateOutcome::Unreachable {
            below: Some(below),
            above: Some(above),
            ..
        } = loading.outcome
        else {
            panic!("101 kg should be unreachable");
        };
        assert_eq!(below.per_side, [25.0, 15.0]);
        assert_eq!(above.per_side, [25.0, 15.0, 1.25]);
    }

    #[test]
    fn large_inventories_stay_bounded() {
        let mut plates_owned: Vec<PlateCount> = (1..=15)
            .rev()
            .map(|index| PlateCount {
                weight: f64::from(index) * 6.66,
                count: 50,
            })
            .collect();
        plates_owned[14].weight = 0.01;
        let inventory = PlateInventory {
            plates: plates_owned,
            ..kg()
        };
        inventory.validate().expect("limits are valid");
        let started = std::time::Instant::now();
        for target in [1_999.99, 1_234.57, 20.03] {
            inventory.loading(target, 20.0).expect("loading");
        }
        assert!(
            started.elapsed().as_secs() < 2,
            "took {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn only_barbell_and_smith_machine_weight_reps_offer_plates() {
        assert!(offers_plate_calculator(
            MeasureType::WeightReps,
            Some(Equipment::Barbell)
        ));
        assert!(offers_plate_calculator(
            MeasureType::WeightReps,
            Some(Equipment::SmithMachine)
        ));
        for equipment in [
            None,
            Some(Equipment::Dumbbell),
            Some(Equipment::Kettlebell),
            Some(Equipment::Machine),
            Some(Equipment::Cable),
            Some(Equipment::Bodyweight),
            Some(Equipment::Band),
            Some(Equipment::Other),
        ] {
            assert!(!offers_plate_calculator(MeasureType::WeightReps, equipment));
        }
        for measure in [
            MeasureType::BodyweightReps,
            MeasureType::Reps,
            MeasureType::Duration,
            MeasureType::Distance,
            MeasureType::DistanceDuration,
        ] {
            assert!(!offers_plate_calculator(measure, Some(Equipment::Barbell)));
        }
    }

    #[test]
    fn replacing_an_inventory_prunes_choices_for_removed_bars() {
        let technique = Bar {
            id: crate::new_id(),
            name: "Technique bar".into(),
            weight: 15.0,
        };
        let mut settings = PlateSettings::default();
        let mut with_bar = kg();
        with_bar.bars.push(technique.clone());
        with_bar.plates.reverse();
        settings
            .replace_inventory(WeightUnit::Kg, with_bar)
            .expect("normalized and valid");
        assert_eq!(settings.kg.plates[0].weight, 25.0, "stored heaviest first");
        settings
            .choose_bar("squat", WeightUnit::Kg, &technique.id)
            .expect("choose");
        settings
            .choose_bar("squat", WeightUnit::Lb, DEFAULT_LB_BAR_ID)
            .expect("default needs no entry");
        assert_eq!(
            settings.bar_for("squat", WeightUnit::Kg).expect("bar"),
            &technique
        );
        assert_eq!(
            settings
                .bar_for("bench", WeightUnit::Kg)
                .expect("bar")
                .weight,
            20.0
        );
        assert_eq!(settings.bar_choices["squat"].lb, None);
        settings
            .replace_inventory(WeightUnit::Lb, lb())
            .expect("lb unchanged");
        assert_eq!(
            settings.bar_for("squat", WeightUnit::Kg).expect("bar"),
            &technique,
            "other unit untouched"
        );
        settings
            .replace_inventory(WeightUnit::Kg, kg())
            .expect("bar removed");
        assert!(
            settings.bar_choices.is_empty(),
            "choice for the removed bar is gone"
        );
        assert_eq!(
            settings
                .bar_for("squat", WeightUnit::Kg)
                .expect("bar")
                .weight,
            20.0
        );
        assert!(
            settings
                .choose_bar("squat", WeightUnit::Kg, &technique.id)
                .is_err()
        );
        let mut invalid = kg();
        invalid.plates.clear();
        assert!(settings.replace_inventory(WeightUnit::Kg, invalid).is_err());
        assert_eq!(
            settings,
            PlateSettings::default(),
            "a rejected change leaves settings"
        );
    }

    #[test]
    fn choosing_the_default_bar_clears_the_choice() {
        let technique = Bar {
            id: crate::new_id(),
            name: "Technique bar".into(),
            weight: 15.0,
        };
        let mut settings = PlateSettings::default();
        let mut with_bar = kg();
        with_bar.bars.push(technique.clone());
        settings
            .replace_inventory(WeightUnit::Kg, with_bar)
            .expect("valid");
        settings
            .choose_bar("squat", WeightUnit::Kg, &technique.id)
            .expect("choose");
        assert_eq!(
            settings.bar_choices["squat"].kg.as_deref(),
            Some(technique.id.as_str())
        );
        settings
            .choose_bar("squat", WeightUnit::Kg, DEFAULT_KG_BAR_ID)
            .expect("default");
        assert!(settings.bar_choices.is_empty());
        let choice = |kg: Option<&str>| BarChoice {
            kg: kg.map(Into::into),
            lb: None,
        };
        settings.bar_choices.insert("squat".into(), choice(None));
        assert!(
            settings.validate(|_| Ok(())).is_err(),
            "an empty choice is invalid"
        );
        settings
            .bar_choices
            .insert("squat".into(), choice(Some(DEFAULT_LB_BAR_ID)));
        assert!(
            settings.validate(|_| Ok(())).is_err(),
            "a kg choice must name a kg bar"
        );
        settings
            .bar_choices
            .insert("squat".into(), choice(Some(&technique.id)));
        settings.validate(|_| Ok(())).expect("valid choice");
        assert!(
            settings
                .validate(|_| Err(ValidationError("missing".into())))
                .is_err(),
            "choices must name known exercises"
        );
    }

    #[test]
    fn plate_settings_are_omitted_while_default() {
        let json = serde_json::to_string(&PlateSettings::default()).expect("json");
        let parsed: PlateSettings = serde_json::from_str("{}").expect("absent fields default");
        assert_eq!(parsed, PlateSettings::default());
        assert!(!json.contains("bar_choices"));
    }
}
