use std::path::Path;
use std::sync::{Arc, Mutex};

use rook_core as core;
use rook_db::{DataError, Database};
use thiserror::Error;

uniffi::setup_scaffolding!();

#[derive(Debug, Error, uniffi::Error)]
pub enum RookError {
    #[error("{message}")]
    Operation { message: String },
    #[error("{message}")]
    Backup { message: String },
    #[error("{message}")]
    Storage { message: String },
    #[error("{message}")]
    ExistingStore { message: String },
}

impl From<DataError> for RookError {
    fn from(error: DataError) -> Self {
        let message = error.to_string();
        match error {
            DataError::Crypto | DataError::Backup(_) => Self::Backup { message },
            DataError::Sql(_) | DataError::Io(_) => Self::Storage { message },
            DataError::ExistingStore(_) => Self::ExistingStore { message },
            _ => Self::Operation { message },
        }
    }
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum WeightUnit {
    Kg,
    Lb,
}

impl From<WeightUnit> for core::WeightUnit {
    fn from(value: WeightUnit) -> Self {
        match value {
            WeightUnit::Kg => Self::Kg,
            WeightUnit::Lb => Self::Lb,
        }
    }
}

impl From<core::WeightUnit> for WeightUnit {
    fn from(value: core::WeightUnit) -> Self {
        match value {
            core::WeightUnit::Kg => Self::Kg,
            core::WeightUnit::Lb => Self::Lb,
        }
    }
}

macro_rules! mirror_enum {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, uniffi::Enum)]
        pub enum $name {
            $($variant),+
        }

        impl From<core::$name> for $name {
            fn from(value: core::$name) -> Self {
                match value {
                    $(core::$name::$variant => Self::$variant),+
                }
            }
        }

        impl From<$name> for core::$name {
            fn from(value: $name) -> Self {
                match value {
                    $($name::$variant => Self::$variant),+
                }
            }
        }
    };
}

mirror_enum!(MeasureType { WeightReps });
mirror_enum!(SetKind {
    Warmup,
    Working,
    Drop,
    Failure
});
mirror_enum!(EffortScale { Off, Rpe, Rir });

/// Effort as entered: RPE 1–10 in half steps or RIR 0–10.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum Effort {
    Rpe { value: f64 },
    Rir { value: u32 },
}

impl From<core::Effort> for Effort {
    fn from(value: core::Effort) -> Self {
        match value {
            core::Effort::Rpe(value) => Self::Rpe { value },
            core::Effort::Rir(value) => Self::Rir { value },
        }
    }
}

impl From<Effort> for core::Effort {
    fn from(value: Effort) -> Self {
        match value {
            Effort::Rpe { value } => Self::Rpe(value),
            Effort::Rir { value } => Self::Rir(value),
        }
    }
}
mirror_enum!(Equipment {
    Barbell,
    Dumbbell,
    Kettlebell,
    Machine,
    Cable,
    SmithMachine,
    Bodyweight,
    Band,
    Other,
});
mirror_enum!(Muscle {
    Chest,
    UpperBack,
    Lats,
    LowerBack,
    Traps,
    FrontDelts,
    SideDelts,
    RearDelts,
    Biceps,
    Triceps,
    Forearms,
    Abs,
    Obliques,
    Glutes,
    Quads,
    Hamstrings,
    Adductors,
    Abductors,
    Calves,
    Neck,
});

#[derive(uniffi::Record)]
pub struct Exercise {
    pub id: String,
    pub name: String,
    pub measure: MeasureType,
    pub equipment: Option<Equipment>,
    pub primary_muscles: Vec<Muscle>,
    pub secondary_muscles: Vec<Muscle>,
    pub archived: bool,
    /// From the bundled starter library rather than created by the user.
    pub bundled: bool,
}

impl From<core::Exercise> for Exercise {
    fn from(value: core::Exercise) -> Self {
        Self {
            bundled: core::is_library_id(&value.id),
            id: value.id,
            name: value.name,
            measure: value.measure.into(),
            equipment: value.equipment.map(Into::into),
            primary_muscles: value.primary_muscles.into_iter().map(Into::into).collect(),
            secondary_muscles: value
                .secondary_muscles
                .into_iter()
                .map(Into::into)
                .collect(),
            archived: value.archived,
        }
    }
}

impl From<Exercise> for core::Exercise {
    fn from(value: Exercise) -> Self {
        Self {
            id: value.id,
            name: value.name,
            measure: value.measure.into(),
            equipment: value.equipment.map(Into::into),
            primary_muscles: value.primary_muscles.into_iter().map(Into::into).collect(),
            secondary_muscles: value
                .secondary_muscles
                .into_iter()
                .map(Into::into)
                .collect(),
            archived: value.archived,
        }
    }
}

/// Editable fields of a user exercise; measure stays weight × reps until #20.
#[derive(uniffi::Record)]
pub struct ExerciseInput {
    pub name: String,
    pub equipment: Option<Equipment>,
    pub primary_muscles: Vec<Muscle>,
    pub secondary_muscles: Vec<Muscle>,
}

impl From<ExerciseInput> for core::ExerciseInput {
    fn from(value: ExerciseInput) -> Self {
        Self {
            name: value.name,
            equipment: value.equipment.map(Into::into),
            primary_muscles: value.primary_muscles.into_iter().map(Into::into).collect(),
            secondary_muscles: value
                .secondary_muscles
                .into_iter()
                .map(Into::into)
                .collect(),
        }
    }
}

/// Stored work that references one exercise.
#[derive(uniffi::Record)]
pub struct ExerciseUsage {
    pub exercise_id: String,
    pub routines: u32,
    pub sessions: u32,
    pub completed_sets: u32,
    pub last_finished_ms: Option<i64>,
    pub in_active_workout: bool,
}

impl From<core::ExerciseUsage> for ExerciseUsage {
    fn from(value: core::ExerciseUsage) -> Self {
        Self {
            exercise_id: value.exercise_id,
            routines: value.routines,
            sessions: value.sessions,
            completed_sets: value.completed_sets,
            last_finished_ms: value.last_finished_ms,
            in_active_workout: value.in_active_workout,
        }
    }
}

/// What a merge moves; pass `fingerprint` back to confirm this exact preview.
#[derive(uniffi::Record)]
pub struct MergePreview {
    pub source_ids: Vec<String>,
    pub source_names: Vec<String>,
    pub target_id: String,
    pub target_name: String,
    /// Combined usage of every source; `exercise_id` is empty.
    pub sources: ExerciseUsage,
    pub fingerprint: String,
}

#[derive(uniffi::Record)]
pub struct CreatedExercise {
    pub exercise_id: String,
    pub snapshot: Snapshot,
}

#[derive(uniffi::Record)]
pub struct ExerciseDraft {
    pub id: Option<String>,
    pub exercise_id: Option<String>,
    pub name: String,
    pub sets: u32,
    pub reps: u32,
    pub weight_kg: f64,
    pub rest_seconds: u32,
}

/// A routine entry; `name` is resolved from the exercise catalog.
#[derive(uniffi::Record)]
pub struct ExercisePlan {
    pub id: String,
    pub exercise_id: String,
    pub name: String,
    pub sets: u32,
    pub reps: u32,
    pub weight_kg: f64,
    pub rest_seconds: u32,
}

#[derive(uniffi::Record)]
pub struct Routine {
    pub id: String,
    pub name: String,
    pub exercises: Vec<ExercisePlan>,
}

#[derive(uniffi::Record)]
pub struct WorkoutSet {
    pub id: String,
    pub weight_kg: f64,
    pub reps: u32,
    pub completed: bool,
    pub kind: SetKind,
    pub effort: Option<Effort>,
    pub note: Option<String>,
}

#[derive(uniffi::Record)]
pub struct WorkoutExercise {
    pub id: String,
    pub template_id: String,
    pub exercise_id: String,
    pub name: String,
    pub rest_seconds: u32,
    pub sets: Vec<WorkoutSet>,
    pub note: Option<String>,
}

#[derive(uniffi::Record)]
pub struct Workout {
    pub id: String,
    pub routine_id: String,
    pub routine_name: String,
    pub started_ms: i64,
    pub finished_ms: Option<i64>,
    pub rest_end_ms: Option<i64>,
    pub exercises: Vec<WorkoutExercise>,
    pub note: Option<String>,
    pub completed_sets: u32,
    /// Working volume: completed sets other than warm-ups.
    pub volume_kg: f64,
}

#[derive(uniffi::Record)]
pub struct Snapshot {
    pub unit: WeightUnit,
    pub rest_alerts: bool,
    pub effort_scale: EffortScale,
    pub exercises: Vec<Exercise>,
    /// Usage for exercises that routines or workouts reference.
    pub usage: Vec<ExerciseUsage>,
    pub routines: Vec<Routine>,
    pub history: Vec<Workout>,
    pub active: Option<Workout>,
}

impl Routine {
    fn resolve(value: core::Routine, catalog: &[core::Exercise]) -> Self {
        Self {
            id: value.id,
            name: value.name,
            exercises: value
                .exercises
                .into_iter()
                .map(|plan| ExercisePlan {
                    name: catalog
                        .iter()
                        .find(|exercise| exercise.id == plan.exercise_id)
                        .map(|exercise| exercise.name.clone())
                        .unwrap_or_default(),
                    id: plan.id,
                    exercise_id: plan.exercise_id,
                    sets: plan.sets,
                    reps: plan.reps,
                    weight_kg: plan.weight_kg,
                    rest_seconds: plan.rest_seconds,
                })
                .collect(),
        }
    }
}

impl From<core::Workout> for Workout {
    fn from(value: core::Workout) -> Self {
        let completed_sets = value.completed_sets();
        let volume_kg = value.volume_kg();
        Self {
            id: value.id,
            routine_id: value.routine_id,
            routine_name: value.routine_name,
            started_ms: value.started_ms,
            finished_ms: value.finished_ms,
            rest_end_ms: value.rest_end_ms,
            completed_sets,
            volume_kg,
            note: value.note,
            exercises: value
                .exercises
                .into_iter()
                .map(|exercise| WorkoutExercise {
                    id: exercise.id,
                    template_id: exercise.template_id,
                    exercise_id: exercise.exercise_id,
                    name: exercise.name,
                    rest_seconds: exercise.rest_seconds,
                    sets: exercise
                        .sets
                        .into_iter()
                        .map(|set| WorkoutSet {
                            id: set.id,
                            weight_kg: set.weight_kg,
                            reps: set.reps,
                            completed: set.completed,
                            kind: set.kind.into(),
                            effort: set.effort.map(Into::into),
                            note: set.note,
                        })
                        .collect(),
                    note: exercise.note,
                })
                .collect(),
        }
    }
}

fn snapshot(database: &Database) -> Result<Snapshot, RookError> {
    let archive = database.archive()?;
    let usage = core::exercise_usage(&archive)
        .into_iter()
        .map(Into::into)
        .collect();
    let mut history = Vec::new();
    let mut active = None;
    for workout in archive.workouts {
        if workout.finished_ms.is_some() {
            history.push(workout.into());
        } else {
            active = Some(workout.into());
        }
    }
    let catalog = core::catalog(&archive.exercises).map_err(DataError::from)?;
    // Archive validation guarantees every plan resolves to a catalog exercise.
    let mut routines: Vec<Routine> = archive
        .routines
        .into_iter()
        .map(|routine| Routine::resolve(routine, &catalog))
        .collect();
    routines.sort_by_key(|routine| routine.name.to_lowercase());
    let mut exercises: Vec<Exercise> = catalog.into_iter().map(Into::into).collect();
    exercises.sort_by_key(|exercise| exercise.name.to_lowercase());
    Ok(Snapshot {
        unit: archive.settings.unit.into(),
        rest_alerts: archive.settings.rest_alerts,
        effort_scale: archive.settings.effort_scale.into(),
        exercises,
        usage,
        routines,
        history,
        active,
    })
}

#[derive(uniffi::Object)]
pub struct RookEngine {
    database: Mutex<Option<Database>>,
}

impl RookEngine {
    fn with_database<T>(
        &self,
        operation: impl FnOnce(&mut Database) -> Result<T, RookError>,
    ) -> Result<T, RookError> {
        let mut guard = self.database.lock().map_err(|_| RookError::Operation {
            message: "The database worker failed. Close and reopen rook.".into(),
        })?;
        let database = guard.as_mut().ok_or_else(|| RookError::Operation {
            message: "rook is locked. Unlock the device and reopen the app.".into(),
        })?;
        operation(database)
    }
}

#[uniffi::export]
impl RookEngine {
    #[uniffi::constructor]
    pub fn new(path: String, key: Vec<u8>) -> Result<Arc<Self>, RookError> {
        Ok(Arc::new(Self {
            database: Mutex::new(Some(Database::open(Path::new(&path), key)?)),
        }))
    }

    #[uniffi::constructor]
    pub fn open_existing(path: String, key: Vec<u8>) -> Result<Arc<Self>, RookError> {
        Ok(Arc::new(Self {
            database: Mutex::new(Some(Database::open_existing(Path::new(&path), key)?)),
        }))
    }

    #[uniffi::constructor]
    pub fn create_restored_with_id(
        path: String,
        key: Vec<u8>,
        ciphertext: Vec<u8>,
        passphrase: String,
        operation_id: String,
    ) -> Result<Arc<Self>, RookError> {
        Ok(Arc::new(Self {
            database: Mutex::new(Some(Database::create_restored_with_id(
                Path::new(&path),
                key,
                ciphertext,
                passphrase,
                operation_id,
            )?)),
        }))
    }

    pub fn restore_receipt(&self) -> Result<Option<String>, RookError> {
        self.with_database(|database| Ok(database.restore_receipt()?))
    }

    pub fn matches_backup(
        &self,
        ciphertext: Vec<u8>,
        passphrase: String,
    ) -> Result<bool, RookError> {
        let archive = rook_db::decrypt_backup(&ciphertext, passphrase)?;
        self.with_database(|database| Ok(database.archive()? == archive))
    }

    pub fn restore_backup_with_id(
        &self,
        ciphertext: Vec<u8>,
        passphrase: String,
        operation_id: String,
    ) -> Result<(), RookError> {
        self.with_database(|database| {
            Ok(database.restore_backup_with_id(ciphertext, passphrase, operation_id)?)
        })
    }

    #[uniffi::constructor]
    pub fn create_restored(
        path: String,
        key: Vec<u8>,
        ciphertext: Vec<u8>,
        passphrase: String,
    ) -> Result<Arc<Self>, RookError> {
        Ok(Arc::new(Self {
            database: Mutex::new(Some(Database::create_restored(
                Path::new(&path),
                key,
                ciphertext,
                passphrase,
            )?)),
        }))
    }

    pub fn read_snapshot(&self) -> Result<Snapshot, RookError> {
        self.with_database(|database| snapshot(database))
    }

    pub fn close(&self) -> Result<(), RookError> {
        let mut guard = self.database.lock().map_err(|_| RookError::Operation {
            message: "The database worker failed. Close and reopen rook.".into(),
        })?;
        if let Some(database) = guard.take()
            && let Err((database, error)) = database.close()
        {
            *guard = Some(database);
            return Err(error.into());
        }
        Ok(())
    }

    pub fn save_routine(
        &self,
        id: Option<String>,
        name: String,
        exercises: Vec<ExerciseDraft>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.save_routine(
                id,
                name,
                exercises
                    .into_iter()
                    .map(|exercise| core::ExerciseDraft {
                        id: exercise.id,
                        exercise_id: exercise.exercise_id,
                        name: exercise.name,
                        sets: exercise.sets,
                        reps: exercise.reps,
                        weight_kg: exercise.weight_kg,
                        rest_seconds: exercise.rest_seconds,
                    })
                    .collect(),
            )?;
            snapshot(database)
        })
    }

    pub fn create_exercise(&self, input: ExerciseInput) -> Result<CreatedExercise, RookError> {
        self.with_database(|database| {
            let exercise_id = database.create_exercise(input.into())?;
            Ok(CreatedExercise {
                exercise_id,
                snapshot: snapshot(database)?,
            })
        })
    }

    pub fn update_exercise(&self, id: String, input: ExerciseInput) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.update_exercise(&id, input.into())?;
            snapshot(database)
        })
    }

    pub fn set_exercise_archived(&self, id: String, archived: bool) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_exercise_archived(&id, archived)?;
            snapshot(database)
        })
    }

    pub fn merge_preview(
        &self,
        source_ids: Vec<String>,
        target_id: String,
    ) -> Result<MergePreview, RookError> {
        self.with_database(|database| {
            let preview = database.merge_preview(&source_ids, &target_id)?;
            Ok(MergePreview {
                source_ids: preview.source_ids,
                source_names: preview.source_names,
                target_id: preview.target_id,
                target_name: preview.target_name,
                sources: preview.sources.into(),
                fingerprint: preview.fingerprint,
            })
        })
    }

    pub fn merge_exercises(
        &self,
        source_ids: Vec<String>,
        target_id: String,
        fingerprint: String,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.merge_exercises(&source_ids, &target_id, &fingerprint)?;
            snapshot(database)
        })
    }

    pub fn delete_routine(&self, id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.delete_routine(&id)?;
            snapshot(database)
        })
    }

    pub fn start_workout(&self, routine_id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.start_workout(&routine_id)?;
            snapshot(database)
        })
    }

    pub fn update_set(
        &self,
        set_id: String,
        weight: f64,
        unit: WeightUnit,
        reps: u32,
        completed: Option<bool>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.update_set(
                &set_id,
                core::WeightUnit::from(unit).to_kg(weight),
                reps,
                completed,
            )?;
            snapshot(database)
        })
    }

    pub fn add_set(&self, exercise_id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.add_set(&exercise_id)?;
            snapshot(database)
        })
    }

    pub fn set_completed(&self, set_id: String, completed: bool) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_completed(&set_id, completed)?;
            snapshot(database)
        })
    }

    pub fn remove_set(&self, set_id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.remove_set(&set_id)?;
            snapshot(database)
        })
    }

    pub fn adjust_rest(&self, additional_seconds: u32) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.adjust_rest(additional_seconds)?;
            snapshot(database)
        })
    }

    pub fn skip_rest(&self) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.skip_rest()?;
            snapshot(database)
        })
    }

    pub fn finish_workout(&self) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.finish_workout()?;
            snapshot(database)
        })
    }

    pub fn discard_workout(&self) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.discard_workout()?;
            snapshot(database)
        })
    }

    pub fn delete_workout(&self, id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.delete_workout(&id)?;
            snapshot(database)
        })
    }

    pub fn update_settings(
        &self,
        unit: WeightUnit,
        rest_alerts: bool,
        effort_scale: EffortScale,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.update_settings(core::Settings {
                unit: unit.into(),
                rest_alerts,
                effort_scale: effort_scale.into(),
            })?;
            snapshot(database)
        })
    }

    pub fn set_set_kind(&self, set_id: String, kind: SetKind) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_set_kind(&set_id, kind.into())?;
            snapshot(database)
        })
    }

    pub fn set_set_effort(
        &self,
        set_id: String,
        effort: Option<Effort>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_set_effort(&set_id, effort.map(Into::into))?;
            snapshot(database)
        })
    }

    pub fn set_set_note(
        &self,
        set_id: String,
        note: Option<String>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_set_note(&set_id, note)?;
            snapshot(database)
        })
    }

    pub fn set_exercise_note(
        &self,
        workout_exercise_id: String,
        note: Option<String>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_exercise_note(&workout_exercise_id, note)?;
            snapshot(database)
        })
    }

    pub fn set_workout_note(&self, note: Option<String>) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_workout_note(note)?;
            snapshot(database)
        })
    }

    pub fn export_backup(&self, passphrase: String) -> Result<Vec<u8>, RookError> {
        self.with_database(|database| Ok(database.export_backup(passphrase)?))
    }

    pub fn restore_backup(
        &self,
        ciphertext: Vec<u8>,
        passphrase: String,
        confirmed: bool,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.restore_backup(ciphertext, passphrase, confirmed)?;
            snapshot(database)
        })
    }
}

#[uniffi::export]
pub fn validate_backup(ciphertext: Vec<u8>, passphrase: String) -> Result<(), RookError> {
    rook_db::decrypt_backup(&ciphertext, passphrase)?;
    Ok(())
}

/// Character limits Rust enforces for notes, for display only.
#[derive(uniffi::Record)]
pub struct NoteLimits {
    pub set: u32,
    pub exercise: u32,
    pub workout: u32,
}

#[uniffi::export]
pub fn note_limits() -> NoteLimits {
    NoteLimits {
        set: core::MAX_SET_NOTE_CHARS as u32,
        exercise: core::MAX_EXERCISE_NOTE_CHARS as u32,
        workout: core::MAX_WORKOUT_NOTE_CHARS as u32,
    }
}

/// Searches a snapshot catalog (user and bundled exercises) without storage access.
#[uniffi::export]
pub fn search_exercises(
    exercises: Vec<Exercise>,
    query: String,
    muscle: Option<Muscle>,
    equipment: Option<Equipment>,
) -> Result<Vec<Exercise>, RookError> {
    let catalog: Vec<core::Exercise> = exercises.into_iter().map(Into::into).collect();
    let results = core::search_exercises(
        &catalog,
        &query,
        muscle.map(Into::into),
        equipment.map(Into::into),
    )
    .map_err(|error| RookError::Operation {
        message: error.to_string(),
    })?;
    Ok(results.into_iter().cloned().map(Into::into).collect())
}

#[uniffi::export]
pub fn display_weight(weight_kg: f64, unit: WeightUnit) -> Result<f64, RookError> {
    core::validate_values(weight_kg, 1).map_err(|error| RookError::Operation {
        message: error.to_string(),
    })?;
    let displayed = core::WeightUnit::from(unit).from_kg(weight_kg);
    if !displayed.is_finite() {
        return Err(RookError::Operation {
            message: "This value cannot be represented in the selected unit.".into(),
        });
    }
    Ok(displayed)
}

#[uniffi::export]
pub fn canonical_weight(weight: f64, unit: WeightUnit) -> Result<f64, RookError> {
    let kg = core::WeightUnit::from(unit).to_kg(weight);
    core::validate_values(kg, 1).map_err(|error| RookError::Operation {
        message: error.to_string(),
    })?;
    Ok(kg)
}
