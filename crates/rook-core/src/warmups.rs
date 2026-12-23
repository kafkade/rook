//! Warm-up sets toward a working weight (spec 004).
//!
//! One scheme of steps, each the empty bar or a percentage of the target,
//! applies to every barbell and Smith machine exercise. Each step's load is
//! rounded to the nearest total the exercise's bar and plate inventory can
//! make (the plate calculator, spec 003), so a generated row always shows a
//! loading the lifter can build. Generated sets carry a mark so they can be
//! replaced and kept out of set matching between sessions (spec 004, D2).

use serde::{Deserialize, Serialize};

use crate::{
    Exercise, MAX_SETS, PlateInventory, PlateOutcome, SetKind, Settings, ValidationError,
    WeightUnit, Workout, WorkoutSet, display_load, offers_plate_calculator, require,
};

pub const MAX_WARMUP_STEPS: usize = 8;
pub const MIN_WARMUP_PERCENT: u8 = 5;
pub const MAX_WARMUP_PERCENT: u8 = 95;
pub const WARMUP_PERCENT_STEP: u8 = 5;
pub const MAX_WARMUP_REPS: u32 = 20;

/// One step: the empty bar (`percent` is `None`) or a percentage of the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarmupStep {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<u8>,
    pub reps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarmupScheme {
    pub steps: Vec<WarmupStep>,
}

impl Default for WarmupScheme {
    /// Bar × 10, 40% × 5, 60% × 3, 80% × 2 (spec 004, FR-012).
    fn default() -> Self {
        let step = |percent, reps| WarmupStep { percent, reps };
        Self {
            steps: vec![
                step(None, 10),
                step(Some(40), 5),
                step(Some(60), 3),
                step(Some(80), 2),
            ],
        }
    }
}

impl WarmupScheme {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        require(
            (1..=MAX_WARMUP_STEPS).contains(&self.steps.len()),
            &format!("A warm-up scheme needs between 1 and {MAX_WARMUP_STEPS} steps."),
        )?;
        let mut last: Option<u8> = None;
        for step in &self.steps {
            require(
                (1..=MAX_WARMUP_REPS).contains(&step.reps),
                &format!("Warm-up reps must be between 1 and {MAX_WARMUP_REPS}."),
            )?;
            match step.percent {
                None => require(
                    last.is_none(),
                    "Put empty-bar steps before percentage steps.",
                )?,
                Some(percent) => {
                    require(
                        (MIN_WARMUP_PERCENT..=MAX_WARMUP_PERCENT).contains(&percent)
                            && percent % WARMUP_PERCENT_STEP == 0,
                        &format!(
                            "Warm-up percentages must be between {MIN_WARMUP_PERCENT}% and \
                             {MAX_WARMUP_PERCENT}% in steps of {WARMUP_PERCENT_STEP}."
                        ),
                    )?;
                    require(
                        last.is_none_or(|before| percent > before),
                        "Warm-up percentages must rise from step to step.",
                    )?;
                    last = Some(percent);
                }
            }
        }
        Ok(())
    }
}

/// A set's load as the row holds it: canonical kilograms, the entered unit, and its kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarmupSource {
    pub weight_kg: f64,
    pub unit: Option<WeightUnit>,
    pub kind: SetKind,
}

impl From<&WorkoutSet> for WarmupSource {
    fn from(set: &WorkoutSet) -> Self {
        Self {
            weight_kg: set.weight_kg,
            unit: set.weight_unit,
            kind: set.kind,
        }
    }
}

/// The working weight warm-ups lead to, in its entered unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarmupTarget {
    pub value: f64,
    pub unit: WeightUnit,
}

/// The heaviest positive load among sets that aren't warm-ups, compared in
/// kilograms; ties keep the first. A set without an entered unit uses
/// `default_unit`, as rows do.
pub fn warmup_target(
    sets: impl IntoIterator<Item = WarmupSource>,
    default_unit: WeightUnit,
) -> Option<WarmupTarget> {
    let mut best: Option<WarmupSource> = None;
    for set in sets {
        if set.kind == SetKind::Warmup || !(set.weight_kg.is_finite() && set.weight_kg > 0.0) {
            continue;
        }
        if best.is_none_or(|best| set.weight_kg > best.weight_kg) {
            best = Some(set);
        }
    }
    best.map(|set| {
        let unit = set.unit.unwrap_or(default_unit);
        WarmupTarget {
            value: display_load(set.weight_kg, unit),
            unit,
        }
    })
}

/// One generated warm-up: a load in the target's unit and its reps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarmupLoad {
    pub weight: f64,
    pub reps: u32,
}

fn hundredths(value: f64) -> i64 {
    (value * 100.0).round() as i64
}

fn units(value: i64) -> f64 {
    value as f64 / 100.0
}

fn unit_label(unit: WeightUnit) -> &'static str {
    match unit {
        WeightUnit::Kg => "kg",
        WeightUnit::Lb => "lb",
    }
}

/// The load the plates make that is nearest to `raw`, ties to the lighter.
fn nearest_load(
    inventory: &PlateInventory,
    raw: f64,
    bar_weight: f64,
) -> Result<i64, ValidationError> {
    let loading = inventory.loading(raw, bar_weight)?;
    let wanted = hundredths(loading.target);
    match loading.outcome {
        PlateOutcome::Reachable { .. } => Ok(wanted),
        PlateOutcome::Unreachable { below, above, .. } => {
            let below = below.map(|option| hundredths(option.total));
            let above = above.map(|option| hundredths(option.total));
            match (below, above) {
                (Some(below), Some(above)) => Ok(if wanted - below <= above - wanted {
                    below
                } else {
                    above
                }),
                (Some(load), None) | (None, Some(load)) => Ok(load),
                (None, None) => Err(ValidationError(
                    "Your bar and plates can't make a warm-up load.".into(),
                )),
            }
        }
    }
}

/// The warm-up loads for `target` (research R4): each step rounded to the
/// nearest load the bar and plates make; loads not lighter than the target
/// are dropped, and a percentage step that repeats the previous load is
/// skipped. Fails when nothing remains.
pub fn warmup_loads(
    target: WarmupTarget,
    bar_weight: f64,
    inventory: &PlateInventory,
    scheme: &WarmupScheme,
) -> Result<Vec<WarmupLoad>, ValidationError> {
    let target_hundredths = hundredths(target.value);
    let bar = hundredths(bar_weight);
    let mut loads = Vec::with_capacity(scheme.steps.len());
    let mut last: Option<i64> = None;
    for step in &scheme.steps {
        let load = match step.percent {
            None => bar,
            Some(percent) => {
                // Hundredths first: the plate calculation accepts two decimals.
                let raw = units(hundredths(target.value * f64::from(percent) / 100.0));
                nearest_load(inventory, raw, bar_weight)?
            }
        };
        if load >= target_hundredths || (step.percent.is_some() && last == Some(load)) {
            continue;
        }
        loads.push(WarmupLoad {
            weight: units(load),
            reps: step.reps,
        });
        last = Some(load);
    }
    require(
        !loads.is_empty(),
        &format!(
            "Nothing in your warm-up scheme is lighter than {} {}.",
            target.value,
            unit_label(target.unit)
        ),
    )?;
    Ok(loads)
}

impl Workout {
    /// Replaces the row's incomplete generated warm-ups with new ones for its
    /// current target, inserted before its first set that isn't a warm-up
    /// (research R7). Computes everything before changing the row, so a
    /// failure changes nothing. Returns the number of sets added.
    pub fn add_warmups(
        &mut self,
        workout_exercise_id: &str,
        exercise: &Exercise,
        settings: &Settings,
    ) -> Result<u32, ValidationError> {
        require(
            self.finished_ms.is_none(),
            "Warm-ups can only be added to the active workout.",
        )?;
        let row = self
            .exercises
            .iter_mut()
            .find(|row| row.id == workout_exercise_id)
            .ok_or_else(|| ValidationError("The exercise no longer exists.".into()))?;
        require(
            row.exercise_id == exercise.id
                && offers_plate_calculator(row.measure, exercise.equipment),
            "Warm-ups are available for barbell and Smith machine exercises.",
        )?;
        let target = warmup_target(row.sets.iter().map(WarmupSource::from), settings.unit)
            .ok_or_else(|| ValidationError("Enter a working weight first.".into()))?;
        let bar = settings
            .plates
            .bar_for(&row.exercise_id, target.unit)
            .ok_or_else(|| ValidationError("Add a bar first.".into()))?;
        let loads = warmup_loads(
            target,
            bar.weight,
            settings.plates.inventory(target.unit),
            &settings.warmups,
        )?;
        let mut sets: Vec<WorkoutSet> = row
            .sets
            .iter()
            .filter(|set| !(set.generated && !set.completed))
            .cloned()
            .collect();
        require(
            sets.len() + loads.len() <= MAX_SETS as usize,
            &format!("This exercise would have more than {MAX_SETS} sets."),
        )?;
        let at = sets
            .iter()
            .position(|set| set.kind != SetKind::Warmup)
            .unwrap_or(sets.len());
        let generated = loads.iter().map(|load| {
            let mut set =
                WorkoutSet::new(target.unit.to_kg(load.weight), load.reps, SetKind::Warmup);
            set.weight_unit = Some(target.unit);
            set.generated = true;
            set
        });
        sets.splice(at..at, generated);
        row.sets = sets;
        self.forget_removed_rest_set();
        Ok(loads.len() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Equipment, MeasureType, PlateLoading, WorkoutExercise, catalog, new_id};

    const SQUAT: &str = "rook:barbell-back-squat";

    type Steps = (Option<u8>, u32);

    fn step(percent: Option<u8>, reps: u32) -> WarmupStep {
        WarmupStep { percent, reps }
    }

    fn scheme(steps: &[(Option<u8>, u32)]) -> WarmupScheme {
        WarmupScheme {
            steps: steps.iter().map(|&(p, r)| step(p, r)).collect(),
        }
    }

    fn target(value: f64, unit: WeightUnit) -> WarmupTarget {
        WarmupTarget { value, unit }
    }

    fn loads(list: &[WarmupLoad]) -> Vec<(f64, u32)> {
        list.iter().map(|load| (load.weight, load.reps)).collect()
    }

    fn kg_loads(value: f64, scheme: &WarmupScheme) -> Vec<(f64, u32)> {
        let inventory = PlateInventory::default_kg();
        loads(
            &warmup_loads(target(value, WeightUnit::Kg), 20.0, &inventory, scheme).expect("loads"),
        )
    }

    fn reachable(inventory: &PlateInventory, total: f64, bar: f64) -> bool {
        matches!(
            inventory.loading(total, bar),
            Ok(PlateLoading {
                outcome: PlateOutcome::Reachable { .. },
                ..
            })
        )
    }

    #[test]
    fn the_default_scheme_matches_the_spec_and_validates() {
        let default = WarmupScheme::default();
        assert_eq!(
            default,
            scheme(&[(None, 10), (Some(40), 5), (Some(60), 3), (Some(80), 2)])
        );
        assert!(default.validate().is_ok());
        assert!(default.is_default());
        assert!(!scheme(&[(None, 5)]).is_default());
    }

    #[test]
    fn invalid_schemes_are_refused() {
        let cases: &[(&[Steps], &str)] = &[
            (&[], "between 1 and 8 steps"),
            (&[(None, 5); 9], "between 1 and 8 steps"),
            (&[(None, 0)], "reps must be between 1 and 20"),
            (&[(Some(40), 21)], "reps must be between 1 and 20"),
            (&[(Some(0), 5)], "between 5% and 95%"),
            (&[(Some(42), 5)], "between 5% and 95%"),
            (&[(Some(100), 5)], "between 5% and 95%"),
            (&[(Some(40), 5), (None, 5)], "empty-bar steps before"),
            (&[(Some(60), 5), (Some(60), 3)], "must rise"),
            (&[(Some(60), 5), (Some(40), 3)], "must rise"),
        ];
        for (steps, message) in cases {
            let error = scheme(steps).validate().expect_err("refused");
            assert!(error.0.contains(message), "{steps:?}: {}", error.0);
        }
        assert!(
            scheme(&[(None, 5), (None, 5), (Some(5), 1), (Some(95), 20)])
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn the_target_is_the_heaviest_set_that_is_not_a_warm_up() {
        let source = |kg: f64, unit: Option<WeightUnit>, kind| WarmupSource {
            weight_kg: kg,
            unit,
            kind,
        };
        let kg = Some(WeightUnit::Kg);
        let lb = Some(WeightUnit::Lb);
        let pick = |sets: Vec<WarmupSource>| warmup_target(sets, WeightUnit::Kg);
        assert_eq!(
            pick(vec![
                source(60.0, kg, SetKind::Warmup),
                source(140.0, kg, SetKind::Working),
                source(150.0, kg, SetKind::Warmup),
                source(120.0, kg, SetKind::Drop),
            ]),
            Some(target(140.0, WeightUnit::Kg))
        );
        // Mixed units compare in kilograms and keep the winner's unit.
        assert_eq!(
            pick(vec![
                source(100.0, kg, SetKind::Working),
                source(WeightUnit::Lb.to_kg(225.0), lb, SetKind::Failure),
            ]),
            Some(target(225.0, WeightUnit::Lb))
        );
        // Ties keep the first; no entered unit uses the settings unit.
        assert_eq!(
            warmup_target(
                vec![
                    source(WeightUnit::Lb.to_kg(135.0), None, SetKind::Working),
                    source(WeightUnit::Lb.to_kg(135.0), kg, SetKind::Working),
                ],
                WeightUnit::Lb
            ),
            Some(target(135.0, WeightUnit::Lb))
        );
        assert_eq!(pick(vec![]), None);
        assert_eq!(pick(vec![source(0.0, kg, SetKind::Working)]), None);
        assert_eq!(pick(vec![source(80.0, kg, SetKind::Warmup)]), None);
        assert_eq!(pick(vec![source(f64::NAN, kg, SetKind::Working)]), None);
    }

    #[test]
    fn steps_round_to_the_nearest_load_the_plates_make() {
        let default = WarmupScheme::default();
        // Spec 004 examples; 56 → 55, 84 → 85, 112 → 112.5 by nearest load.
        assert_eq!(
            kg_loads(100.0, &default),
            [(20.0, 10), (40.0, 5), (60.0, 3), (80.0, 2)]
        );
        assert_eq!(
            kg_loads(140.0, &default),
            [(20.0, 10), (55.0, 5), (85.0, 3), (112.5, 2)]
        );
        // Light targets: 40% and 60% round to the bar and are skipped.
        assert_eq!(kg_loads(30.0, &default), [(20.0, 10), (25.0, 2)]);
        assert_eq!(kg_loads(22.5, &default), [(20.0, 10)]);
        let lb = PlateInventory::default_lb();
        assert_eq!(
            loads(&warmup_loads(target(225.0, WeightUnit::Lb), 45.0, &lb, &default).expect("lb")),
            [(45.0, 10), (90.0, 5), (135.0, 3), (180.0, 2)]
        );
        // The raw load is rounded to hundredths first (35.875 → 35.88 → 35).
        assert_eq!(
            kg_loads(102.5, &scheme(&[(None, 5), (Some(35), 5)])),
            [(20.0, 5), (35.0, 5)]
        );
        // Below the bar becomes the bar.
        assert_eq!(kg_loads(100.0, &scheme(&[(Some(10), 5)])), [(20.0, 5)]);
        // Repeated empty-bar steps are kept (User Story 3).
        assert_eq!(
            kg_loads(
                100.0,
                &scheme(&[
                    (None, 5),
                    (None, 5),
                    (Some(50), 5),
                    (Some(70), 3),
                    (Some(85), 1)
                ])
            ),
            [(20.0, 5), (20.0, 5), (50.0, 5), (70.0, 3), (85.0, 1)]
        );
        // A custom bar.
        let inventory = PlateInventory::default_kg();
        assert_eq!(
            loads(
                &warmup_loads(target(100.0, WeightUnit::Kg), 15.0, &inventory, &default)
                    .expect("15 kg bar")
            ),
            [(15.0, 10), (40.0, 5), (60.0, 3), (80.0, 2)]
        );
    }

    #[test]
    fn ties_round_lighter_and_loads_at_the_target_are_dropped() {
        // Without 1.25 kg plates, totals step by 5 kg: 42.5 ties 40 and 45.
        let mut coarse = PlateInventory::default_kg();
        coarse.plates.retain(|plate| plate.weight > 2.0);
        let half = scheme(&[(Some(50), 5)]);
        assert_eq!(
            loads(&warmup_loads(target(85.0, WeightUnit::Kg), 20.0, &coarse, &half).expect("tie")),
            [(40.0, 5)]
        );
        // 95% of 22.5 rounds to 22.5, which is the target: nothing remains.
        let error = warmup_loads(
            target(22.5, WeightUnit::Kg),
            20.0,
            &PlateInventory::default_kg(),
            &scheme(&[(Some(95), 1)]),
        )
        .expect_err("nothing lighter");
        assert!(error.0.contains("lighter than 22.5 kg"), "{}", error.0);
        // A target equal to the bar adds nothing, even with a bar step.
        assert!(
            warmup_loads(
                target(20.0, WeightUnit::Kg),
                20.0,
                &PlateInventory::default_kg(),
                &WarmupScheme::default()
            )
            .is_err()
        );
    }

    #[test]
    fn every_generated_load_is_reachable_lighter_and_ascending() {
        let mut targets: Vec<(WarmupTarget, f64, PlateInventory)> = Vec::new();
        let kg = PlateInventory::default_kg();
        let lb = PlateInventory::default_lb();
        let mut coarse = PlateInventory::default_kg();
        coarse.plates.retain(|plate| plate.weight > 2.0);
        let mut no_25 = PlateInventory::default_kg();
        no_25.plates.retain(|plate| plate.weight != 25.0);
        for step in 0..30 {
            let value = 25.0 + f64::from(step) * 8.75;
            targets.push((target(value, WeightUnit::Kg), 20.0, kg.clone()));
            targets.push((target(value, WeightUnit::Kg), 15.0, coarse.clone()));
            targets.push((target(value + 1.0, WeightUnit::Kg), 20.0, no_25.clone()));
        }
        for step in 0..20 {
            let value = 50.0 + f64::from(step) * 22.5;
            targets.push((target(value, WeightUnit::Lb), 45.0, lb.clone()));
            targets.push((target(value, WeightUnit::Lb), 35.0, lb.clone()));
        }
        let schemes = [
            WarmupScheme::default(),
            scheme(&[
                (None, 5),
                (None, 5),
                (Some(50), 5),
                (Some(70), 3),
                (Some(85), 1),
            ]),
            scheme(&[(Some(45), 8), (Some(65), 5), (Some(80), 3), (Some(90), 1)]),
        ];
        assert!(targets.len() >= 40);
        let mut checked = 0;
        for (target, bar, inventory) in &targets {
            for scheme in &schemes {
                let Ok(list) = warmup_loads(*target, *bar, inventory, scheme) else {
                    assert!(target.value <= bar + 5.0, "only very light targets fail");
                    continue;
                };
                for (index, load) in list.iter().enumerate() {
                    assert!(
                        reachable(inventory, load.weight, *bar),
                        "{target:?} {load:?}"
                    );
                    assert!(load.weight < target.value && load.weight >= *bar);
                    if index > 0 {
                        assert!(load.weight >= list[index - 1].weight, "ascending");
                    }
                }
                checked += 1;
            }
        }
        assert!(checked >= 300, "{checked}");
    }

    fn squat() -> Exercise {
        catalog(&[])
            .expect("catalog")
            .into_iter()
            .find(|exercise| exercise.id == SQUAT)
            .expect("squat")
    }

    fn set(kg: f64, kind: SetKind, completed: bool) -> WorkoutSet {
        WorkoutSet {
            completed,
            weight_unit: Some(WeightUnit::Kg),
            ..WorkoutSet::new(kg, 5, kind)
        }
    }

    fn workout(exercise: &Exercise, sets: Vec<WorkoutSet>) -> Workout {
        let mut workout = Workout::empty("Synthetic", 1_700_000_000_000).expect("workout");
        workout.exercises.push(WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: exercise.id.clone(),
            name: exercise.name.clone(),
            rest_seconds: 120,
            sets,
            note: None,
            measure: exercise.measure,
        });
        workout
    }

    fn summary(workout: &Workout) -> Vec<(f64, SetKind, bool, bool)> {
        workout.exercises[0]
            .sets
            .iter()
            .map(|set| (set.weight_kg, set.kind, set.generated, set.completed))
            .collect()
    }

    #[test]
    fn warm_ups_go_before_the_first_working_set_and_redo_replaces_only_incomplete_ones() {
        use SetKind::{Warmup as W, Working as K};
        let squat = squat();
        let settings = Settings::default();
        let mut workout = workout(
            &squat,
            vec![
                set(60.0, W, true),
                set(140.0, K, false),
                set(140.0, K, false),
                set(140.0, K, false),
            ],
        );
        workout.rest_end_ms = Some(1_700_000_100_000);
        let row = workout.exercises[0].id.clone();
        assert_eq!(
            workout.add_warmups(&row, &squat, &settings).expect("add"),
            4
        );
        assert_eq!(
            summary(&workout),
            [
                (60.0, W, false, true),
                (20.0, W, true, false),
                (55.0, W, true, false),
                (85.0, W, true, false),
                (112.5, W, true, false),
                (140.0, K, false, false),
                (140.0, K, false, false),
                (140.0, K, false, false),
            ]
        );
        let generated = &workout.exercises[0].sets[1..5];
        assert!(
            generated
                .iter()
                .all(|set| set.weight_unit == Some(WeightUnit::Kg)
                    && set.effort.is_none()
                    && set.note.is_none())
        );
        assert_eq!(
            generated.iter().map(|set| set.reps).collect::<Vec<_>>(),
            [10, 5, 3, 2]
        );
        assert_eq!(
            workout.rest_end_ms,
            Some(1_700_000_100_000),
            "rest unchanged"
        );
        assert!(workout.validate().is_ok());

        // Complete the bar set, lighten the working sets, and redo.
        workout.exercises[0].sets[1].completed = true;
        for set in &mut workout.exercises[0].sets[5..] {
            set.weight_kg = 100.0;
        }
        assert_eq!(
            workout.add_warmups(&row, &squat, &settings).expect("redo"),
            4
        );
        assert_eq!(
            summary(&workout),
            [
                (60.0, W, false, true),
                (20.0, W, true, true),
                (20.0, W, true, false),
                (40.0, W, true, false),
                (60.0, W, true, false),
                (80.0, W, true, false),
                (100.0, K, false, false),
                (100.0, K, false, false),
                (100.0, K, false, false),
            ]
        );
    }

    #[test]
    fn warm_ups_use_the_entered_unit_and_the_chosen_bar() {
        let squat = squat();
        let mut settings = Settings::default();
        let mut lb = PlateInventory::default_lb();
        let bar_id = new_id();
        lb.bars.push(crate::Bar {
            id: bar_id.clone(),
            name: "Synthetic 35".into(),
            weight: 35.0,
        });
        settings
            .plates
            .replace_inventory(WeightUnit::Lb, lb)
            .expect("inventory");
        settings
            .plates
            .choose_bar(SQUAT, WeightUnit::Lb, &bar_id)
            .expect("bar");
        let mut working = WorkoutSet::new(WeightUnit::Lb.to_kg(225.0), 5, SetKind::Working);
        working.weight_unit = Some(WeightUnit::Lb);
        let mut workout = workout(&squat, vec![working]);
        let row = workout.exercises[0].id.clone();
        workout.add_warmups(&row, &squat, &settings).expect("add");
        let shown: Vec<(f64, Option<WeightUnit>)> = workout.exercises[0].sets[..4]
            .iter()
            .map(|set| (display_load(set.weight_kg, WeightUnit::Lb), set.weight_unit))
            .collect();
        let lb = Some(WeightUnit::Lb);
        assert_eq!(shown, [(35.0, lb), (90.0, lb), (135.0, lb), (180.0, lb)]);
    }

    #[test]
    fn refused_warm_ups_change_nothing() {
        let squat = squat();
        let settings = Settings::default();
        let check = |workout: &Workout, exercise: &Exercise, message: &str| {
            let mut changed = workout.clone();
            let row = changed.exercises[0].id.clone();
            let error = changed
                .add_warmups(&row, exercise, &settings)
                .expect_err("refused");
            assert!(error.0.contains(message), "{}", error.0);
            assert_eq!(&changed, workout);
        };
        let mut dumbbell = squat.clone();
        dumbbell.equipment = Some(Equipment::Dumbbell);
        let mut timed = squat.clone();
        timed.equipment = None;
        let heavy = workout(&squat, vec![set(140.0, SetKind::Working, false)]);
        check(&heavy, &dumbbell, "barbell and Smith machine");
        check(&heavy, &timed, "barbell and Smith machine");
        let mut bodyweight = workout(&squat, vec![set(140.0, SetKind::Working, false)]);
        bodyweight.exercises[0].measure = MeasureType::BodyweightReps;
        check(&bodyweight, &squat, "barbell and Smith machine");
        check(
            &workout(&squat, vec![set(0.0, SetKind::Working, false)]),
            &squat,
            "Enter a working weight first",
        );
        check(
            &workout(&squat, vec![set(20.0, SetKind::Working, false)]),
            &squat,
            "lighter than 20 kg",
        );
        check(
            &workout(&squat, vec![set(140.0, SetKind::Working, false); 97]),
            &squat,
            "more than 100 sets",
        );
        let mut finished = workout(&squat, vec![set(140.0, SetKind::Working, true)]);
        finished.finished_ms = Some(finished.started_ms + 1);
        check(&finished, &squat, "active workout");
        let mut workout = heavy.clone();
        assert!(workout.add_warmups("missing", &squat, &settings).is_err());
        assert_eq!(workout, heavy);
    }

    #[test]
    fn completed_warm_ups_count_as_sets_but_not_as_work() {
        let squat = squat();
        let mut workout = workout(
            &squat,
            vec![
                set(140.0, SetKind::Working, false),
                set(140.0, SetKind::Working, false),
                set(140.0, SetKind::Working, false),
            ],
        );
        let row = workout.exercises[0].id.clone();
        workout
            .add_warmups(&row, &squat, &Settings::default())
            .expect("add");
        for set in &mut workout.exercises[0].sets {
            set.completed = true;
        }
        assert_eq!(workout.volume_kg(), 3.0 * 140.0 * 5.0);
        assert_eq!(workout.completed_sets(), 7);
        assert!(
            workout.exercises[0]
                .sets
                .iter()
                .filter(|set| set.generated)
                .all(|set| !set.counts_as_work())
        );
    }

    #[test]
    fn a_generated_set_must_be_a_warm_up() {
        let squat = squat();
        let mut workout = workout(&squat, vec![set(140.0, SetKind::Working, false)]);
        workout.exercises[0].sets[0].generated = true;
        assert!(workout.validate().is_err());
        workout.exercises[0].sets[0].kind = SetKind::Warmup;
        assert!(workout.validate().is_ok());
        let json = serde_json::to_string(&workout.exercises[0].sets[0]).expect("json");
        assert!(json.contains("\"generated\":true"));
        workout.exercises[0].sets[0].generated = false;
        let json = serde_json::to_string(&workout.exercises[0].sets[0]).expect("json");
        assert!(!json.contains("generated"), "omitted when false");
    }
}
