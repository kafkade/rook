//! Workouts started empty and edited while in progress (#22).
//!
//! Every public operation here edits an active workout or derives a new
//! routine from a finished one. A finished workout changes only through a
//! saved history edit (ADR 0015, `history.rs`), which reuses the shared row
//! and set functions below without the active-only guard.

use crate::{
    DEFAULT_REST_SECONDS, Exercise, ExercisePlan, MAX_EXERCISES, MAX_SETS, PreviousSessions,
    Routine, SetKind, Settings, ValidationError, Workout, WorkoutExercise, WorkoutSet, copy_values,
    default_distance_unit, distance_hint, is_library_id, last_distance_unit, new_id, planned_set,
    require, reset_plan_targets, validate_name,
};

fn unavailable(exercise: &Exercise, action: &str) -> ValidationError {
    ValidationError(if is_library_id(&exercise.id) {
        format!(
            "“{}” was retired from the exercise library. Choose its replacement instead.",
            exercise.name
        )
    } else {
        format!(
            "Restore “{}” in Settings › Exercises before {action}.",
            exercise.name
        )
    })
}

fn require_active(workout: &Workout) -> Result<(), ValidationError> {
    require(
        workout.finished_ms.is_none(),
        "Only the active workout can be edited.",
    )
}

/// Moves the element at `from` so it ends at `to`.
fn move_within<T>(items: &mut Vec<T>, from: usize, to: usize) -> Result<(), ValidationError> {
    require(to < items.len(), "Choose a position within the workout.")?;
    let item = items.remove(from);
    items.insert(to, item);
    Ok(())
}

impl Workout {
    /// A workout with no routine and no exercises yet; `name` is its title.
    pub fn empty(name: &str, started_ms: i64) -> Result<Self, ValidationError> {
        let workout = Self {
            import_batch: None,
            id: new_id(),
            routine_id: None,
            routine_name: name.trim().to_owned(),
            started_ms,
            finished_ms: None,
            rest_end_ms: None,
            rest_start_ms: None,
            rest_set_id: None,
            pauses: Vec::new(),
            edited_ms: None,
            exercises: Vec::new(),
            note: None,
        };
        workout.validate()?;
        Ok(workout)
    }

    /// Appends `exercise` and returns the new row's ID.
    ///
    /// The row takes the set count of the same row in the exercise's previous
    /// session ([`PreviousSessions`]), in any measure, else one set. Positions
    /// that session completed in the same measure copy its values and kind;
    /// other positions repeat the preceding new set, and the first falls back
    /// to the measure's defaults. Effort, notes, and completion never copy.
    pub fn add_exercise(
        &mut self,
        exercise: &Exercise,
        history: &[Workout],
        settings: &Settings,
    ) -> Result<String, ValidationError> {
        require_active(self)?;
        self.push_exercise(exercise, history, settings)
    }

    /// Appends `exercise` without the active-only guard; see [`Workout::add_exercise`].
    pub(crate) fn push_exercise(
        &mut self,
        exercise: &Exercise,
        history: &[Workout],
        settings: &Settings,
    ) -> Result<String, ValidationError> {
        if exercise.archived {
            return Err(unavailable(exercise, "adding it to a workout"));
        }
        require(
            self.exercises.len() < MAX_EXERCISES,
            "A workout can have at most 50 exercises.",
        )?;
        let occurrence = self
            .exercises
            .iter()
            .filter(|row| row.exercise_id == exercise.id)
            .count();
        let previous = PreviousSessions::new(history, [exercise.id.as_str()]);
        let row = previous.row(&exercise.id, occurrence);
        let same_measure = row.filter(|row| row.measure == exercise.measure);
        let unit = default_distance_unit(
            last_distance_unit(history, &exercise.id).or(distance_hint(&exercise.id)),
            settings,
        );
        let mut plan = ExercisePlan {
            id: new_id(),
            exercise_id: exercise.id.clone(),
            sets: 1,
            reps: 0,
            weight_kg: 0.0,
            rest_seconds: DEFAULT_REST_SECONDS,
            measure: exercise.measure,
            target_seconds: None,
            target_distance_m: None,
            distance_unit: None,
        };
        reset_plan_targets(&mut plan, exercise.measure, unit);
        let count = row.map_or(1, |row| {
            row.matched_sets().count().clamp(1, MAX_SETS as usize)
        });
        let mut sets: Vec<WorkoutSet> = Vec::with_capacity(count);
        for index in 0..count {
            let mut set = planned_set(&plan, exercise.measure, unit, settings);
            if let Some(before) = sets.last() {
                copy_values(before, &mut set);
            }
            if let Some(last) = previous.set(&exercise.id, exercise.measure, occurrence, index) {
                copy_values(last, &mut set);
            }
            set.kind = same_measure
                .and_then(|row| row.matched_sets().nth(index))
                .map_or(SetKind::Working, |set| set.kind);
            sets.push(set);
        }
        let id = new_id();
        self.exercises.push(WorkoutExercise {
            id: id.clone(),
            template_id: new_id(),
            exercise_id: exercise.id.clone(),
            name: exercise.name.clone(),
            rest_seconds: settings
                .rest_defaults
                .get(&exercise.id)
                .copied()
                .unwrap_or_else(|| {
                    same_measure.map_or(DEFAULT_REST_SECONDS, |row| row.rest_seconds)
                }),
            sets,
            note: None,
            measure: exercise.measure,
        });
        self.validate()?;
        Ok(id)
    }

    fn row_index(&self, workout_exercise_id: &str) -> Result<usize, ValidationError> {
        self.exercises
            .iter()
            .position(|row| row.id == workout_exercise_id)
            .ok_or_else(|| ValidationError("The exercise no longer exists.".into()))
    }

    /// Removes a row with its sets and notes.
    pub fn remove_exercise(&mut self, workout_exercise_id: &str) -> Result<(), ValidationError> {
        require_active(self)?;
        self.drop_exercise(workout_exercise_id)
    }

    pub(crate) fn drop_exercise(
        &mut self,
        workout_exercise_id: &str,
    ) -> Result<(), ValidationError> {
        let index = self.row_index(workout_exercise_id)?;
        self.exercises.remove(index);
        self.forget_removed_rest_set();
        Ok(())
    }

    /// Moves a row so it ends at `to` (zero-based).
    pub fn move_exercise(
        &mut self,
        workout_exercise_id: &str,
        to: usize,
    ) -> Result<(), ValidationError> {
        require_active(self)?;
        self.reorder_exercise(workout_exercise_id, to)
    }

    pub(crate) fn reorder_exercise(
        &mut self,
        workout_exercise_id: &str,
        to: usize,
    ) -> Result<(), ValidationError> {
        let from = self.row_index(workout_exercise_id)?;
        move_within(&mut self.exercises, from, to)
    }

    /// Moves a set within its exercise so it ends at `to` (zero-based).
    pub fn move_set(&mut self, set_id: &str, to: usize) -> Result<(), ValidationError> {
        require_active(self)?;
        self.reorder_set(set_id, to)
    }

    pub(crate) fn reorder_set(&mut self, set_id: &str, to: usize) -> Result<(), ValidationError> {
        let row = self
            .exercises
            .iter_mut()
            .find(|row| row.sets.iter().any(|set| set.id == set_id))
            .ok_or_else(|| ValidationError("The set no longer exists.".into()))?;
        let from = row
            .sets
            .iter()
            .position(|set| set.id == set_id)
            .ok_or_else(|| ValidationError("The set no longer exists.".into()))?;
        move_within(&mut row.sets, from, to)
    }
}

impl Routine {
    /// A new routine from what a finished workout performed; the workout is
    /// only read.
    ///
    /// Each row with a completed set becomes one entry, in order, linked by
    /// exercise ID. Its set count is the completed sets, warm-ups included, so
    /// the first workout from it prefills each position (and its kind) from
    /// this session; targets come from the first completed working set, else
    /// the first completed set other than a warm-up, else the first, as stored
    /// (canonical values and entered distance unit). Assisted load becomes a
    /// zero target. A row performed in another measure than the exercise's
    /// current one takes that measure's defaults.
    pub fn from_workout(
        workout: &Workout,
        name: &str,
        catalog: &[Exercise],
        settings: &Settings,
    ) -> Result<Self, ValidationError> {
        require(
            workout.finished_ms.is_some(),
            "Finish the workout before saving it as a routine.",
        )?;
        validate_name(name)?;
        let mut plans = Vec::new();
        for row in &workout.exercises {
            // Generated warm-ups aren't planned; the next workout regenerates them (spec 004, D2).
            let completed: Vec<&WorkoutSet> =
                row.matched_sets().filter(|set| set.completed).collect();
            if completed.is_empty() {
                continue;
            }
            let exercise = catalog
                .iter()
                .find(|exercise| exercise.id == row.exercise_id)
                .ok_or_else(|| {
                    ValidationError("An exercise in this workout no longer exists.".into())
                })?;
            if exercise.archived {
                return Err(unavailable(exercise, "saving this workout as a routine"));
            }
            let target = completed
                .iter()
                .find(|set| set.kind == SetKind::Working)
                .or_else(|| completed.iter().find(|set| set.kind != SetKind::Warmup))
                .or(completed.first())
                .copied()
                .ok_or_else(|| ValidationError("A row has no completed set.".into()))?;
            let measure = row.measure;
            let mut plan = ExercisePlan {
                id: new_id(),
                exercise_id: exercise.id.clone(),
                sets: completed.len() as u32,
                reps: if measure.uses_reps() { target.reps } else { 0 },
                weight_kg: if measure.uses_load() {
                    target.weight_kg.max(0.0)
                } else {
                    0.0
                },
                rest_seconds: row.rest_seconds,
                measure,
                target_seconds: if measure.uses_seconds() {
                    target.seconds
                } else {
                    None
                },
                target_distance_m: None,
                distance_unit: None,
            };
            if measure.uses_distance() {
                plan.target_distance_m = target.distance_m;
                plan.distance_unit = target.distance_unit;
            }
            if exercise.measure != measure {
                let unit = default_distance_unit(
                    target.distance_unit.or(distance_hint(&exercise.id)),
                    settings,
                );
                reset_plan_targets(&mut plan, exercise.measure, unit);
            }
            plans.push(plan);
        }
        let routine = Self {
            id: new_id(),
            name: name.trim().to_owned(),
            exercises: plans,
        };
        routine.validate()?;
        Ok(routine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DistanceUnit, MeasureType, WeightUnit, catalog};

    const START: i64 = 1_700_000_000_000;

    fn user(name: &str, measure: MeasureType) -> Exercise {
        Exercise {
            measure,
            ..Exercise::user(name).expect("exercise")
        }
    }

    fn finished(mut workout: Workout, offset: i64) -> Workout {
        workout.started_ms = START + offset;
        workout.finished_ms = Some(START + offset + 1);
        workout
    }

    fn set(weight_kg: f64, reps: u32, kind: SetKind, completed: bool) -> WorkoutSet {
        WorkoutSet {
            completed,
            weight_unit: Some(WeightUnit::Kg),
            ..WorkoutSet::new(weight_kg, reps, kind)
        }
    }

    fn row(exercise: &Exercise, rest: u32, sets: Vec<WorkoutSet>) -> WorkoutExercise {
        WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: exercise.id.clone(),
            name: exercise.name.clone(),
            rest_seconds: rest,
            sets,
            note: None,
            measure: exercise.measure,
        }
    }

    fn session(rows: Vec<WorkoutExercise>, offset: i64) -> Workout {
        let mut workout = Workout::empty("Evening workout", START).expect("empty");
        workout.exercises = rows;
        finished(workout, offset)
    }

    #[test]
    fn an_empty_workout_starts_without_a_routine_and_finishes_only_with_a_completed_set() {
        let mut workout = Workout::empty("  Morning workout ", START).expect("empty");
        assert_eq!(workout.routine_id, None);
        assert_eq!(workout.routine_name, "Morning workout");
        assert!(workout.exercises.is_empty());
        assert!(Workout::empty(" ", START).is_err());
        workout.finished_ms = Some(START + 1);
        assert!(workout.validate().is_err(), "nothing was completed");
    }

    #[test]
    fn an_added_exercise_takes_the_previous_row_set_count_values_and_kinds() {
        let press = user("Synthetic press", MeasureType::WeightReps);
        let history = vec![
            session(
                vec![row(
                    &press,
                    120,
                    vec![
                        set(40.0, 10, SetKind::Warmup, true),
                        set(60.0, 8, SetKind::Working, true),
                        set(62.5, 6, SetKind::Working, false),
                        set(55.0, 9, SetKind::Drop, true),
                    ],
                )],
                10,
            ),
            // Older sessions are never consulted.
            session(
                vec![row(&press, 60, vec![set(1.0, 1, SetKind::Working, true)])],
                0,
            ),
        ];
        let mut workout = Workout::empty("Evening workout", START + 100).expect("empty");
        let id = workout
            .add_exercise(&press, &history, &Settings::default())
            .expect("add");
        let added = &workout.exercises[0];
        assert_eq!(added.id, id);
        assert_eq!(added.rest_seconds, 120);
        let values: Vec<_> = added
            .sets
            .iter()
            .map(|set| (set.weight_kg, set.reps, set.kind, set.completed))
            .collect();
        assert_eq!(
            values,
            vec![
                (40.0, 10, SetKind::Warmup, false),
                (60.0, 8, SetKind::Working, false),
                // Incomplete in the previous session: repeats the set before it.
                (60.0, 8, SetKind::Working, false),
                (55.0, 9, SetKind::Drop, false),
            ]
        );
        assert!(
            added
                .sets
                .iter()
                .all(|set| set.effort.is_none() && set.note.is_none())
        );
    }

    fn generated(weight_kg: f64, reps: u32) -> WorkoutSet {
        WorkoutSet {
            generated: true,
            ..set(weight_kg, reps, SetKind::Warmup, true)
        }
    }

    /// A finished session with four generated warm-ups then three working sets.
    fn warmed_up(press: &Exercise, offset: i64) -> Workout {
        session(
            vec![row(
                press,
                120,
                vec![
                    generated(20.0, 10),
                    generated(55.0, 5),
                    generated(85.0, 3),
                    generated(112.5, 2),
                    set(140.0, 5, SetKind::Working, true),
                    set(140.0, 5, SetKind::Working, true),
                    set(140.0, 5, SetKind::Working, true),
                ],
            )],
            offset,
        )
    }

    #[test]
    fn generated_warm_ups_are_left_out_when_matching_sets_between_sessions() {
        let press = user("Synthetic press", MeasureType::WeightReps);
        let history = vec![warmed_up(&press, 10)];
        let mut workout = Workout::empty("Evening workout", START + 100).expect("empty");
        workout
            .add_exercise(&press, &history, &Settings::default())
            .expect("add");
        let values: Vec<_> = workout.exercises[0]
            .sets
            .iter()
            .map(|set| (set.weight_kg, set.reps, set.kind, set.generated))
            .collect();
        assert_eq!(values, vec![(140.0, 5, SetKind::Working, false); 3]);

        let previous = PreviousSessions::new(&history, [press.id.as_str()]);
        let first = previous
            .set(&press.id, MeasureType::WeightReps, 0, 0)
            .expect("first matched set");
        assert_eq!((first.weight_kg, first.kind), (140.0, SetKind::Working));
        assert!(
            previous
                .set(&press.id, MeasureType::WeightReps, 0, 3)
                .is_none()
        );

        let routine = Routine::from_workout(
            &history[0],
            "Synthetic",
            std::slice::from_ref(&press),
            &Settings::default(),
        )
        .expect("routine");
        assert_eq!(
            (routine.exercises[0].sets, routine.exercises[0].weight_kg),
            (3, 140.0)
        );
    }

    #[test]
    fn a_session_with_only_generated_warm_ups_completed_is_not_the_previous_one() {
        let press = user("Synthetic press", MeasureType::WeightReps);
        let mut newer = warmed_up(&press, 20);
        for set in &mut newer.exercises[0].sets[4..] {
            set.completed = false;
        }
        let older = session(
            vec![row(&press, 90, vec![set(100.0, 5, SetKind::Working, true)])],
            10,
        );
        let history = vec![newer, older];
        let previous = PreviousSessions::new(&history, [press.id.as_str()]);
        let first = previous
            .set(&press.id, MeasureType::WeightReps, 0, 0)
            .expect("older session");
        assert_eq!(first.weight_kg, 100.0);
    }

    #[test]
    fn a_second_row_matches_the_second_previous_row_and_new_exercises_get_one_default_set() {
        let press = user("Synthetic press", MeasureType::WeightReps);
        let fresh = user("Synthetic fresh", MeasureType::WeightReps);
        let history = vec![session(
            vec![
                row(&press, 90, vec![set(60.0, 8, SetKind::Working, true)]),
                row(
                    &press,
                    90,
                    vec![
                        set(30.0, 12, SetKind::Working, true),
                        set(30.0, 12, SetKind::Working, true),
                    ],
                ),
            ],
            0,
        )];
        let mut workout = Workout::empty("Evening workout", START + 100).expect("empty");
        let settings = Settings::default();
        workout
            .add_exercise(&press, &history, &settings)
            .expect("first");
        workout
            .add_exercise(&press, &history, &settings)
            .expect("second");
        workout
            .add_exercise(&press, &history, &settings)
            .expect("third");
        workout
            .add_exercise(&fresh, &history, &settings)
            .expect("fresh");
        assert_eq!(workout.exercises[0].sets.len(), 1);
        assert_eq!(workout.exercises[1].sets.len(), 2);
        assert_eq!(workout.exercises[1].sets[1].weight_kg, 30.0);
        // No third row last time: one default set.
        assert_eq!(workout.exercises[2].sets.len(), 1);
        assert_eq!(workout.exercises[2].sets[0].weight_kg, 0.0);
        assert_eq!(workout.exercises[3].sets.len(), 1);
        assert_eq!(workout.exercises[3].sets[0].reps, 8);
        assert_eq!(workout.exercises[3].rest_seconds, DEFAULT_REST_SECONDS);
        let templates: std::collections::HashSet<_> = workout
            .exercises
            .iter()
            .map(|row| &row.template_id)
            .collect();
        assert_eq!(templates.len(), 4);
    }

    #[test]
    fn a_measure_change_keeps_the_set_count_but_uses_the_new_measure_defaults() {
        let reps = user("Synthetic hold", MeasureType::Reps);
        let history = vec![session(
            vec![row(
                &reps,
                45,
                vec![
                    set(0.0, 20, SetKind::Working, true),
                    set(0.0, 20, SetKind::Working, true),
                    set(0.0, 20, SetKind::Working, true),
                ],
            )],
            0,
        )];
        let timed = Exercise {
            measure: MeasureType::Duration,
            ..reps.clone()
        };
        let mut workout = Workout::empty("Evening workout", START + 100).expect("empty");
        workout
            .add_exercise(&timed, &history, &Settings::default())
            .expect("add");
        let added = &workout.exercises[0];
        assert_eq!(added.measure, MeasureType::Duration);
        assert_eq!(added.sets.len(), 3);
        assert!(
            added
                .sets
                .iter()
                .all(|set| set.seconds == Some(60) && set.reps == 0)
        );
        assert_eq!(added.rest_seconds, DEFAULT_REST_SECONDS);
    }

    #[test]
    fn archived_exercises_and_finished_workouts_cannot_be_edited() {
        let archived = Exercise {
            archived: true,
            ..user("Synthetic old", MeasureType::WeightReps)
        };
        let mut workout = Workout::empty("Evening workout", START).expect("empty");
        let error = workout
            .add_exercise(&archived, &[], &Settings::default())
            .expect_err("archived");
        assert!(error.0.contains("Restore"));
        let press = user("Synthetic press", MeasureType::WeightReps);
        workout
            .add_exercise(&press, &[], &Settings::default())
            .expect("add");
        workout.exercises[0].sets[0].completed = true;
        workout.finished_ms = Some(START + 1);
        let id = workout.exercises[0].id.clone();
        assert!(workout.remove_exercise(&id).is_err());
        assert!(workout.move_exercise(&id, 0).is_err());
    }

    #[test]
    fn rows_and_sets_move_and_remove_by_id_within_bounds() {
        let settings = Settings::default();
        let names = ["Synthetic a", "Synthetic b", "Synthetic c"];
        let exercises: Vec<_> = names
            .iter()
            .map(|name| user(name, MeasureType::WeightReps))
            .collect();
        let mut workout = Workout::empty("Evening workout", START).expect("empty");
        for exercise in &exercises {
            workout.add_exercise(exercise, &[], &settings).expect("add");
        }
        let order = |workout: &Workout| -> Vec<String> {
            workout
                .exercises
                .iter()
                .map(|row| row.name.clone())
                .collect()
        };
        let first = workout.exercises[0].id.clone();
        workout.move_exercise(&first, 2).expect("move last");
        assert_eq!(
            order(&workout),
            ["Synthetic b", "Synthetic c", "Synthetic a"]
        );
        assert!(workout.move_exercise(&first, 3).is_err());
        workout.remove_exercise(&first).expect("remove");
        assert_eq!(order(&workout), ["Synthetic b", "Synthetic c"]);
        assert!(workout.remove_exercise(&first).is_err());

        let row = &mut workout.exercises[0];
        row.sets.push(set(10.0, 5, SetKind::Working, false));
        row.sets.push(set(20.0, 5, SetKind::Working, false));
        let moved = row.sets[2].id.clone();
        workout.move_set(&moved, 0).expect("move set");
        assert_eq!(workout.exercises[0].sets[0].weight_kg, 20.0);
        assert!(workout.move_set(&moved, 9).is_err());
        assert!(workout.move_set(&new_id(), 0).is_err());
        workout.validate().expect("valid");
    }

    #[test]
    fn saving_as_a_routine_reads_the_performed_work_without_changing_the_workout() {
        let press = user("Synthetic press", MeasureType::WeightReps);
        let skipped = user("Synthetic skipped", MeasureType::WeightReps);
        let pull = Exercise {
            measure: MeasureType::BodyweightReps,
            ..user("Synthetic pull", MeasureType::BodyweightReps)
        };
        let carry = user("Synthetic carry", MeasureType::Distance);
        let plank = user("Synthetic plank", MeasureType::Duration);
        let mut carry_set = set(0.0, 0, SetKind::Working, true);
        carry_set.weight_unit = None;
        carry_set.distance_m = Some(0.004);
        carry_set.distance_unit = Some(DistanceUnit::M);
        let mut plank_set = set(0.0, 0, SetKind::Working, true);
        plank_set.weight_unit = None;
        plank_set.seconds = Some(45);
        let workout = session(
            vec![
                row(
                    &press,
                    150,
                    vec![
                        set(40.0, 10, SetKind::Warmup, true),
                        set(80.0, 5, SetKind::Working, true),
                        set(70.0, 8, SetKind::Drop, true),
                        set(85.0, 3, SetKind::Working, false),
                    ],
                ),
                row(&skipped, 90, vec![set(10.0, 5, SetKind::Working, false)]),
                row(&pull, 60, vec![set(-20.0, 6, SetKind::Working, true)]),
                row(&carry, 60, vec![carry_set]),
                row(&plank, 30, vec![plank_set]),
            ],
            0,
        );
        workout.validate().expect("valid history");
        let before = workout.clone();
        let user_exercises = vec![press, skipped, pull, carry, plank];
        let catalog = catalog(&user_exercises).expect("catalog");
        let routine =
            Routine::from_workout(&workout, " Synthetic day ", &catalog, &Settings::default())
                .expect("routine");
        assert_eq!(workout, before, "history is only read");
        assert_eq!(routine.name, "Synthetic day");
        let plans: Vec<_> = routine
            .exercises
            .iter()
            .map(|plan| {
                (
                    plan.exercise_id.as_str(),
                    plan.sets,
                    plan.reps,
                    plan.weight_kg,
                )
            })
            .collect();
        assert_eq!(
            plans,
            vec![
                (user_exercises[0].id.as_str(), 3, 5, 80.0),
                (user_exercises[2].id.as_str(), 1, 6, 0.0),
                (user_exercises[3].id.as_str(), 1, 0, 0.0),
                (user_exercises[4].id.as_str(), 1, 0, 0.0),
            ]
        );
        assert_eq!(routine.exercises[0].rest_seconds, 150);
        assert_eq!(routine.exercises[2].target_distance_m, Some(0.004));
        assert_eq!(routine.exercises[2].distance_unit, Some(DistanceUnit::M));
        assert_eq!(routine.exercises[3].target_seconds, Some(45));
        assert!(routine.exercises.iter().all(|plan| plan.id != routine.id));
    }

    #[test]
    fn saving_as_a_routine_follows_ids_through_renames_and_refuses_unavailable_exercises() {
        let mut press = user("Synthetic press", MeasureType::WeightReps);
        let workout = session(
            vec![row(&press, 90, vec![set(50.0, 5, SetKind::Working, true)])],
            0,
        );
        // Renamed since, and another exercise now owns the logged name.
        press.name = "Synthetic bench".into();
        let impostor = user("Synthetic press", MeasureType::WeightReps);
        let settings = Settings::default();
        let routine = Routine::from_workout(
            &workout,
            "Synthetic day",
            &catalog(&[press.clone(), impostor]).expect("catalog"),
            &settings,
        )
        .expect("routine");
        assert_eq!(routine.exercises[0].exercise_id, press.id);

        let archived = Exercise {
            archived: true,
            ..press.clone()
        };
        let error = Routine::from_workout(
            &workout,
            "Synthetic day",
            &catalog(&[archived]).expect("catalog"),
            &settings,
        )
        .expect_err("archived");
        assert!(error.0.contains("Restore"));
        assert!(Routine::from_workout(&workout, "Synthetic day", &[], &settings).is_err());
        let mut active = workout.clone();
        active.finished_ms = None;
        assert!(
            Routine::from_workout(
                &active,
                "Synthetic day",
                &catalog(&[press]).expect("catalog"),
                &settings
            )
            .is_err()
        );
    }

    #[test]
    fn a_row_performed_in_an_older_measure_saves_with_the_current_measure_defaults() {
        let reps = user("Synthetic hold", MeasureType::Reps);
        let workout = session(
            vec![row(&reps, 45, vec![set(0.0, 20, SetKind::Working, true)])],
            0,
        );
        let timed = Exercise {
            measure: MeasureType::Duration,
            ..reps
        };
        let routine = Routine::from_workout(
            &workout,
            "Synthetic day",
            &catalog(&[timed]).expect("catalog"),
            &Settings::default(),
        )
        .expect("routine");
        let plan = &routine.exercises[0];
        assert_eq!(plan.measure, MeasureType::Duration);
        assert_eq!(
            (plan.sets, plan.reps, plan.target_seconds),
            (1, 0, Some(60))
        );
        assert_eq!(plan.rest_seconds, 45);
    }
}
