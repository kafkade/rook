//! Editing a completed workout (spec 002, ADR 0015).
//!
//! A finished workout changes only through a saved history edit. The edit
//! works on an in-memory draft: every operation validates the whole workout
//! and leaves the draft unchanged when it fails. Saving (in `rook-db`)
//! replaces the stored workout only if it still equals [`HistoryEdit::base`].

use crate::{
    Archive, Effort, Exercise, MAX_EXERCISE_NOTE_CHARS, MAX_SET_NOTE_CHARS, MAX_SETS,
    MAX_WORKOUT_NOTE_CHARS, Pause, SetKind, SetPatch, Settings, ValidationError, Workout,
    WorkoutSet, apply_patch, catalog, clean_note, copy_values, require,
};

pub struct HistoryEdit {
    base: Workout,
    draft: Workout,
    catalog: Vec<Exercise>,
    settings: Settings,
    /// Finished sessions that started before the edited one; added exercises
    /// prefill only from these.
    earlier: Vec<Workout>,
}

fn missing_set() -> ValidationError {
    ValidationError("The set no longer exists.".into())
}

fn missing_exercise() -> ValidationError {
    ValidationError("The exercise no longer exists.".into())
}

impl HistoryEdit {
    /// Starts editing the finished workout `id` from `archive`.
    pub fn begin(archive: &Archive, id: &str) -> Result<Self, ValidationError> {
        let base = archive
            .workouts
            .iter()
            .find(|workout| workout.id == id)
            .cloned()
            .ok_or_else(|| ValidationError("The completed workout no longer exists.".into()))?;
        require(
            base.finished_ms.is_some(),
            "Edit the active workout from the workout screen.",
        )?;
        let earlier = archive
            .workouts
            .iter()
            .filter(|workout| workout.finished_ms.is_some() && workout.started_ms < base.started_ms)
            .cloned()
            .collect();
        Ok(Self {
            draft: base.clone(),
            base,
            catalog: catalog(&archive.exercises)?,
            settings: archive.settings.clone(),
            earlier,
        })
    }

    /// The workout as stored when editing began.
    pub fn base(&self) -> &Workout {
        &self.base
    }

    /// The edited workout.
    pub fn workout(&self) -> &Workout {
        &self.draft
    }

    pub fn is_changed(&self) -> bool {
        self.draft != self.base
    }

    /// Applies `change` to a copy and keeps it only if the result is valid.
    fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Workout) -> Result<T, ValidationError>,
    ) -> Result<T, ValidationError> {
        let mut next = self.draft.clone();
        let value = change(&mut next)?;
        require(
            next.completed_sets() > 0,
            "Keep at least one completed set, or delete the workout instead.",
        )?;
        next.validate()?;
        self.draft = next;
        Ok(value)
    }

    fn edit_set(
        &mut self,
        set_id: &str,
        change: impl FnOnce(crate::MeasureType, &mut WorkoutSet) -> Result<(), ValidationError>,
    ) -> Result<(), ValidationError> {
        self.change(|workout| {
            for row in &mut workout.exercises {
                if let Some(set) = row.sets.iter_mut().find(|set| set.id == set_id) {
                    return change(row.measure, set);
                }
            }
            Err(missing_set())
        })
    }

    /// Entered values and units for the set's performed measure.
    pub fn update_set(&mut self, set_id: &str, patch: SetPatch) -> Result<(), ValidationError> {
        self.edit_set(set_id, |measure, set| apply_patch(measure, set, patch))
    }

    /// Changing a set's kind makes a generated warm-up an ordinary set (spec 004, FR-009).
    pub fn set_kind(&mut self, set_id: &str, kind: SetKind) -> Result<(), ValidationError> {
        self.edit_set(set_id, |_, set| {
            if set.kind != kind {
                set.generated = false;
            }
            set.kind = kind;
            Ok(())
        })
    }

    pub fn set_effort(
        &mut self,
        set_id: &str,
        effort: Option<Effort>,
    ) -> Result<(), ValidationError> {
        if let Some(effort) = &effort {
            effort.validate()?;
        }
        self.edit_set(set_id, |_, set| {
            set.effort = effort;
            Ok(())
        })
    }

    pub fn set_note(&mut self, set_id: &str, note: Option<String>) -> Result<(), ValidationError> {
        let note = clean_note(note, MAX_SET_NOTE_CHARS)?;
        self.edit_set(set_id, |_, set| {
            set.note = note;
            Ok(())
        })
    }

    pub fn set_exercise_note(
        &mut self,
        workout_exercise_id: &str,
        note: Option<String>,
    ) -> Result<(), ValidationError> {
        let note = clean_note(note, MAX_EXERCISE_NOTE_CHARS)?;
        self.change(|workout| {
            let row = workout
                .exercises
                .iter_mut()
                .find(|row| row.id == workout_exercise_id)
                .ok_or_else(missing_exercise)?;
            row.note = note;
            Ok(())
        })
    }

    pub fn set_workout_note(&mut self, note: Option<String>) -> Result<(), ValidationError> {
        let note = clean_note(note, MAX_WORKOUT_NOTE_CHARS)?;
        self.change(|workout| {
            workout.note = note;
            Ok(())
        })
    }

    /// Replaces the start, finish, and paused intervals; every pause must be closed.
    pub fn set_timing(
        &mut self,
        started_ms: i64,
        finished_ms: i64,
        pauses: Vec<Pause>,
    ) -> Result<(), ValidationError> {
        require(
            pauses.iter().all(|pause| pause.end_ms.is_some()),
            "Each pause needs an end time.",
        )?;
        require(
            finished_ms >= started_ms,
            "The finish time must be after the start time.",
        )?;
        self.change(|workout| {
            workout.started_ms = started_ms;
            workout.finished_ms = Some(finished_ms);
            workout.pauses = pauses;
            Ok(())
        })
    }

    /// Adds a completed set copying the row's last set.
    pub fn add_set(&mut self, workout_exercise_id: &str) -> Result<(), ValidationError> {
        self.change(|workout| {
            let row = workout
                .exercises
                .iter_mut()
                .find(|row| row.id == workout_exercise_id)
                .ok_or_else(missing_exercise)?;
            require(
                row.sets.len() < MAX_SETS as usize,
                "This exercise already has 100 sets.",
            )?;
            let last = row.sets.last().ok_or_else(missing_set)?;
            let mut set = WorkoutSet::new(last.weight_kg, last.reps, last.kind);
            copy_values(last, &mut set);
            set.completed = true;
            row.sets.push(set);
            Ok(())
        })
    }

    /// Removes a set; removing a row's last completed set removes the row.
    pub fn remove_set(&mut self, set_id: &str) -> Result<(), ValidationError> {
        self.change(|workout| {
            let index = workout
                .exercises
                .iter()
                .position(|row| row.sets.iter().any(|set| set.id == set_id))
                .ok_or_else(missing_set)?;
            let row = &mut workout.exercises[index];
            row.sets.retain(|set| set.id != set_id);
            if !row.sets.iter().any(|set| set.completed) {
                workout.exercises.remove(index);
            }
            Ok(())
        })
    }

    /// Adds an exercise prefilled from earlier sessions; its sets are completed.
    pub fn add_exercise(&mut self, exercise_id: &str) -> Result<String, ValidationError> {
        let exercise = self
            .catalog
            .iter()
            .find(|exercise| exercise.id == exercise_id)
            .cloned()
            .ok_or_else(missing_exercise)?;
        let earlier = &self.earlier;
        let settings = &self.settings;
        let mut next = self.draft.clone();
        let id = next.push_exercise(&exercise, earlier, settings)?;
        if let Some(row) = next.exercises.iter_mut().find(|row| row.id == id) {
            for set in &mut row.sets {
                set.completed = true;
            }
        }
        next.validate()?;
        self.draft = next;
        Ok(id)
    }

    pub fn remove_exercise(&mut self, workout_exercise_id: &str) -> Result<(), ValidationError> {
        self.change(|workout| workout.drop_exercise(workout_exercise_id))
    }

    pub fn move_exercise(
        &mut self,
        workout_exercise_id: &str,
        to: usize,
    ) -> Result<(), ValidationError> {
        self.change(|workout| workout.reorder_exercise(workout_exercise_id, to))
    }

    pub fn move_set(&mut self, set_id: &str, to: usize) -> Result<(), ValidationError> {
        self.change(|workout| workout.reorder_set(set_id, to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ARCHIVE_VERSION, LoadPatch, MeasureType, WeightUnit, WorkoutExercise, active_ms, new_id,
    };

    const START: i64 = 1_700_000_000_000;
    const HOUR: i64 = 3_600_000;

    fn user(name: &str) -> Exercise {
        Exercise::user(name).expect("exercise")
    }

    fn set(weight_kg: f64, reps: u32, completed: bool) -> WorkoutSet {
        WorkoutSet {
            completed,
            weight_unit: Some(WeightUnit::Kg),
            ..WorkoutSet::new(weight_kg, reps, SetKind::Working)
        }
    }

    fn row(exercise: &Exercise, sets: Vec<WorkoutSet>) -> WorkoutExercise {
        WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: exercise.id.clone(),
            name: exercise.name.clone(),
            rest_seconds: 90,
            sets,
            note: None,
            measure: MeasureType::WeightReps,
        }
    }

    fn session(rows: Vec<WorkoutExercise>, started_ms: i64) -> Workout {
        let mut workout = Workout::empty("Evening workout", started_ms).expect("empty");
        workout.exercises = rows;
        workout.finished_ms = Some(started_ms + HOUR);
        workout
    }

    struct Fixture {
        archive: Archive,
        squat: Exercise,
        bench: Exercise,
        edited: String,
    }

    /// An earlier squat session, the edited session (squat 1000 kg typo and
    /// bench), and a later bench session.
    fn fixture() -> Fixture {
        let squat = user("Squat");
        let bench = user("Bench");
        let earlier = session(
            vec![row(&squat, vec![set(80.0, 5, true), set(85.0, 3, true)])],
            START,
        );
        let edited = session(
            vec![
                row(&squat, vec![set(1000.0, 5, true), set(100.0, 5, false)]),
                row(&bench, vec![set(60.0, 8, true)]),
            ],
            START + 24 * HOUR,
        );
        let later = session(
            vec![row(&squat, vec![set(120.0, 1, true)])],
            START + 48 * HOUR,
        );
        let id = edited.id.clone();
        Fixture {
            archive: Archive {
                imports: Vec::new(),
                version: ARCHIVE_VERSION,
                settings: Settings {
                    unit: WeightUnit::Kg,
                    ..serde_json::from_str(r#"{"unit":"Kg","rest_alerts":false}"#)
                        .expect("settings")
                },
                exercises: vec![squat.clone(), bench.clone()],
                routines: Vec::new(),
                workouts: vec![later, edited, earlier],
                layout: crate::RoutineLayout::default(),
            },
            squat,
            bench,
            edited: id,
        }
    }

    fn edit(fixture: &Fixture) -> HistoryEdit {
        HistoryEdit::begin(&fixture.archive, &fixture.edited).expect("begin")
    }

    fn first_set(edit: &HistoryEdit) -> String {
        edit.workout().exercises[0].sets[0].id.clone()
    }

    #[test]
    fn begin_refuses_active_and_missing_workouts_and_starts_unchanged() {
        let mut fixture = fixture();
        let edit = edit(&fixture);
        assert!(!edit.is_changed());
        assert_eq!(edit.workout(), edit.base());
        assert!(HistoryEdit::begin(&fixture.archive, "missing").is_err());
        fixture.archive.workouts[1].finished_ms = None;
        assert!(HistoryEdit::begin(&fixture.archive, &fixture.edited).is_err());
        let mut active = fixture.archive.workouts[1].clone();
        active.edited_ms = Some(active.started_ms + HOUR);
        assert!(
            active.validate().is_err(),
            "only finished workouts carry the edited mark"
        );
        active.finished_ms = Some(active.started_ms + HOUR);
        active.validate().expect("a finished workout may carry it");
    }

    #[test]
    fn a_kind_change_makes_a_generated_warm_up_ordinary_and_other_edits_keep_it() {
        let mut fixture = fixture();
        let workout = fixture
            .archive
            .workouts
            .iter_mut()
            .find(|workout| workout.id == fixture.edited)
            .expect("edited");
        // A generated warm-up last in its row, so Add set copies from it.
        let mut warmup = WorkoutSet::new(60.0, 3, SetKind::Warmup);
        (warmup.completed, warmup.generated) = (true, true);
        warmup.weight_unit = Some(WeightUnit::Kg);
        workout.exercises[1].sets.push(warmup);
        let mut edit = edit(&fixture);
        let row = edit.workout().exercises[1].id.clone();
        let id = edit.workout().exercises[1].sets[1].id.clone();
        edit.update_set(
            &id,
            SetPatch {
                reps: Some(4),
                ..SetPatch::default()
            },
        )
        .expect("reps");
        edit.set_note(&id, Some("easy".into())).expect("note");
        edit.set_kind(&id, SetKind::Warmup).expect("same kind");
        assert!(edit.workout().exercises[1].sets[1].generated, "kept");
        edit.add_set(&row).expect("add");
        let added = &edit.workout().exercises[1].sets[2];
        assert_eq!((added.kind, added.generated), (SetKind::Warmup, false));
        edit.set_kind(&id, SetKind::Working).expect("kind");
        let set = &edit.workout().exercises[1].sets[1];
        assert_eq!((set.kind, set.generated), (SetKind::Working, false));
    }

    #[test]
    fn values_units_kind_effort_and_notes_change_and_invalid_input_leaves_the_draft() {
        let fixture = fixture();
        let mut edit = edit(&fixture);
        let id = first_set(&edit);
        let pounds = SetPatch {
            load: Some(LoadPatch::Set {
                value: 225.0,
                unit: WeightUnit::Lb,
            }),
            ..SetPatch::default()
        };
        edit.update_set(&id, pounds).expect("load");
        let set = &edit.workout().exercises[0].sets[0];
        assert_eq!(set.weight_unit, Some(WeightUnit::Lb));
        assert!((WeightUnit::Lb.from_kg(set.weight_kg) - 225.0).abs() < 1e-9);
        edit.set_kind(&id, SetKind::Warmup).expect("kind");
        edit.set_effort(&id, Some(Effort::Rpe(8.5)))
            .expect("effort");
        edit.set_note(&id, Some(" typo fixed ".into()))
            .expect("set note");
        let row = edit.workout().exercises[0].id.clone();
        edit.set_exercise_note(&row, Some("belt".into()))
            .expect("exercise note");
        edit.set_workout_note(Some("gym".into()))
            .expect("workout note");
        assert!(edit.is_changed());
        let set = &edit.workout().exercises[0].sets[0];
        assert_eq!(
            (set.kind, set.effort, set.note.as_deref()),
            (SetKind::Warmup, Some(Effort::Rpe(8.5)), Some("typo fixed"))
        );

        let before = edit.workout().clone();
        let zero_reps = SetPatch {
            reps: Some(0),
            ..SetPatch::default()
        };
        assert!(edit.update_set(&id, zero_reps).is_err());
        assert!(edit.set_effort(&id, Some(Effort::Rpe(11.0))).is_err());
        assert!(
            edit.set_note(&id, Some("x".repeat(MAX_SET_NOTE_CHARS + 1)))
                .is_err()
        );
        assert!(
            edit.set_workout_note(Some("x".repeat(MAX_WORKOUT_NOTE_CHARS + 1)))
                .is_err()
        );
        assert!(edit.set_kind("missing", SetKind::Drop).is_err());
        assert_eq!(
            edit.workout(),
            &before,
            "failed operations leave the draft unchanged"
        );
    }

    #[test]
    fn timing_follows_the_session_rules_and_updates_duration() {
        let fixture = fixture();
        let mut edit = edit(&fixture);
        let start = edit.workout().started_ms;
        let pause = Pause {
            start_ms: start + 10 * 60_000,
            end_ms: Some(start + 20 * 60_000),
        };
        edit.set_timing(start, start + 65 * 60_000, vec![pause])
            .expect("timing");
        let workout = edit.workout();
        assert_eq!(
            active_ms(workout.started_ms, workout.finished_ms, &workout.pauses, 0),
            55 * 60_000
        );
        let before = edit.workout().clone();
        assert!(
            edit.set_timing(start, start - 1, Vec::new()).is_err(),
            "finish before start"
        );
        let outside = Pause {
            start_ms: start + 70 * 60_000,
            end_ms: Some(start + 80 * 60_000),
        };
        assert!(
            edit.set_timing(start, start + 65 * 60_000, vec![outside])
                .is_err()
        );
        let first = Pause {
            start_ms: start + 10,
            end_ms: Some(start + 30),
        };
        let overlapping = Pause {
            start_ms: start + 20,
            end_ms: Some(start + 40),
        };
        assert!(
            edit.set_timing(start, start + HOUR, vec![first, overlapping])
                .is_err()
        );
        let open = Pause {
            start_ms: start + 10,
            end_ms: None,
        };
        assert!(edit.set_timing(start, start + HOUR, vec![open]).is_err());
        assert_eq!(edit.workout(), &before);
    }

    #[test]
    fn sets_and_exercises_are_added_removed_and_reordered() {
        let fixture = fixture();
        let mut edit = edit(&fixture);
        let squat_row = edit.workout().exercises[0].id.clone();
        edit.add_set(&squat_row).expect("add set");
        let sets = &edit.workout().exercises[0].sets;
        assert_eq!(sets.len(), 3);
        assert!(sets[2].completed, "added sets are completed");
        assert_eq!(
            sets[2].weight_kg, sets[1].weight_kg,
            "copies the row's last set"
        );
        assert_ne!(sets[2].id, sets[1].id);

        let last = sets[2].id.clone();
        edit.move_set(&last, 0).expect("move set");
        assert_eq!(edit.workout().exercises[0].sets[0].id, last);
        let bench_row = edit.workout().exercises[1].id.clone();
        edit.move_exercise(&bench_row, 0).expect("move exercise");
        assert_eq!(edit.workout().exercises[0].id, bench_row);
        assert!(edit.move_exercise(&bench_row, 5).is_err());

        edit.remove_exercise(&bench_row).expect("remove exercise");
        assert_eq!(edit.workout().exercises.len(), 1);
        assert!(
            edit.workout().exercises[0]
                .sets
                .iter()
                .any(|set| !set.completed),
            "hidden incomplete sets stay"
        );
    }

    #[test]
    fn removing_the_last_completed_set_removes_its_row_but_never_the_last_completed_set() {
        let fixture = fixture();
        let mut edit = edit(&fixture);
        let bench_set = edit.workout().exercises[1].sets[0].id.clone();
        edit.remove_set(&bench_set).expect("remove bench set");
        assert_eq!(
            edit.workout().exercises.len(),
            1,
            "the bench row went with its only set"
        );
        let squat_set = first_set(&edit);
        let error = edit.remove_set(&squat_set).expect_err("last completed set");
        assert!(error.0.contains("delete the workout"));
        assert_eq!(edit.workout().completed_sets(), 1);
    }

    #[test]
    fn added_exercises_prefill_only_from_earlier_sessions_and_refuse_archived_ones() {
        let mut fixture = fixture();
        let mut edit = edit(&fixture);
        let id = edit.add_exercise(&fixture.squat.id).expect("add squat");
        let row = edit
            .workout()
            .exercises
            .iter()
            .find(|row| row.id == id)
            .expect("row");
        // A second squat row matches a second row in the earlier session, which has
        // none, so it gets one default set; the later 120 kg session is never used.
        assert!(row.sets.iter().all(|set| set.completed));
        assert!(row.sets.iter().all(|set| set.weight_kg != 120.0));
        assert!(edit.add_exercise("missing").is_err());

        fixture.archive.exercises[1].archived = true;
        let mut edit = HistoryEdit::begin(&fixture.archive, &fixture.edited).expect("begin");
        assert!(edit.add_exercise(&fixture.bench.id).is_err());
    }

    #[test]
    fn an_added_first_occurrence_copies_the_earlier_session() {
        let fixture = fixture();
        let mut edit = edit(&fixture);
        let squat_row = edit.workout().exercises[0].id.clone();
        edit.remove_exercise(&squat_row).expect("remove squat");
        let id = edit.add_exercise(&fixture.squat.id).expect("add squat");
        let row = edit
            .workout()
            .exercises
            .iter()
            .find(|row| row.id == id)
            .expect("row");
        let values: Vec<(f64, u32)> = row
            .sets
            .iter()
            .map(|set| (set.weight_kg, set.reps))
            .collect();
        assert_eq!(values, vec![(80.0, 5), (85.0, 3)]);
    }

    #[test]
    fn edits_never_change_identity_routine_link_or_the_edited_mark() {
        let fixture = fixture();
        let mut edit = edit(&fixture);
        let id = first_set(&edit);
        edit.set_kind(&id, SetKind::Drop).expect("kind");
        let (base, draft) = (edit.base(), edit.workout());
        assert_eq!(
            (
                &draft.id,
                &draft.routine_id,
                &draft.routine_name,
                draft.edited_ms
            ),
            (
                &base.id,
                &base.routine_id,
                &base.routine_name,
                base.edited_ms
            )
        );
    }
}
