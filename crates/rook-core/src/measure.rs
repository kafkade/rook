//! Exercise measures, entered units, and set validation (ADR 0005, #20).
//!
//! Values are stored canonically (kilograms, metres, seconds) together with
//! the unit they were entered in. New weight and distance input accepts at
//! most two decimal places and display rounds to two decimals, so every
//! accepted value reads back exactly as entered.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    Archive, ExercisePlan, MeasureType, Settings, ValidationError, WeightUnit, Workout,
    WorkoutExercise, WorkoutSet, require,
};

pub const MAX_DURATION_SECONDS: u32 = 86_400;
pub const MAX_DISTANCE_M: f64 = 1_000_000.0;
pub const MAX_BODYWEIGHT_LOAD_KG: f64 = 1_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistanceUnit {
    M,
    Km,
    Mi,
    Yd,
}

impl DistanceUnit {
    fn metres(self) -> f64 {
        match self {
            Self::M => 1.0,
            Self::Km => 1_000.0,
            Self::Mi => 1_609.344,
            Self::Yd => 0.9144,
        }
    }

    pub fn to_metres(self, value: f64) -> f64 {
        value * self.metres()
    }

    pub fn from_metres(self, metres: f64) -> f64 {
        metres / self.metres()
    }

    /// The default distance for a new set or target in this unit.
    fn default_value(self) -> f64 {
        match self {
            Self::M | Self::Yd => 100.0,
            Self::Km | Self::Mi => 1.0,
        }
    }
}

impl MeasureType {
    pub fn uses_reps(self) -> bool {
        matches!(self, Self::WeightReps | Self::BodyweightReps | Self::Reps)
    }

    pub fn uses_seconds(self) -> bool {
        matches!(self, Self::Duration | Self::DistanceDuration)
    }

    pub fn uses_distance(self) -> bool {
        matches!(self, Self::Distance | Self::DistanceDuration)
    }

    /// Whether the measure records a load at all (always or optionally).
    pub fn uses_load(self) -> bool {
        matches!(
            self,
            Self::WeightReps | Self::BodyweightReps | Self::Duration | Self::Distance
        )
    }

    /// Load is always recorded with its unit, even when zero.
    fn requires_load_unit(self) -> bool {
        matches!(self, Self::WeightReps | Self::BodyweightReps)
    }
}

/// Rounds a displayed value to two decimals, half away from zero.
pub fn round_display(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// An absolute tolerance on the scaled value: a relative one would accept
/// extra digits on large values (1000.001 reading back as 1000).
fn has_at_most_two_decimals(value: f64) -> bool {
    let scaled = value * 100.0;
    (scaled - scaled.round()).abs() <= 1e-6
}

pub(crate) fn require_precision(value: f64) -> Result<(), ValidationError> {
    require(
        value.is_finite() && has_at_most_two_decimals(value),
        "Use a number with at most two decimal places.",
    )
}

/// A load in its entered unit, rounded for display.
pub fn display_load(weight_kg: f64, unit: WeightUnit) -> f64 {
    round_display(unit.from_kg(weight_kg))
}

/// A distance in its entered unit, rounded for display.
pub fn display_distance(metres: f64, unit: DistanceUnit) -> f64 {
    round_display(unit.from_metres(metres))
}

/// Parses `s`, `m:ss`, or `h:mm:ss` into whole seconds.
pub fn parse_duration(text: &str) -> Result<u32, ValidationError> {
    let invalid = || ValidationError("Enter a time like 45, 1:30, or 1:05:00.".into());
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return Err(invalid());
    }
    let mut numbers = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        let valid = !part.is_empty()
            && part.len() <= 5
            && part.bytes().all(|byte| byte.is_ascii_digit())
            && (index == 0 || part.len() == 2);
        if !valid {
            return Err(invalid());
        }
        numbers.push(part.parse::<u64>().map_err(|_| invalid())?);
    }
    if numbers.iter().skip(1).any(|value| *value >= 60) {
        return Err(invalid());
    }
    let seconds = numbers.iter().fold(0u64, |total, value| total * 60 + value);
    require(
        (1..=u64::from(MAX_DURATION_SECONDS)).contains(&seconds),
        "Times must be between 1 second and 24 hours.",
    )?;
    Ok(seconds as u32)
}

/// Formats seconds as `m:ss`, or `h:mm:ss` from one hour.
pub fn format_duration(seconds: u32) -> String {
    let (hours, minutes, secs) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

fn validate_seconds(seconds: u32) -> Result<(), ValidationError> {
    require(
        (1..=MAX_DURATION_SECONDS).contains(&seconds),
        "Times must be between 1 second and 24 hours.",
    )
}

fn validate_distance(metres: f64) -> Result<(), ValidationError> {
    require(
        metres.is_finite() && metres > 0.0 && metres <= MAX_DISTANCE_M,
        "Distances must be more than zero and at most 1,000 km.",
    )
}

/// Validates a stored set against the measure it was performed with.
pub fn validate_set(measure: MeasureType, set: &WorkoutSet) -> Result<(), ValidationError> {
    let fail = |message: &str| Err(ValidationError(message.to_owned()));
    if measure.uses_reps() {
        require(set.reps > 0, "Enter at least one repetition.")?;
    } else {
        require(set.reps == 0, "This measure does not record repetitions.")?;
    }
    match (measure.uses_seconds(), set.seconds) {
        (true, Some(seconds)) => validate_seconds(seconds)?,
        (true, None) => return fail("Enter a time for this set."),
        (false, Some(_)) => return fail("This measure does not record time."),
        (false, None) => {}
    }
    match (measure.uses_distance(), set.distance_m, set.distance_unit) {
        (true, Some(metres), Some(_)) => validate_distance(metres)?,
        (true, _, _) => return fail("Enter a distance and its unit for this set."),
        (false, None, None) => {}
        (false, _, _) => return fail("This measure does not record distance."),
    }
    require(set.weight_kg.is_finite(), "Enter a finite load.")?;
    match measure {
        MeasureType::WeightReps => require(
            set.weight_kg >= 0.0 && (set.weight_kg * f64::from(set.reps)).is_finite(),
            "Enter a finite, non-negative weight and at least one repetition.",
        )?,
        MeasureType::BodyweightReps => require(
            set.weight_kg.abs() <= MAX_BODYWEIGHT_LOAD_KG,
            "Added or assisted load must be at most 1,000 kg.",
        )?,
        MeasureType::Duration | MeasureType::Distance => {
            require(set.weight_kg >= 0.0, "Added load cannot be negative.")?
        }
        MeasureType::Reps | MeasureType::DistanceDuration => {
            require(set.weight_kg == 0.0, "This measure does not record load.")?
        }
    }
    if measure.requires_load_unit() {
        require(
            set.weight_unit.is_some(),
            "A load needs the unit it was entered in.",
        )
    } else if measure.uses_load() {
        require(
            set.weight_unit.is_some() == (set.weight_kg > 0.0),
            "An added load needs its unit, and no load has no unit.",
        )
    } else {
        require(
            set.weight_unit.is_none(),
            "This measure does not record load.",
        )
    }
}

/// A change to a set's load: removed, or set in an entered unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoadPatch {
    Clear,
    Set { value: f64, unit: WeightUnit },
}

/// A distance always changes together with its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistancePatch {
    pub value: f64,
    pub unit: DistanceUnit,
}

/// Fields to change on a set; `None` leaves a field as stored.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetPatch {
    pub reps: Option<u32>,
    pub seconds: Option<u32>,
    pub load: Option<LoadPatch>,
    pub distance: Option<DistancePatch>,
}

/// Applies entered values to a set, converting to canonical units. Fields a
/// measure does not record are rejected rather than ignored.
pub fn apply_patch(
    measure: MeasureType,
    set: &mut WorkoutSet,
    patch: SetPatch,
) -> Result<(), ValidationError> {
    let mut next = set.clone();
    if let Some(reps) = patch.reps {
        require(
            measure.uses_reps(),
            "This measure does not record repetitions.",
        )?;
        next.reps = reps;
    }
    if let Some(seconds) = patch.seconds {
        require(measure.uses_seconds(), "This measure does not record time.")?;
        next.seconds = Some(seconds);
    }
    if let Some(distance) = patch.distance {
        require(
            measure.uses_distance(),
            "This measure does not record distance.",
        )?;
        require_precision(distance.value)?;
        next.distance_m = Some(distance.unit.to_metres(distance.value));
        next.distance_unit = Some(distance.unit);
    }
    match patch.load {
        None => {}
        Some(LoadPatch::Clear) => {
            require(measure.uses_load(), "This measure does not record load.")?;
            next.weight_kg = 0.0;
            if !measure.requires_load_unit() {
                next.weight_unit = None;
            }
        }
        Some(LoadPatch::Set { value, unit }) => {
            require(measure.uses_load(), "This measure does not record load.")?;
            require_precision(value)?;
            require(
                value >= 0.0 || measure == MeasureType::BodyweightReps,
                "Load cannot be negative.",
            )?;
            next.weight_kg = unit.to_kg(value);
            next.weight_unit = if value == 0.0 && !measure.requires_load_unit() {
                None
            } else {
                Some(unit)
            };
        }
    }
    validate_set(measure, &next)?;
    *set = next;
    Ok(())
}

/// Validates routine targets against the measure they were written for.
pub fn validate_plan(plan: &ExercisePlan) -> Result<(), ValidationError> {
    let measure = plan.measure;
    require(
        plan.weight_kg.is_finite() && plan.weight_kg >= 0.0,
        "Enter a finite, non-negative weight.",
    )?;
    if measure.uses_reps() {
        require(
            plan.reps > 0 && (plan.weight_kg * f64::from(plan.reps)).is_finite(),
            "Enter a finite, non-negative weight and at least one repetition.",
        )?;
    } else {
        require(plan.reps == 0, "This measure does not use repetitions.")?;
    }
    if !measure.uses_load() {
        require(plan.weight_kg == 0.0, "This measure does not use load.")?;
    }
    if measure == MeasureType::BodyweightReps {
        require(
            plan.weight_kg <= MAX_BODYWEIGHT_LOAD_KG,
            "Added or assisted load must be at most 1,000 kg.",
        )?;
    }
    match (measure.uses_seconds(), plan.target_seconds) {
        (true, Some(seconds)) => validate_seconds(seconds)?,
        (true, None) => return Err(ValidationError("Enter a target time.".into())),
        (false, Some(_)) => return Err(ValidationError("This measure does not use time.".into())),
        (false, None) => {}
    }
    match (
        measure.uses_distance(),
        plan.target_distance_m,
        plan.distance_unit,
    ) {
        (true, Some(metres), Some(_)) => validate_distance(metres),
        (true, _, _) => Err(ValidationError("Enter a target distance and unit.".into())),
        (false, None, None) => Ok(()),
        (false, _, _) => Err(ValidationError(
            "This measure does not use distance.".into(),
        )),
    }
}

/// Default distance unit: the exercise's hint, else by the weight unit setting.
pub fn default_distance_unit(hint: Option<DistanceUnit>, settings: &Settings) -> DistanceUnit {
    hint.unwrap_or(match settings.unit {
        WeightUnit::Kg => DistanceUnit::Km,
        WeightUnit::Lb => DistanceUnit::Mi,
    })
}

/// Replaces a plan's targets with the defaults for `measure`, keeping the
/// slot, set count, and rest.
pub fn reset_plan_targets(plan: &mut ExercisePlan, measure: MeasureType, unit: DistanceUnit) {
    plan.measure = measure;
    plan.weight_kg = 0.0;
    plan.reps = match measure {
        MeasureType::WeightReps | MeasureType::BodyweightReps => 8,
        MeasureType::Reps => 10,
        _ => 0,
    };
    plan.target_seconds = match measure {
        MeasureType::Duration => Some(60),
        MeasureType::DistanceDuration => Some(600),
        _ => None,
    };
    let distance = measure.uses_distance();
    plan.target_distance_m = distance.then(|| unit.to_metres(unit.default_value()));
    plan.distance_unit = distance.then_some(unit);
}

/// A new set for `measure` from the plan's targets (when written for this
/// measure) or the measure's defaults.
pub fn planned_set(
    plan: &ExercisePlan,
    measure: MeasureType,
    distance_unit: DistanceUnit,
    settings: &Settings,
) -> WorkoutSet {
    let mut targets = plan.clone();
    if targets.measure != measure {
        reset_plan_targets(&mut targets, measure, distance_unit);
    }
    let mut set = WorkoutSet::new(targets.weight_kg, targets.reps, Default::default());
    set.weight_unit =
        (measure.requires_load_unit() || targets.weight_kg > 0.0).then_some(settings.unit);
    set.seconds = targets.target_seconds;
    set.distance_m = targets.target_distance_m;
    set.distance_unit = targets.distance_unit;
    set
}

/// Copies the values (not completion, kind, effort, or note) of an earlier set.
pub fn copy_values(from: &WorkoutSet, to: &mut WorkoutSet) {
    to.weight_kg = from.weight_kg;
    to.weight_unit = from.weight_unit;
    to.reps = from.reps;
    to.seconds = from.seconds;
    to.distance_m = from.distance_m;
    to.distance_unit = from.distance_unit;
}

/// Previous performance, keyed by exercise rather than routine (ADR 0004, #21).
///
/// For each exercise, the previous session is the newest finished workout (by
/// start time, then ID) with a completed set of that exercise. Rows match by
/// occurrence: the Nth row of an exercise in a workout maps to the Nth row of
/// the same exercise in that one session, counting every row. Positions the
/// session lacks, did not complete, or performed in another measure have no
/// previous value; older sessions are never consulted for them. Positions
/// count only matched sets: generated warm-ups are skipped (spec 004, D2).
/// A session whose only completed sets were generated warm-ups doesn't count.
pub struct PreviousSessions<'a> {
    /// One entry per wanted exercise; a workout holds few exercises.
    sessions: Vec<(String, Option<&'a Workout>)>,
}

impl<'a> PreviousSessions<'a> {
    /// Selects the sessions for the `wanted` exercise IDs in one pass over
    /// `history`; unfinished workouts are ignored.
    pub fn new<'w>(history: &'a [Workout], wanted: impl IntoIterator<Item = &'w str>) -> Self {
        let mut sessions: Vec<(String, Option<&'a Workout>)> = Vec::new();
        for id in wanted {
            if !sessions.iter().any(|(seen, _)| seen == id) {
                sessions.push((id.to_owned(), None));
            }
        }
        for workout in history
            .iter()
            .filter(|workout| workout.finished_ms.is_some())
        {
            for (id, best) in &mut sessions {
                let performed = workout.exercises.iter().any(|exercise| {
                    exercise.exercise_id == *id && exercise.matched_sets().any(|set| set.completed)
                });
                let newer = best.is_none_or(|best| {
                    (workout.started_ms, std::cmp::Reverse(&workout.id))
                        > (best.started_ms, std::cmp::Reverse(&best.id))
                });
                if performed && newer {
                    *best = Some(workout);
                }
            }
        }
        Self { sessions }
    }

    /// The `occurrence`-th row of `exercise_id` (see [`occurrences`]) in its
    /// previous session, in whatever measure it was performed.
    pub fn row(&self, exercise_id: &str, occurrence: usize) -> Option<&'a WorkoutExercise> {
        self.sessions
            .iter()
            .find(|(id, _)| id == exercise_id)?
            .1?
            .exercises
            .iter()
            .filter(|exercise| exercise.exercise_id == exercise_id)
            .nth(occurrence)
    }

    /// The previous completed set at matched position `index` (see
    /// [`WorkoutExercise::matched_sets`]) of the `occurrence`-th row of
    /// `exercise_id` (see [`occurrences`]), if that row used `measure`.
    pub fn set(
        &self,
        exercise_id: &str,
        measure: MeasureType,
        occurrence: usize,
        index: usize,
    ) -> Option<&'a WorkoutSet> {
        self.row(exercise_id, occurrence)
            .filter(|row| row.measure == measure)?
            .matched_sets()
            .nth(index)
            .filter(|set| set.completed)
    }
}

/// Each row's occurrence among earlier rows with the same exercise ID.
pub fn occurrences<'b>(exercise_ids: impl IntoIterator<Item = &'b str>) -> Vec<usize> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    exercise_ids
        .into_iter()
        .map(|id| {
            let count = seen.entry(id).or_default();
            *count += 1;
            *count - 1
        })
        .collect()
}

/// The distance unit of the newest completed set of an exercise, across
/// routines: the latest finished workout, then its last completed set.
pub fn last_distance_unit(history: &[Workout], exercise_id: &str) -> Option<DistanceUnit> {
    let mut finished: Vec<&Workout> = history
        .iter()
        .filter(|workout| workout.finished_ms.is_some())
        .collect();
    finished.sort_by_key(|workout| std::cmp::Reverse(workout.started_ms));
    finished.into_iter().find_map(|workout| {
        workout
            .exercises
            .iter()
            .filter(|exercise| exercise.exercise_id == exercise_id)
            .flat_map(|exercise| &exercise.sets)
            .rev()
            .filter(|set| set.completed)
            .find_map(|set| set.distance_unit)
    })
}

/// Records written before entered units existed are weight × reps entered in
/// the unit setting (ADR 0005). Deterministic and idempotent.
pub fn fill_entered_units(archive: &mut Archive) {
    let unit = archive.settings.unit;
    for exercise in archive
        .workouts
        .iter_mut()
        .flat_map(|workout| workout.exercises.iter_mut())
        .filter(|exercise| exercise.measure.requires_load_unit())
    {
        for set in &mut exercise.sets {
            set.weight_unit.get_or_insert(unit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_for(measure: MeasureType) -> WorkoutSet {
        let plan = ExercisePlan {
            id: crate::new_id(),
            exercise_id: crate::new_id(),
            sets: 1,
            reps: 8,
            weight_kg: 0.0,
            rest_seconds: 60,
            measure: MeasureType::WeightReps,
            target_seconds: None,
            target_distance_m: None,
            distance_unit: None,
        };
        planned_set(&plan, measure, DistanceUnit::Km, &Settings::default())
    }

    const ALL: [MeasureType; 6] = [
        MeasureType::WeightReps,
        MeasureType::BodyweightReps,
        MeasureType::Reps,
        MeasureType::Duration,
        MeasureType::Distance,
        MeasureType::DistanceDuration,
    ];

    #[test]
    fn default_sets_are_valid_for_every_measure_and_only_their_own() {
        for measure in ALL {
            let set = set_for(measure);
            assert!(validate_set(measure, &set).is_ok(), "{measure:?} default");
            for other in ALL.into_iter().filter(|other| *other != measure) {
                let compatible = measure.uses_reps() == other.uses_reps()
                    && measure.uses_seconds() == other.uses_seconds()
                    && measure.uses_distance() == other.uses_distance()
                    && measure.requires_load_unit() == other.requires_load_unit();
                if !compatible {
                    assert!(
                        validate_set(other, &set).is_err(),
                        "{measure:?} as {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn patches_reject_fields_a_measure_does_not_record() {
        let lb = |value| LoadPatch::Set {
            value,
            unit: WeightUnit::Lb,
        };
        let km = |value| DistancePatch {
            value,
            unit: DistanceUnit::Km,
        };
        let cases: [(MeasureType, SetPatch, bool); 19] = [
            (
                MeasureType::Distance,
                SetPatch {
                    distance: Some(DistancePatch {
                        value: 1_000.001,
                        unit: DistanceUnit::M,
                    }),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::Reps,
                SetPatch {
                    load: Some(LoadPatch::Clear),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::DistanceDuration,
                SetPatch {
                    load: Some(LoadPatch::Clear),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::WeightReps,
                SetPatch {
                    reps: Some(5),
                    load: Some(lb(225.0)),
                    ..Default::default()
                },
                true,
            ),
            (
                MeasureType::WeightReps,
                SetPatch {
                    load: Some(lb(-5.0)),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::WeightReps,
                SetPatch {
                    seconds: Some(30),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::WeightReps,
                SetPatch {
                    load: Some(lb(100.125)),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::BodyweightReps,
                SetPatch {
                    load: Some(lb(-40.0)),
                    ..Default::default()
                },
                true,
            ),
            (
                MeasureType::BodyweightReps,
                SetPatch {
                    reps: Some(0),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::Reps,
                SetPatch {
                    load: Some(lb(10.0)),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::Reps,
                SetPatch {
                    reps: Some(20),
                    ..Default::default()
                },
                true,
            ),
            (
                MeasureType::Duration,
                SetPatch {
                    seconds: Some(90),
                    load: Some(lb(25.0)),
                    ..Default::default()
                },
                true,
            ),
            (
                MeasureType::Duration,
                SetPatch {
                    reps: Some(3),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::Duration,
                SetPatch {
                    seconds: Some(0),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::Distance,
                SetPatch {
                    distance: Some(km(5.0)),
                    load: Some(LoadPatch::Clear),
                    ..Default::default()
                },
                true,
            ),
            (
                MeasureType::Distance,
                SetPatch {
                    distance: Some(km(0.0)),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::Distance,
                SetPatch {
                    seconds: Some(60),
                    ..Default::default()
                },
                false,
            ),
            (
                MeasureType::DistanceDuration,
                SetPatch {
                    distance: Some(km(5.0)),
                    seconds: Some(1_500),
                    ..Default::default()
                },
                true,
            ),
            (
                MeasureType::DistanceDuration,
                SetPatch {
                    load: Some(lb(10.0)),
                    ..Default::default()
                },
                false,
            ),
        ];
        for (measure, patch, ok) in cases {
            let mut set = set_for(measure);
            let before = set.clone();
            let result = apply_patch(measure, &mut set, patch);
            assert_eq!(result.is_ok(), ok, "{measure:?} {patch:?}");
            if !ok {
                assert_eq!(set, before, "rejected patches change nothing");
            }
        }
    }

    #[test]
    fn entered_units_read_back_exactly_and_distance_unit_changes_recompute_metres() {
        for value in [225.0, 135.5, 0.01, 999.99, 1_000.0] {
            let mut set = set_for(MeasureType::WeightReps);
            apply_patch(
                MeasureType::WeightReps,
                &mut set,
                SetPatch {
                    load: Some(LoadPatch::Set {
                        value,
                        unit: WeightUnit::Lb,
                    }),
                    ..Default::default()
                },
            )
            .expect("load");
            assert_eq!(set.weight_unit, Some(WeightUnit::Lb));
            assert_eq!(display_load(set.weight_kg, WeightUnit::Lb), value);
        }
        for unit in [
            DistanceUnit::M,
            DistanceUnit::Km,
            DistanceUnit::Mi,
            DistanceUnit::Yd,
        ] {
            for value in [0.01, 3.1, 26.22, 400.0] {
                let mut set = set_for(MeasureType::Distance);
                apply_patch(
                    MeasureType::Distance,
                    &mut set,
                    SetPatch {
                        distance: Some(DistancePatch { value, unit }),
                        ..Default::default()
                    },
                )
                .expect("distance");
                assert_eq!(
                    display_distance(set.distance_m.expect("m"), unit),
                    value,
                    "{value} {unit:?}"
                );
            }
        }
        let mut set = set_for(MeasureType::Distance);
        let patch = |unit| SetPatch {
            distance: Some(DistancePatch { value: 1.0, unit }),
            ..Default::default()
        };
        apply_patch(MeasureType::Distance, &mut set, patch(DistanceUnit::Km)).expect("km");
        apply_patch(MeasureType::Distance, &mut set, patch(DistanceUnit::Mi)).expect("mi");
        assert_eq!(set.distance_m, Some(1_609.344));
        let mut bodyweight = set_for(MeasureType::BodyweightReps);
        apply_patch(
            MeasureType::BodyweightReps,
            &mut bodyweight,
            SetPatch {
                load: Some(LoadPatch::Set {
                    value: -20.0,
                    unit: WeightUnit::Kg,
                }),
                ..Default::default()
            },
        )
        .expect("assisted");
        assert_eq!(display_load(bodyweight.weight_kg, WeightUnit::Kg), -20.0);
    }

    #[test]
    fn durations_parse_and_format_round_trip() {
        for (text, seconds) in [
            ("45", 45),
            ("1:30", 90),
            ("0:05", 5),
            ("1:05:00", 3_900),
            (" 24:00:00 ", 86_400),
        ] {
            assert_eq!(parse_duration(text).expect(text), seconds);
        }
        for invalid in [
            "", "0", "1:5", "1:60", "1:00:60", "a", "1::00", "24:00:01", "-5", "1.5",
        ] {
            assert!(parse_duration(invalid).is_err(), "{invalid}");
        }
        for seconds in [5, 90, 3_599, 3_600, 3_900, 86_400] {
            assert_eq!(
                parse_duration(&format_duration(seconds)).expect("round trip"),
                seconds
            );
        }
        assert_eq!(format_duration(90), "1:30");
        assert_eq!(format_duration(3_900), "1:05:00");
    }

    #[test]
    fn plans_validate_against_their_own_measure_and_reset_keeps_slot_settings() {
        let mut plan = ExercisePlan {
            id: crate::new_id(),
            exercise_id: crate::new_id(),
            sets: 4,
            reps: 8,
            weight_kg: 60.0,
            rest_seconds: 120,
            measure: MeasureType::WeightReps,
            target_seconds: None,
            target_distance_m: None,
            distance_unit: None,
        };
        assert!(validate_plan(&plan).is_ok());
        for measure in ALL {
            let mut reset = plan.clone();
            reset_plan_targets(&mut reset, measure, DistanceUnit::Mi);
            assert!(validate_plan(&reset).is_ok(), "{measure:?}");
            assert_eq!(
                (reset.sets, reset.rest_seconds, reset.measure),
                (4, 120, measure)
            );
        }
        plan.measure = MeasureType::Duration;
        assert!(
            validate_plan(&plan).is_err(),
            "weight targets are not duration targets"
        );
        let mut heavy = plan.clone();
        reset_plan_targets(&mut heavy, MeasureType::BodyweightReps, DistanceUnit::Km);
        heavy.weight_kg = MAX_BODYWEIGHT_LOAD_KG + 1.0;
        assert!(
            validate_plan(&heavy).is_err(),
            "a target the generated sets would reject fails at save"
        );
    }

    #[test]
    fn last_distance_unit_comes_from_the_newest_completed_set() {
        let carry = crate::new_id();
        let set = |unit, completed| WorkoutSet {
            completed,
            distance_unit: Some(unit),
            ..set_for(MeasureType::Distance)
        };
        let workout = |started_ms, sets| Workout {
            import_batch: None,
            id: crate::new_id(),
            routine_id: Some(crate::new_id()),
            routine_name: "Synthetic".into(),
            started_ms,
            finished_ms: Some(started_ms + 1),
            rest_end_ms: None,
            rest_start_ms: None,
            rest_set_id: None,
            pauses: Vec::new(),
            edited_ms: None,
            exercises: vec![crate::WorkoutExercise {
                id: crate::new_id(),
                template_id: crate::new_id(),
                exercise_id: carry.clone(),
                name: "Synthetic".into(),
                rest_seconds: 60,
                sets,
                note: None,
                measure: MeasureType::Distance,
            }],
            note: None,
        };
        let history = vec![
            workout(1_000, vec![set(DistanceUnit::Yd, true)]),
            workout(
                2_000,
                vec![
                    set(DistanceUnit::Km, false),
                    set(DistanceUnit::Mi, true),
                    set(DistanceUnit::M, false),
                ],
            ),
            workout(3_000, vec![set(DistanceUnit::Km, false)]),
        ];
        assert_eq!(last_distance_unit(&history, &carry), Some(DistanceUnit::Mi));
        assert_eq!(last_distance_unit(&history[2..], &carry), None);
    }

    /// A finished-workout row of `exercise_id` with one set per entry of `completed`.
    fn row(exercise_id: &str, measure: MeasureType, completed: &[bool]) -> crate::WorkoutExercise {
        crate::WorkoutExercise {
            id: crate::new_id(),
            template_id: crate::new_id(),
            exercise_id: exercise_id.into(),
            name: "Synthetic".into(),
            rest_seconds: 60,
            sets: completed
                .iter()
                .map(|completed| WorkoutSet {
                    completed: *completed,
                    ..set_for(measure)
                })
                .collect(),
            note: None,
            measure,
        }
    }

    fn session(started_ms: i64, exercises: Vec<crate::WorkoutExercise>) -> Workout {
        Workout {
            import_batch: None,
            id: crate::new_id(),
            routine_id: Some(crate::new_id()),
            routine_name: "Synthetic".into(),
            started_ms,
            finished_ms: Some(started_ms + 1),
            rest_end_ms: None,
            rest_start_ms: None,
            rest_set_id: None,
            pauses: Vec::new(),
            edited_ms: None,
            exercises,
            note: None,
        }
    }

    #[test]
    fn previous_values_come_from_the_exercise_s_newest_session_in_any_routine() {
        use MeasureType::Duration;
        let (plank, other) = (crate::new_id(), crate::new_id());
        let mut active = session(9_000, vec![row(&plank, Duration, &[true])]);
        active.finished_ms = None;
        let history = vec![
            active,
            session(4_000, vec![row(&other, Duration, &[true])]),
            session(3_000, vec![row(&plank, Duration, &[false, false])]),
            session(2_000, vec![row(&plank, Duration, &[true, false])]),
            session(1_000, vec![row(&plank, Duration, &[true, true, true])]),
        ];
        let previous = PreviousSessions::new(&history, [plank.as_str()]);
        let found = previous.set(&plank, Duration, 0, 0).expect("found");
        assert_eq!(
            found.id, history[3].exercises[0].sets[0].id,
            "skips the active workout, other exercises, and sessions without a completed set; \
             routine slots and routines do not matter"
        );
        assert!(
            previous.set(&plank, Duration, 0, 1).is_none(),
            "not completed"
        );
        assert!(
            previous.set(&plank, Duration, 0, 2).is_none(),
            "positions the session lacks never come from an older session"
        );
        assert!(
            previous.set(&other, Duration, 0, 0).is_none(),
            "not requested"
        );
    }

    #[test]
    fn previous_session_is_chosen_by_exercise_and_its_rows_by_occurrence_and_measure() {
        use MeasureType::{Duration, WeightReps};
        let press = crate::new_id();
        let history = vec![
            session(
                3_000,
                vec![
                    row(&press, WeightReps, &[false]),
                    row(&press, WeightReps, &[true]),
                ],
            ),
            session(
                2_000,
                vec![
                    row(&press, WeightReps, &[true]),
                    row(&press, WeightReps, &[true]),
                    row(&press, WeightReps, &[true]),
                ],
            ),
        ];
        let previous = PreviousSessions::new(&history, [press.as_str(), press.as_str()]);
        assert!(
            previous.set(&press, WeightReps, 0, 0).is_none(),
            "a skipped first row keeps its place"
        );
        assert_eq!(
            previous.set(&press, WeightReps, 1, 0).map(|set| &set.id),
            Some(&history[0].exercises[1].sets[0].id)
        );
        assert!(
            previous.set(&press, WeightReps, 2, 0).is_none(),
            "a missing occurrence does not fall back to an older session"
        );

        let plank = crate::new_id();
        let history = vec![
            session(2_000, vec![row(&plank, WeightReps, &[true])]),
            session(1_000, vec![row(&plank, Duration, &[true])]),
        ];
        let previous = PreviousSessions::new(&history, [plank.as_str()]);
        assert!(
            previous.set(&plank, Duration, 0, 0).is_none(),
            "after a measure change the newest session has no comparable value"
        );
        assert!(previous.set(&plank, WeightReps, 0, 0).is_some());

        let merged = vec![session(
            1_000,
            vec![
                row(&plank, Duration, &[true]),
                row(&plank, WeightReps, &[true]),
            ],
        )];
        let previous = PreviousSessions::new(&merged, [plank.as_str()]);
        assert!(
            previous.set(&plank, WeightReps, 0, 0).is_none(),
            "rows from a merge keep their places"
        );
        assert_eq!(
            previous.set(&plank, WeightReps, 1, 0).map(|set| &set.id),
            Some(&merged[0].exercises[1].sets[0].id)
        );
    }

    #[test]
    fn previous_session_ties_break_by_id_regardless_of_input_order() {
        let press = crate::new_id();
        let mut first = session(1_000, vec![row(&press, MeasureType::WeightReps, &[true])]);
        let mut second = session(1_000, vec![row(&press, MeasureType::WeightReps, &[true])]);
        first.id = "00000000-0000-4000-8000-000000000001".into();
        second.id = "00000000-0000-4000-8000-000000000002".into();
        // Finishing order does not matter; recency is start time, then ID.
        second.finished_ms = Some(5_000);
        let expected = first.exercises[0].sets[0].id.clone();
        for history in [vec![first.clone(), second.clone()], vec![second, first]] {
            let previous = PreviousSessions::new(&history, [press.as_str()]);
            assert_eq!(
                previous
                    .set(&press, MeasureType::WeightReps, 0, 0)
                    .map(|set| &set.id),
                Some(&expected)
            );
        }
    }

    #[test]
    fn occurrences_count_earlier_rows_of_the_same_exercise() {
        assert_eq!(occurrences(["a", "b", "a", "a", "b"]), [0, 0, 1, 2, 1]);
    }
}
