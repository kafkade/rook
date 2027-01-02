use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub mod export;
mod history;
pub mod import;
mod library;
mod live;
mod manage;
mod measure;
mod organize;
mod plates;
mod progress;
mod records;
pub mod reminders;
mod session;
mod warmups;
pub use history::*;
pub use library::*;
pub use manage::*;
pub use measure::*;
pub use organize::*;
pub use plates::*;
pub use progress::*;
pub use records::*;
pub use session::{active_ms, paused_ms};
pub use warmups::*;

pub const MAX_EXERCISES: usize = 50;
pub const MAX_SETS: u32 = 100;
pub const MAX_REST_SECONDS: u32 = 3_600;
pub const KG_PER_POUND: f64 = 0.453_592_37;
pub const ARCHIVE_VERSION: u32 = 13;
/// Rest for an exercise added mid-workout that was never performed before.
pub const DEFAULT_REST_SECONDS: u32 = 90;
pub const MAX_SET_NOTE_CHARS: usize = 500;
pub const MAX_EXERCISE_NOTE_CHARS: usize = 1_000;
pub const MAX_WORKOUT_NOTE_CHARS: usize = 2_000;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct ValidationError(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeightUnit {
    Kg,
    Lb,
}

impl WeightUnit {
    pub fn to_kg(self, value: f64) -> f64 {
        match self {
            Self::Kg => value,
            Self::Lb => value * KG_PER_POUND,
        }
    }

    pub fn from_kg(self, value: f64) -> f64 {
        match self {
            Self::Kg => value,
            Self::Lb => value / KG_PER_POUND,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub unit: WeightUnit,
    pub rest_alerts: bool,
    /// Which effort scale the set editor offers; recorded values keep their own scale.
    #[serde(default, skip_serializing_if = "EffortScale::is_off")]
    pub effort_scale: EffortScale,
    /// Completing a set starts its exercise's rest.
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub auto_start_rest: bool,
    /// The rest countdown appears as a Live Activity on the Lock Screen.
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub rest_live_activity: bool,
    /// Lock Screen rest surfaces name the exercise; otherwise they stay generic (ADR 0008).
    #[serde(default, skip_serializing_if = "is_disabled")]
    pub lock_screen_detail: bool,
    /// Remembered rest per exercise ID, set from the active workout.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rest_defaults: BTreeMap<String, u32>,
    /// Plate inventories and remembered bars (spec 003); omitted while default.
    #[serde(default, skip_serializing_if = "PlateSettings::is_default")]
    pub plates: PlateSettings,
    /// The warm-up scheme (spec 004); omitted while default.
    #[serde(default, skip_serializing_if = "WarmupScheme::is_default")]
    pub warmups: WarmupScheme,
}

fn enabled() -> bool {
    true
}

fn is_enabled(value: &bool) -> bool {
    *value
}

fn is_disabled(value: &bool) -> bool {
    !*value
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            unit: WeightUnit::Kg,
            rest_alerts: false,
            effort_scale: EffortScale::Off,
            auto_start_rest: true,
            rest_live_activity: true,
            lock_screen_detail: false,
            rest_defaults: BTreeMap::new(),
            plates: PlateSettings::default(),
            warmups: WarmupScheme::default(),
        }
    }
}

/// Preferences to change; `None` keeps the stored value, so concurrent
/// changes to different preferences never overwrite each other.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PreferencesPatch {
    pub unit: Option<WeightUnit>,
    pub rest_alerts: Option<bool>,
    pub effort_scale: Option<EffortScale>,
    pub auto_start_rest: Option<bool>,
    pub rest_live_activity: Option<bool>,
    pub lock_screen_detail: Option<bool>,
}

impl Settings {
    pub fn apply(&mut self, patch: PreferencesPatch) {
        if let Some(value) = patch.unit {
            self.unit = value;
        }
        if let Some(value) = patch.rest_alerts {
            self.rest_alerts = value;
        }
        if let Some(value) = patch.effort_scale {
            self.effort_scale = value;
        }
        if let Some(value) = patch.auto_start_rest {
            self.auto_start_rest = value;
        }
        if let Some(value) = patch.rest_live_activity {
            self.rest_live_activity = value;
        }
        if let Some(value) = patch.lock_screen_detail {
            self.lock_screen_detail = value;
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffortScale {
    #[default]
    Off,
    Rpe,
    Rir,
}

impl EffortScale {
    fn is_off(&self) -> bool {
        *self == Self::Off
    }
}

/// Warm-up sets are excluded from working volume and records (ADR 0005).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetKind {
    Warmup,
    #[default]
    Working,
    Drop,
    Failure,
}

impl SetKind {
    fn is_working(&self) -> bool {
        *self == Self::Working
    }
}

/// Effort as entered: RPE 1–10 in half steps or RIR 0–10. Never inferred.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "scale", content = "value")]
pub enum Effort {
    Rpe(f64),
    Rir(u32),
}

impl Effort {
    pub fn validate(&self) -> Result<(), ValidationError> {
        match *self {
            Self::Rpe(value) => require(
                value.is_finite() && (1.0..=10.0).contains(&value) && (value * 2.0).fract() == 0.0,
                "RPE must be between 1 and 10 in steps of 0.5.",
            ),
            Self::Rir(value) => require(value <= 10, "RIR must be between 0 and 10."),
        }
    }
}

/// Trims a note and treats blank text as no note. Notes are workout content:
/// they are never logged and leave the device only in backups or exports.
pub fn clean_note(note: Option<String>, limit: usize) -> Result<Option<String>, ValidationError> {
    let Some(note) = note else { return Ok(None) };
    let trimmed = note.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    require(
        trimmed.chars().count() <= limit,
        &format!("Notes can have at most {limit} characters."),
    )?;
    Ok(Some(trimmed.to_owned()))
}

fn validate_note(note: &Option<String>, limit: usize) -> Result<(), ValidationError> {
    if let Some(text) = note {
        require(
            clean_note(Some(text.clone()), limit)?.as_deref() == Some(text.as_str()),
            "A note is blank or has surrounding whitespace.",
        )?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasureType {
    #[default]
    WeightReps,
    /// Bodyweight repetitions with optional added (+) or assisted (−) load.
    BodyweightReps,
    Reps,
    Duration,
    Distance,
    DistanceDuration,
}

impl MeasureType {
    fn is_weight_reps(&self) -> bool {
        *self == Self::WeightReps
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Equipment {
    Barbell,
    Dumbbell,
    Kettlebell,
    Machine,
    Cable,
    SmithMachine,
    Bodyweight,
    Band,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Muscle {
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
}

/// A movement with one identity across routines and history (ADR 0004).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    pub id: String,
    pub name: String,
    pub measure: MeasureType,
    pub equipment: Option<Equipment>,
    pub primary_muscles: Vec<Muscle>,
    pub secondary_muscles: Vec<Muscle>,
    pub archived: bool,
    /// The import that created this exercise (spec 012); cleared when a removal keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_batch: Option<String>,
}

impl Exercise {
    pub fn user(name: &str) -> Result<Self, ValidationError> {
        let exercise = Self {
            id: new_id(),
            name: name.trim().to_owned(),
            measure: MeasureType::WeightReps,
            equipment: None,
            primary_muscles: Vec::new(),
            secondary_muscles: Vec::new(),
            archived: false,
            import_batch: None,
        };
        exercise.validate()?;
        Ok(exercise)
    }

    /// Validates a user exercise; bundled entries are never stored as records.
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_id(&self.id)?;
        validate_name(&self.name)?;
        self.validate_muscles()
    }

    fn validate_muscles(&self) -> Result<(), ValidationError> {
        let mut muscles = HashSet::new();
        require(
            self.primary_muscles
                .iter()
                .chain(&self.secondary_muscles)
                .all(|muscle| muscles.insert(*muscle)),
            "An exercise lists a muscle group more than once.",
        )
    }
}

/// Case- and whitespace-insensitive form used to match typed exercise names.
pub fn normalized_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExercisePlan {
    pub id: String,
    pub exercise_id: String,
    pub sets: u32,
    pub reps: u32,
    pub weight_kg: f64,
    pub rest_seconds: u32,
    /// The measure these targets were written for; a different catalog measure
    /// uses that measure's defaults instead.
    #[serde(default, skip_serializing_if = "MeasureType::is_weight_reps")]
    pub measure: MeasureType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_distance_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_unit: Option<DistanceUnit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Routine {
    pub id: String,
    pub name: String,
    pub exercises: Vec<ExercisePlan>,
}

#[derive(Debug, Clone)]
pub struct ExerciseDraft {
    pub id: Option<String>,
    pub exercise_id: Option<String>,
    pub name: String,
    pub sets: u32,
    pub reps: u32,
    pub weight_kg: f64,
    pub rest_seconds: u32,
    /// The measure the editor showed targets for; targets for another measure
    /// than the linked exercise's are replaced by that measure's defaults.
    pub measure: Option<MeasureType>,
    pub target_seconds: Option<u32>,
    /// Entered distance in `distance_unit`.
    pub target_distance: Option<f64>,
    pub distance_unit: Option<DistanceUnit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkoutSet {
    pub id: String,
    pub weight_kg: f64,
    pub reps: u32,
    pub completed: bool,
    #[serde(default, skip_serializing_if = "SetKind::is_working")]
    pub kind: SetKind,
    /// The unit the load was entered in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_unit: Option<WeightUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_unit: Option<DistanceUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Added by the warm-up generator (spec 004); only ever a warm-up. Set
    /// matching between sessions skips these sets.
    #[serde(default, skip_serializing_if = "is_false")]
    pub generated: bool,
}

impl WorkoutSet {
    pub fn new(weight_kg: f64, reps: u32, kind: SetKind) -> Self {
        Self {
            id: new_id(),
            weight_kg,
            reps,
            completed: false,
            kind,
            weight_unit: None,
            seconds: None,
            distance_m: None,
            distance_unit: None,
            effort: None,
            note: None,
            generated: false,
        }
    }

    /// Completed sets that count toward working volume and records.
    pub fn counts_as_work(&self) -> bool {
        self.completed && self.kind != SetKind::Warmup
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkoutExercise {
    pub id: String,
    pub template_id: String,
    pub exercise_id: String,
    pub name: String,
    pub rest_seconds: u32,
    pub sets: Vec<WorkoutSet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The measure as performed; history keeps it when the exercise changes.
    #[serde(default, skip_serializing_if = "MeasureType::is_weight_reps")]
    pub measure: MeasureType,
}

impl WorkoutExercise {
    /// The sets matched by position between sessions: every set except
    /// generated warm-ups, which are left out so they never shift the next
    /// workout's kinds, prefill, or previous values (spec 004, D2).
    pub fn matched_sets(&self) -> impl Iterator<Item = &WorkoutSet> {
        self.sets.iter().filter(|set| !set.generated)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workout {
    pub id: String,
    /// The routine it started from; `None` for a workout started empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routine_id: Option<String>,
    /// The workout's title: the routine's name when it started, or the name
    /// given to a workout started empty.
    pub routine_name: String,
    pub started_ms: i64,
    pub finished_ms: Option<i64>,
    pub rest_end_ms: Option<i64>,
    /// When the current rest started; absent for rests saved before archive 7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_start_ms: Option<i64>,
    /// The completed set that most recently started, or could start, rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_set_id: Option<String>,
    /// Paused intervals in order; only the last may still be open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pauses: Vec<Pause>,
    pub exercises: Vec<WorkoutExercise>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// When a history edit last changed this finished workout (ADR 0015);
    /// set only by a saved edit and absent when never edited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_ms: Option<i64>,
    /// The import batch that added this finished workout (spec 012); kept by history edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_batch: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pause {
    pub start_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Archive {
    pub version: u32,
    pub settings: Settings,
    /// User exercises only; bundled entries resolve from the compiled library.
    pub exercises: Vec<Exercise>,
    pub routines: Vec<Routine>,
    pub workouts: Vec<Workout>,
    /// The order and folders of `routines` (ADR 0016). Without it, an archive
    /// is valid only when it has no routines.
    #[serde(default)]
    pub layout: RoutineLayout,
    /// Confirmed imports, with what identifies each workout they added (spec 012).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<ImportBatch>,
}

/// Where an import came from: Strong (archive version 12) or Hevy (version 13, spec 014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportSource {
    Strong,
    Hevy,
}

/// One confirmed import (spec 012, data-model.md "Import batch").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportBatch {
    pub id: String,
    pub source: ImportSource,
    pub imported_ms: i64,
    /// Every workout the batch imported, as it was in the file, including ones later
    /// deleted in rook, so a later import doesn't add them again (research R6).
    pub workouts: Vec<ImportedWorkout>,
}

/// A file workout's identity (`key`) and the SHA-256 of its rows (`digest`, lowercase hex).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportedWorkout {
    pub key: String,
    pub digest: String,
}

impl ImportBatch {
    fn validate(&self, keys: &mut HashSet<(ImportSource, String)>) -> Result<(), ValidationError> {
        validate_id(&self.id)?;
        for workout in &self.workouts {
            require(
                !workout.key.is_empty() && workout.key.len() <= 1_024,
                "An import's workout key is invalid.",
            )?;
            require(
                workout.digest.len() == 64
                    && workout
                        .digest
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
                "An import's workout digest is invalid.",
            )?;
            require(
                keys.insert((self.source, workout.key.clone())),
                "A workout appears in more than one import.",
            )?;
        }
        Ok(())
    }
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

fn require(condition: bool, message: &str) -> Result<(), ValidationError> {
    if condition {
        Ok(())
    } else {
        Err(ValidationError(message.to_owned()))
    }
}

pub fn validate_id(id: &str) -> Result<(), ValidationError> {
    require(
        Uuid::try_parse(id).is_ok_and(|uuid| uuid.to_string() == id && !uuid.is_nil()),
        "A record has an invalid identifier.",
    )
}

pub fn validate_name(name: &str) -> Result<(), ValidationError> {
    require(
        !name.trim().is_empty() && name.chars().count() <= 120,
        "Names must contain between 1 and 120 characters.",
    )
}

pub fn validate_values(weight_kg: f64, reps: u32) -> Result<(), ValidationError> {
    require(
        weight_kg.is_finite()
            && weight_kg >= 0.0
            && reps > 0
            && (weight_kg * f64::from(reps)).is_finite(),
        "Enter a finite, non-negative weight and at least one repetition.",
    )
}

pub fn validate_rest(seconds: u32) -> Result<(), ValidationError> {
    require(
        seconds <= MAX_REST_SECONDS,
        "Rest must be between zero and 60 minutes.",
    )
}

fn unique_id(id: &str, ids: &mut HashSet<String>) -> Result<(), ValidationError> {
    validate_id(id)?;
    require(ids.insert(id.to_owned()), "Duplicate record identifiers.")
}

fn resolve_exercise(
    draft_exercise_id: Option<&str>,
    name: &str,
    catalog: &[Exercise],
    created: &mut Vec<Exercise>,
) -> Result<String, ValidationError> {
    validate_name(name)?;
    let wanted = normalized_name(name);
    if let Some(id) = draft_exercise_id {
        let linked = catalog
            .iter()
            .find(|exercise| exercise.id == id)
            .ok_or_else(|| ValidationError("An exercise no longer exists.".into()))?;
        if normalized_name(&linked.name) == wanted {
            return Ok(linked.id.clone());
        }
    }
    // An edited or new name links to an existing active exercise with the same
    // normalized name; it never renames the previously linked exercise. User
    // exercises win over bundled entries so existing history keeps its series.
    let existing = catalog
        .iter()
        .chain(created.iter())
        .filter(|exercise| !exercise.archived && normalized_name(&exercise.name) == wanted)
        .min_by_key(|exercise| (is_library_id(&exercise.id), exercise.id.as_str()));
    if let Some(exercise) = existing {
        return Ok(exercise.id.clone());
    }
    let exercise = Exercise::user(name)?;
    let id = exercise.id.clone();
    created.push(exercise);
    Ok(id)
}

impl Routine {
    /// Builds a routine and returns any user exercises created for typed names.
    /// Targets are validated against the linked exercise's measure in Rust.
    pub fn from_draft(
        id: Option<String>,
        name: String,
        exercises: Vec<ExerciseDraft>,
        catalog: &[Exercise],
        settings: &Settings,
    ) -> Result<(Self, Vec<Exercise>), ValidationError> {
        let mut created = Vec::new();
        let mut plans = Vec::with_capacity(exercises.len());
        for exercise in exercises {
            let exercise_id = resolve_exercise(
                exercise.exercise_id.as_deref(),
                &exercise.name,
                catalog,
                &mut created,
            )?;
            let measure = catalog
                .iter()
                .chain(&created)
                .find(|item| item.id == exercise_id)
                .map_or(MeasureType::WeightReps, |item| item.measure);
            let mut plan = ExercisePlan {
                id: exercise.id.unwrap_or_else(new_id),
                exercise_id,
                sets: exercise.sets,
                reps: exercise.reps,
                weight_kg: exercise.weight_kg,
                rest_seconds: exercise.rest_seconds,
                measure,
                target_seconds: None,
                target_distance_m: None,
                distance_unit: None,
            };
            if exercise.measure == Some(measure) {
                if !measure.uses_reps() {
                    require(exercise.reps == 0, "This measure does not use repetitions.")?;
                }
                plan.target_seconds = exercise.target_seconds;
                if let (Some(value), Some(unit)) =
                    (exercise.target_distance, exercise.distance_unit)
                {
                    measure::require_precision(value)?;
                    plan.target_distance_m = Some(unit.to_metres(value));
                    plan.distance_unit = Some(unit);
                } else {
                    require(
                        exercise.target_distance.is_none() && exercise.distance_unit.is_none(),
                        "Enter a target distance and unit.",
                    )?;
                }
            } else {
                let hint = distance_hint(&plan.exercise_id);
                let unit = default_distance_unit(hint, settings);
                let (sets, rest) = (plan.sets, plan.rest_seconds);
                reset_plan_targets(&mut plan, measure, unit);
                (plan.sets, plan.rest_seconds) = (sets, rest);
            }
            plans.push(plan);
        }
        let routine = Self {
            id: id.unwrap_or_else(new_id),
            name: name.trim().to_owned(),
            exercises: plans,
        };
        routine.validate()?;
        Ok((routine, created))
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_id(&self.id)?;
        validate_name(&self.name)?;
        require(
            !self.exercises.is_empty() && self.exercises.len() <= MAX_EXERCISES,
            "A routine must have between 1 and 50 exercises.",
        )?;
        let mut ids = HashSet::new();
        for exercise in &self.exercises {
            unique_id(&exercise.id, &mut ids)?;
            validate_exercise_id(&exercise.exercise_id)?;
            validate_plan(exercise)?;
            validate_rest(exercise.rest_seconds)?;
            require(
                (1..=MAX_SETS).contains(&exercise.sets),
                "An exercise must have between 1 and 100 planned sets.",
            )?;
        }
        Ok(())
    }
}

impl Workout {
    /// Starts a workout. Values prefill from the exercise's previous session
    /// in any routine ([`PreviousSessions`]), else from the plan or measure
    /// defaults; sets always start incomplete. Each set repeats the kind of the
    /// same routine slot's last session; a routine never performed yet takes
    /// the kind of the previous set its values came from. Effort and notes are
    /// never copied.
    pub fn from_routine(
        routine: &Routine,
        catalog: &[Exercise],
        history: &[Workout],
        settings: &Settings,
        started_ms: i64,
    ) -> Result<Self, ValidationError> {
        let latest = history
            .iter()
            .filter(|workout| {
                workout.routine_id.as_deref() == Some(routine.id.as_str())
                    && workout.finished_ms.is_some()
            })
            .max_by_key(|workout| workout.started_ms);
        let previous = PreviousSessions::new(
            history,
            routine
                .exercises
                .iter()
                .map(|plan| plan.exercise_id.as_str()),
        );
        let occurrence = occurrences(
            routine
                .exercises
                .iter()
                .map(|plan| plan.exercise_id.as_str()),
        );
        let mut exercises = Vec::with_capacity(routine.exercises.len());
        for (plan, occurrence) in routine.exercises.iter().zip(occurrence) {
            let exercise = catalog
                .iter()
                .find(|exercise| exercise.id == plan.exercise_id)
                .ok_or_else(|| ValidationError("A routine exercise no longer exists.".into()))?;
            let measure = exercise.measure;
            let unit = default_distance_unit(
                last_distance_unit(history, &exercise.id).or(distance_hint(&exercise.id)),
                settings,
            );
            let earlier = latest.and_then(|workout| {
                workout
                    .exercises
                    .iter()
                    .find(|exercise| exercise.template_id == plan.id)
            });
            exercises.push(WorkoutExercise {
                id: new_id(),
                template_id: plan.id.clone(),
                exercise_id: exercise.id.clone(),
                name: exercise.name.clone(),
                rest_seconds: plan.rest_seconds,
                sets: (0..plan.sets as usize)
                    .map(|index| {
                        let mut set = planned_set(plan, measure, unit, settings);
                        let last = previous.set(&exercise.id, measure, occurrence, index);
                        if let Some(last) = last {
                            copy_values(last, &mut set);
                        }
                        // The kind repeats (warm-ups stay warm-ups); effort and notes do not.
                        set.kind = match (latest, earlier) {
                            (Some(_), Some(exercise)) => exercise
                                .matched_sets()
                                .nth(index)
                                .map_or(SetKind::Working, |set| set.kind),
                            (Some(_), None) => SetKind::Working,
                            (None, _) => last.map_or(SetKind::Working, |set| set.kind),
                        };
                        set
                    })
                    .collect(),
                note: None,
                measure,
            });
        }
        Ok(Self {
            import_batch: None,
            id: new_id(),
            routine_id: Some(routine.id.clone()),
            routine_name: routine.name.clone(),
            started_ms,
            finished_ms: None,
            rest_end_ms: None,
            rest_start_ms: None,
            rest_set_id: None,
            pauses: Vec::new(),
            edited_ms: None,
            exercises,
            note: None,
        })
    }

    pub fn completed_sets(&self) -> u32 {
        self.exercises
            .iter()
            .flat_map(|exercise| &exercise.sets)
            .filter(|set| set.completed)
            .count() as u32
    }

    /// Working volume: completed weight × reps sets other than warm-ups.
    /// Bodyweight, timed, and distance sets have no comparable load volume.
    pub fn volume_kg(&self) -> f64 {
        self.exercises
            .iter()
            .filter(|exercise| exercise.measure == MeasureType::WeightReps)
            .flat_map(|exercise| &exercise.sets)
            .filter(|set| set.counts_as_work())
            .map(|set| set.weight_kg * f64::from(set.reps))
            .sum()
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_id(&self.id)?;
        if let Some(routine_id) = &self.routine_id {
            validate_id(routine_id)?;
        }
        validate_name(&self.routine_name)?;
        require(self.started_ms > 0, "Invalid workout start time.")?;
        if let Some(finished) = self.finished_ms {
            require(finished >= self.started_ms, "Invalid workout finish time.")?;
            require(
                self.completed_sets() > 0,
                "A finished workout needs a completed set.",
            )?;
            require(
                self.rest_end_ms.is_none(),
                "A finished workout cannot be resting.",
            )?;
        }
        require(
            self.rest_end_ms.is_none_or(|time| time >= self.started_ms),
            "Invalid rest deadline.",
        )?;
        require(
            self.edited_ms.is_none() || self.finished_ms.is_some(),
            "Only a finished workout can be marked as edited.",
        )?;
        // An active workout may be empty while exercises are added; a finished
        // one has a completed set and therefore an exercise.
        require(
            self.exercises.len() <= MAX_EXERCISES,
            "Invalid workout exercise count.",
        )?;
        let mut ids = HashSet::new();
        let mut templates = HashSet::new();
        for exercise in &self.exercises {
            unique_id(&exercise.id, &mut ids)?;
            unique_id(&exercise.template_id, &mut templates)?;
            validate_exercise_id(&exercise.exercise_id)?;
            validate_name(&exercise.name)?;
            validate_rest(exercise.rest_seconds)?;
            require(
                !exercise.sets.is_empty() && exercise.sets.len() <= MAX_SETS as usize,
                "Invalid workout set count.",
            )?;
            for set in &exercise.sets {
                unique_id(&set.id, &mut ids)?;
                validate_set(exercise.measure, set)?;
                require(
                    !set.generated || set.kind == SetKind::Warmup,
                    "Only warm-up sets can be generated.",
                )?;
                if let Some(effort) = &set.effort {
                    effort.validate()?;
                }
                validate_note(&set.note, MAX_SET_NOTE_CHARS)?;
            }
            validate_note(&exercise.note, MAX_EXERCISE_NOTE_CHARS)?;
        }
        validate_note(&self.note, MAX_WORKOUT_NOTE_CHARS)?;
        self.validate_session()?;
        require(
            self.volume_kg().is_finite(),
            "Workout volume exceeds the supported range.",
        )
    }
}

impl Archive {
    pub fn validate(&self) -> Result<(), ValidationError> {
        require(
            self.version == ARCHIVE_VERSION,
            "This backup version is not supported.",
        )?;
        let mut exercise_ids = HashSet::new();
        for exercise in &self.exercises {
            exercise.validate()?;
            unique_id(&exercise.id, &mut exercise_ids)?;
        }
        let library = library()?;
        let known = |id: &str| -> Result<(), ValidationError> {
            require(
                exercise_ids.contains(id) || library.contains(id),
                "A record refers to a missing exercise.",
            )
        };
        for (id, seconds) in &self.settings.rest_defaults {
            known(id)?;
            validate_rest(*seconds)?;
        }
        self.settings.plates.validate(known)?;
        self.settings.warmups.validate()?;
        let mut routine_ids = HashSet::new();
        let mut template_ids = HashSet::new();
        for routine in &self.routines {
            routine.validate()?;
            unique_id(&routine.id, &mut routine_ids)?;
            for exercise in &routine.exercises {
                unique_id(&exercise.id, &mut template_ids)?;
                known(&exercise.exercise_id)?;
            }
        }
        self.layout.validate(&self.routines)?;
        let mut batch_ids = HashSet::new();
        let mut import_keys = HashSet::new();
        for batch in &self.imports {
            batch.validate(&mut import_keys)?;
            unique_id(&batch.id, &mut batch_ids)?;
        }
        let imported = |batch: &Option<String>| -> Result<(), ValidationError> {
            require(
                batch.as_ref().is_none_or(|id| batch_ids.contains(id)),
                "A record refers to a missing import.",
            )
        };
        for exercise in &self.exercises {
            imported(&exercise.import_batch)?;
        }
        let mut ids = HashSet::new();
        let mut active = 0;
        for workout in &self.workouts {
            workout.validate()?;
            imported(&workout.import_batch)?;
            require(
                workout.import_batch.is_none() || workout.finished_ms.is_some(),
                "Only a finished workout can be imported.",
            )?;
            unique_id(&workout.id, &mut ids)?;
            active += usize::from(workout.finished_ms.is_none());
            for exercise in &workout.exercises {
                unique_id(&exercise.id, &mut ids)?;
                known(&exercise.exercise_id)?;
                for set in &exercise.sets {
                    unique_id(&set.id, &mut ids)?;
                }
            }
        }
        require(
            active <= 1,
            "A backup cannot contain multiple active workouts.",
        )
    }

    /// Orders records the way the store reads them, so equal data compares equal.
    pub fn sort_canonical(&mut self) {
        self.exercises.sort_by(|left, right| left.id.cmp(&right.id));
        self.routines.sort_by(|left, right| left.id.cmp(&right.id));
        self.imports.sort_by(|left, right| left.id.cmp(&right.id));
        self.workouts.sort_by(|left, right| {
            right
                .started_ms
                .cmp(&left.started_ms)
                .then_with(|| left.id.cmp(&right.id))
        });
    }
}

/// Archive version 1 (schema 2): exercises embedded in routines by name.
pub mod v1 {
    use serde::{Deserialize, Serialize};

    use super::Settings;

    /// A set as version 1 and schema 1–2 stores wrote it.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct WorkoutSet {
        pub id: String,
        pub weight_kg: f64,
        pub reps: u32,
        pub completed: bool,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ExercisePlan {
        pub id: String,
        pub name: String,
        pub sets: u32,
        pub reps: u32,
        pub weight_kg: f64,
        pub rest_seconds: u32,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Routine {
        pub id: String,
        pub name: String,
        pub exercises: Vec<ExercisePlan>,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct WorkoutExercise {
        pub id: String,
        pub template_id: String,
        pub name: String,
        pub rest_seconds: u32,
        pub sets: Vec<WorkoutSet>,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Workout {
        pub id: String,
        pub routine_id: String,
        pub routine_name: String,
        pub started_ms: i64,
        pub finished_ms: Option<i64>,
        pub rest_end_ms: Option<i64>,
        pub exercises: Vec<WorkoutExercise>,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Archive {
        pub version: u32,
        pub settings: Settings,
        pub routines: Vec<Routine>,
        pub workouts: Vec<Workout>,
    }
}

/// Converts a version 1 archive without losing records (ADR 0004).
///
/// Each routine plan and each historical template becomes one user exercise
/// whose ID is the template ID, so migration is deterministic: migrating the
/// same archive twice yields identical records. A current plan name wins over
/// historical names; otherwise the most recent workout's name is used. Equal
/// names are never merged automatically.
pub fn migrate_v1(old: v1::Archive) -> Result<Archive, ValidationError> {
    require(old.version == 1, "This backup version is not supported.")?;
    // Version 1 sets were weight × reps entered in the unit setting (ADR 0005).
    let unit = old.settings.unit;
    let mut workouts = old.workouts;
    workouts.sort_by(|left, right| {
        right
            .started_ms
            .cmp(&left.started_ms)
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut names = BTreeMap::new();
    for routine in &old.routines {
        for plan in &routine.exercises {
            names.insert(plan.id.clone(), plan.name.clone());
        }
    }
    for workout in &workouts {
        for exercise in &workout.exercises {
            names
                .entry(exercise.template_id.clone())
                .or_insert_with(|| exercise.name.clone());
        }
    }
    let mut archive = Archive {
        imports: Vec::new(),
        version: ARCHIVE_VERSION,
        settings: old.settings,
        exercises: names
            .into_iter()
            .map(|(id, name)| Exercise {
                id,
                name,
                measure: MeasureType::WeightReps,
                equipment: None,
                primary_muscles: Vec::new(),
                secondary_muscles: Vec::new(),
                archived: false,
                import_batch: None,
            })
            .collect(),
        routines: old
            .routines
            .into_iter()
            .map(|routine| Routine {
                id: routine.id,
                name: routine.name,
                exercises: routine
                    .exercises
                    .into_iter()
                    .map(|plan| ExercisePlan {
                        exercise_id: plan.id.clone(),
                        id: plan.id,
                        sets: plan.sets,
                        reps: plan.reps,
                        weight_kg: plan.weight_kg,
                        rest_seconds: plan.rest_seconds,
                        measure: MeasureType::WeightReps,
                        target_seconds: None,
                        target_distance_m: None,
                        distance_unit: None,
                    })
                    .collect(),
            })
            .collect(),
        workouts: workouts
            .into_iter()
            .map(|workout| Workout {
                import_batch: None,
                id: workout.id,
                routine_id: Some(workout.routine_id),
                routine_name: workout.routine_name,
                started_ms: workout.started_ms,
                finished_ms: workout.finished_ms,
                rest_end_ms: workout.rest_end_ms,
                rest_start_ms: None,
                rest_set_id: None,
                pauses: Vec::new(),
                edited_ms: None,
                exercises: workout
                    .exercises
                    .into_iter()
                    .map(|exercise| WorkoutExercise {
                        exercise_id: exercise.template_id.clone(),
                        id: exercise.id,
                        template_id: exercise.template_id,
                        name: exercise.name,
                        rest_seconds: exercise.rest_seconds,
                        sets: exercise
                            .sets
                            .into_iter()
                            .map(|set| WorkoutSet {
                                id: set.id,
                                completed: set.completed,
                                weight_unit: Some(unit),
                                ..WorkoutSet::new(set.weight_kg, set.reps, SetKind::Working)
                            })
                            .collect(),
                        note: None,
                        measure: MeasureType::WeightReps,
                    })
                    .collect(),
                note: None,
            })
            .collect(),
        layout: RoutineLayout::default(),
    };
    archive.layout = RoutineLayout::starting(&archive.routines);
    archive.sort_canonical();
    archive.validate()?;
    Ok(archive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_round_trip_without_changing_the_canonical_weight() {
        let kg = WeightUnit::Lb.to_kg(135.0);
        assert!((kg - 61.234_969_95).abs() < 1e-9);
        assert!((WeightUnit::Lb.from_kg(kg) - 135.0).abs() < 1e-9);
    }

    #[test]
    fn invalid_values_and_boundaries_are_explicit_errors() {
        assert!(validate_values(f64::NAN, 8).is_err());
        assert!(validate_values(f64::INFINITY, 8).is_err());
        assert!(validate_values(-1.0, 8).is_err());
        assert!(validate_values(60.0, 0).is_err());
        assert!(validate_values(f64::MAX, 2).is_err());
        assert!(validate_values(0.0, 8).is_ok());
        assert!(validate_rest(3_600).is_ok());
        assert!(validate_rest(3_601).is_err());
    }

    fn draft(exercise_id: Option<&str>, name: &str) -> ExerciseDraft {
        ExerciseDraft {
            id: None,
            exercise_id: exercise_id.map(str::to_owned),
            name: name.into(),
            sets: 3,
            reps: 8,
            weight_kg: 50.0,
            rest_seconds: 90,
            measure: Some(MeasureType::WeightReps),
            target_seconds: None,
            target_distance: None,
            distance_unit: None,
        }
    }

    #[test]
    fn effort_and_note_limits_are_explicit() {
        for valid in [
            Effort::Rpe(1.0),
            Effort::Rpe(7.5),
            Effort::Rpe(10.0),
            Effort::Rir(0),
            Effort::Rir(10),
        ] {
            assert!(valid.validate().is_ok(), "{valid:?}");
        }
        for invalid in [
            Effort::Rpe(0.5),
            Effort::Rpe(10.5),
            Effort::Rpe(7.3),
            Effort::Rpe(f64::NAN),
            Effort::Rir(11),
        ] {
            assert!(invalid.validate().is_err(), "{invalid:?}");
        }
        assert_eq!(
            clean_note(Some("  felt easy \n".into()), 10).expect("note"),
            Some("felt easy".into())
        );
        assert_eq!(clean_note(Some("   ".into()), 10).expect("blank"), None);
        assert!(
            clean_note(Some("é".repeat(10)), 10).is_ok(),
            "limits count characters"
        );
        assert!(clean_note(Some("é".repeat(11)), 10).is_err());
    }

    fn logged_workout(kinds: &[(SetKind, bool)]) -> Workout {
        Workout {
            import_batch: None,
            id: new_id(),
            routine_id: Some(new_id()),
            routine_name: "Synthetic".into(),
            started_ms: 1_000,
            finished_ms: None,
            rest_end_ms: None,
            rest_start_ms: None,
            rest_set_id: None,
            pauses: Vec::new(),
            edited_ms: None,
            exercises: vec![WorkoutExercise {
                id: new_id(),
                template_id: new_id(),
                exercise_id: new_id(),
                name: "Synthetic press".into(),
                rest_seconds: 60,
                sets: kinds
                    .iter()
                    .map(|&(kind, completed)| WorkoutSet {
                        completed,
                        weight_unit: Some(WeightUnit::Kg),
                        ..WorkoutSet::new(50.0, 10, kind)
                    })
                    .collect(),
                note: None,
                measure: MeasureType::WeightReps,
            }],
            note: None,
        }
    }

    #[test]
    fn warm_ups_count_as_completed_but_not_as_working_volume() {
        let workout = logged_workout(&[
            (SetKind::Warmup, true),
            (SetKind::Working, true),
            (SetKind::Drop, true),
            (SetKind::Failure, false),
        ]);
        assert_eq!(workout.completed_sets(), 3);
        assert_eq!(workout.volume_kg(), 1_000.0);
    }

    #[test]
    fn workouts_validate_notes_and_effort() {
        let mut workout = logged_workout(&[(SetKind::Working, true)]);
        workout.note = Some("Synthetic session".into());
        workout.exercises[0].note = Some("Synthetic cue".into());
        workout.exercises[0].sets[0].note = Some("Synthetic set".into());
        workout.exercises[0].sets[0].effort = Some(Effort::Rpe(8.5));
        assert!(workout.validate().is_ok());
        for broken in [
            |w: &mut Workout| w.note = Some(" padded".into()),
            |w: &mut Workout| w.note = Some("x".repeat(MAX_WORKOUT_NOTE_CHARS + 1)),
            |w: &mut Workout| w.exercises[0].note = Some("x".repeat(MAX_EXERCISE_NOTE_CHARS + 1)),
            |w: &mut Workout| w.exercises[0].sets[0].note = Some(String::new()),
            |w: &mut Workout| {
                w.exercises[0].sets[0].note = Some("x".repeat(MAX_SET_NOTE_CHARS + 1))
            },
            |w: &mut Workout| w.exercises[0].sets[0].effort = Some(Effort::Rir(12)),
        ] {
            let mut copy = workout.clone();
            broken(&mut copy);
            assert!(copy.validate().is_err());
        }
    }

    #[test]
    fn records_without_new_fields_read_as_working_sets_and_defaults_are_not_written() {
        let old = r#"{"id":"0e3f2ae5-5c7b-4c43-8d8f-2b1ef1f2c6a1","weight_kg":40.0,"reps":5,"completed":true}"#;
        let set: WorkoutSet = serde_json::from_str(old).expect("old set");
        assert_eq!(
            (set.kind, set.effort, set.note.as_deref()),
            (SetKind::Working, None, None)
        );
        assert_eq!(serde_json::to_string(&set).expect("json"), old);
        let settings: Settings =
            serde_json::from_str(r#"{"unit":"Kg","rest_alerts":false}"#).expect("old settings");
        assert_eq!(settings.effort_scale, EffortScale::Off);
        let tagged = WorkoutSet {
            kind: SetKind::Warmup,
            effort: Some(Effort::Rir(2)),
            ..set
        };
        let json = serde_json::to_string(&tagged).expect("json");
        assert!(
            json.contains(r#""kind":"warmup""#)
                && json.contains(r#""effort":{"scale":"rir","value":2}"#)
        );
        assert_eq!(
            serde_json::from_str::<WorkoutSet>(&json).expect("round trip"),
            tagged
        );
    }

    #[test]
    fn values_prefill_from_another_routine_for_every_measure_and_start_incomplete() {
        let values = |set: &WorkoutSet| {
            (
                set.weight_kg,
                set.weight_unit,
                set.reps,
                set.seconds,
                set.distance_m,
                set.distance_unit,
            )
        };
        let settings = Settings::default();
        for measure in [
            MeasureType::WeightReps,
            MeasureType::BodyweightReps,
            MeasureType::Reps,
            MeasureType::Duration,
            MeasureType::Distance,
            MeasureType::DistanceDuration,
        ] {
            let exercise = Exercise {
                measure,
                ..Exercise::user("Synthetic move").expect("exercise")
            };
            let catalog = vec![exercise.clone()];
            let routine = |name: &str| {
                let plan = ExerciseDraft {
                    sets: 2,
                    measure: None,
                    ..draft(Some(&exercise.id), "Synthetic move")
                };
                Routine::from_draft(None, name.into(), vec![plan], &catalog, &settings)
                    .expect("routine")
                    .0
            };
            let (first_routine, second_routine) = (routine("Synthetic A"), routine("Synthetic B"));
            let mut first = Workout::from_routine(&first_routine, &catalog, &[], &settings, 1_000)
                .expect("first");
            let set = &mut first.exercises[0].sets[0];
            set.completed = true;
            set.kind = SetKind::Warmup;
            set.effort = Some(Effort::Rpe(7.0));
            set.note = Some("Synthetic".into());
            if measure.uses_reps() {
                set.reps = 11;
            }
            if measure.uses_seconds() {
                set.seconds = Some(75);
            }
            if measure.uses_distance() {
                (set.distance_m, set.distance_unit) = (Some(1_609.344), Some(DistanceUnit::Mi));
            }
            if matches!(
                measure,
                MeasureType::WeightReps | MeasureType::BodyweightReps
            ) {
                (set.weight_kg, set.weight_unit) = (-9.071_847_4, Some(WeightUnit::Lb));
            }
            first.finished_ms = Some(1_500);

            let planned = Workout::from_routine(&second_routine, &catalog, &[], &settings, 2_000)
                .expect("plan");
            let next = Workout::from_routine(
                &second_routine,
                &catalog,
                &[first.clone()],
                &settings,
                2_000,
            )
            .expect("next");
            let (sets, last) = (&next.exercises[0].sets, &first.exercises[0].sets[0]);
            assert_eq!(
                values(&sets[0]),
                values(last),
                "{measure:?}: entered values and units"
            );
            assert_eq!(
                values(&sets[1]),
                values(&planned.exercises[0].sets[1]),
                "{measure:?}: plan fills the rest"
            );
            assert!(
                sets.iter()
                    .all(|set| !set.completed && set.effort.is_none() && set.note.is_none())
            );
            assert_eq!(
                sets[0].kind,
                SetKind::Warmup,
                "{measure:?}: a never-performed routine takes the prefilling set's kind"
            );
            assert_eq!(
                sets[1].kind,
                SetKind::Working,
                "{measure:?}: plan sets are working"
            );
            // Once the routine has its own session, kinds follow its slots even
            // where that session left a set incomplete (nothing prefills it).
            let mut own = next.clone();
            own.exercises[0].sets[1].completed = true;
            own.finished_ms = Some(2_500);
            let after = Workout::from_routine(
                &second_routine,
                &catalog,
                &[first.clone(), own],
                &settings,
                3_000,
            )
            .expect("after");
            assert_eq!(
                after.exercises[0].sets[0].kind,
                SetKind::Warmup,
                "{measure:?}: the routine's own slot kind"
            );
        }
    }

    #[test]
    fn next_session_repeats_each_set_kind_but_not_effort_or_notes() {
        let (routine, _) = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![ExerciseDraft {
                sets: 3,
                ..draft(None, "Synthetic press")
            }],
            &[],
            &Settings::default(),
        )
        .expect("routine");
        let catalog = vec![Exercise {
            id: routine.exercises[0].exercise_id.clone(),
            ..Exercise::user("Synthetic press").expect("exercise")
        }];
        let mut first = Workout::from_routine(&routine, &catalog, &[], &Settings::default(), 1_000)
            .expect("first");
        assert!(
            first.exercises[0]
                .sets
                .iter()
                .all(|set| set.kind == SetKind::Working)
        );
        first.exercises[0].sets[0].kind = SetKind::Warmup;
        first.exercises[0].sets[0].effort = Some(Effort::Rpe(6.0));
        first.exercises[0].sets[0].note = Some("Synthetic".into());
        first.exercises[0].sets[2].kind = SetKind::Drop;
        first.finished_ms = Some(1_500);
        let next = Workout::from_routine(
            &routine,
            &catalog,
            &[first.clone()],
            &Settings::default(),
            2_000,
        )
        .expect("next");
        let kinds: Vec<_> = next.exercises[0].sets.iter().map(|set| set.kind).collect();
        assert_eq!(kinds, [SetKind::Warmup, SetKind::Working, SetKind::Drop]);
        assert!(
            next.exercises[0]
                .sets
                .iter()
                .all(|set| set.effort.is_none() && set.note.is_none())
        );
    }

    #[test]
    fn the_next_session_skips_generated_warm_ups_but_keeps_hand_marked_ones() {
        let (routine, _) = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![ExerciseDraft {
                sets: 3,
                weight_kg: 140.0,
                ..draft(None, "Synthetic press")
            }],
            &[],
            &Settings::default(),
        )
        .expect("routine");
        let catalog = vec![Exercise {
            id: routine.exercises[0].exercise_id.clone(),
            ..Exercise::user("Synthetic press").expect("exercise")
        }];
        let mut first = Workout::from_routine(&routine, &catalog, &[], &Settings::default(), 1_000)
            .expect("first");
        let warmups: Vec<WorkoutSet> = [20.0, 55.0, 85.0, 112.5]
            .into_iter()
            .map(|kg| WorkoutSet {
                generated: true,
                weight_unit: Some(WeightUnit::Kg),
                ..WorkoutSet::new(kg, 3, SetKind::Warmup)
            })
            .collect();
        first.exercises[0].sets.splice(0..0, warmups);
        // A hand-marked warm-up among the planned sets keeps its kind next time.
        first.exercises[0].sets[4].kind = SetKind::Warmup;
        for set in &mut first.exercises[0].sets {
            set.completed = true;
        }
        first.finished_ms = Some(1_500);
        let next = Workout::from_routine(&routine, &catalog, &[first], &Settings::default(), 2_000)
            .expect("next");
        let sets: Vec<_> = next.exercises[0]
            .sets
            .iter()
            .map(|set| (set.weight_kg, set.reps, set.kind, set.generated))
            .collect();
        assert_eq!(
            sets,
            [
                (140.0, 8, SetKind::Warmup, false),
                (140.0, 8, SetKind::Working, false),
                (140.0, 8, SetKind::Working, false),
            ]
        );
    }

    #[test]
    fn typed_names_reuse_matching_exercises_and_never_rename_them() {
        let press = Exercise::user("Bench press").expect("exercise");
        let mut archived = Exercise::user("Archived row").expect("exercise");
        archived.archived = true;
        let catalog = vec![press.clone(), archived.clone()];

        let (routine, created) = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![
                draft(None, "  bench   PRESS "),
                draft(Some(&press.id), "Bench press"),
                draft(Some(&press.id), "Incline press"),
                draft(None, "incline press"),
                draft(None, "Archived row"),
            ],
            &catalog,
            &Settings::default(),
        )
        .expect("routine");
        let ids: Vec<_> = routine
            .exercises
            .iter()
            .map(|plan| plan.exercise_id.as_str())
            .collect();
        assert_eq!(ids[0], press.id, "normalized name matches");
        assert_eq!(ids[1], press.id, "existing link kept");
        assert_eq!(
            created.len(),
            2,
            "renamed row and archived name create exercises"
        );
        assert_eq!(created[0].name, "Incline press");
        assert_eq!(ids[2], created[0].id, "rename relinks instead of renaming");
        assert_eq!(
            ids[3], created[0].id,
            "exercises created in one save are reused"
        );
        assert_ne!(ids[4], archived.id, "archived exercises are not reused");
        assert_eq!(catalog[0].name, "Bench press");

        let missing = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![draft(Some(&new_id()), "Press")],
            &catalog,
            &Settings::default(),
        );
        assert!(missing.is_err());
    }

    #[test]
    fn archives_reject_unknown_exercise_references_and_duplicate_muscles() {
        let exercise = Exercise::user("Bench press").expect("exercise");
        let (routine, _) = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![draft(Some(&exercise.id), "Bench press")],
            std::slice::from_ref(&exercise),
            &Settings::default(),
        )
        .expect("routine");
        let mut archive = Archive {
            imports: Vec::new(),
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: vec![exercise.clone()],
            layout: RoutineLayout::starting(std::slice::from_ref(&routine)),
            routines: vec![routine],
            workouts: Vec::new(),
        };
        assert!(archive.validate().is_ok());
        archive.exercises[0].primary_muscles = vec![Muscle::Chest];
        archive.exercises[0].secondary_muscles = vec![Muscle::Chest];
        assert!(archive.validate().is_err());
        archive.exercises.clear();
        assert!(archive.validate().is_err());
    }

    #[test]
    fn typed_names_link_library_names_but_prefer_user_exercises_and_ignore_aliases() {
        let catalog = catalog(&[]).expect("catalog");
        let (routine, created) = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![
                draft(None, "barbell BENCH press"),
                draft(Some("rook:overhead-press"), "Overhead press"),
                draft(None, "OHP"),
            ],
            &catalog,
            &Settings::default(),
        )
        .expect("routine");
        assert_eq!(routine.exercises[0].exercise_id, "rook:barbell-bench-press");
        assert_eq!(routine.exercises[1].exercise_id, "rook:overhead-press");
        assert_eq!(created.len(), 1, "aliases never link typed names");
        assert_eq!(routine.exercises[2].exercise_id, created[0].id);

        let mine = Exercise::user("Overhead press").expect("exercise");
        let with_user = super::catalog(std::slice::from_ref(&mine)).expect("catalog");
        let (routine, created) = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![draft(None, "overhead press")],
            &with_user,
            &Settings::default(),
        )
        .expect("routine");
        assert!(created.is_empty());
        assert_eq!(
            routine.exercises[0].exercise_id, mine.id,
            "user exercise wins"
        );
    }

    #[test]
    fn archives_reference_library_exercises_without_storing_them() {
        let (routine, created) = Routine::from_draft(
            None,
            "Synthetic".into(),
            vec![draft(Some("rook:barbell-back-squat"), "Barbell back squat")],
            &catalog(&[]).expect("catalog"),
            &Settings::default(),
        )
        .expect("routine");
        assert!(created.is_empty());
        let mut archive = Archive {
            imports: Vec::new(),
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: Vec::new(),
            layout: RoutineLayout::starting(std::slice::from_ref(&routine)),
            routines: vec![routine],
            workouts: Vec::new(),
        };
        assert!(archive.validate().is_ok());
        let bundled = library().expect("library").exercises()[0].to_exercise();
        archive.exercises.push(bundled);
        assert!(
            archive.validate().is_err(),
            "bundled entries are not records"
        );
        archive.exercises.clear();
        archive.routines[0].exercises[0].exercise_id = "rook:unknown-movement".into();
        assert!(archive.validate().is_err());
    }

    /// A finished one-set workout imported by `batch` (spec 012).
    fn imported_workout(batch: &str) -> Workout {
        let mut workout = Workout::empty("Synthetic import", 1_767_225_600_000).expect("workout");
        let mut set = WorkoutSet::new(80.0, 5, SetKind::Working);
        set.completed = true;
        set.weight_unit = Some(WeightUnit::Kg);
        workout.exercises.push(WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: "rook:barbell-bench-press".into(),
            name: "Barbell bench press".into(),
            rest_seconds: 90,
            sets: vec![set],
            note: None,
            measure: MeasureType::WeightReps,
        });
        workout.finished_ms = Some(workout.started_ms + 3_600_000);
        workout.import_batch = Some(batch.into());
        workout
    }

    fn batch(id: &str, keys: &[&str]) -> ImportBatch {
        ImportBatch {
            id: id.into(),
            source: ImportSource::Strong,
            imported_ms: 1_767_225_600_000,
            workouts: keys
                .iter()
                .map(|key| ImportedWorkout {
                    key: (*key).into(),
                    digest: "0".repeat(64),
                })
                .collect(),
        }
    }

    fn imported_archive() -> Archive {
        let id = new_id();
        let mut exercise = Exercise::user("Synthetic created").expect("exercise");
        exercise.import_batch = Some(id.clone());
        Archive {
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: vec![exercise],
            routines: Vec::new(),
            workouts: vec![imported_workout(&id)],
            layout: RoutineLayout::default(),
            imports: vec![batch(&id, &["2026-01-01 00:00:00\u{1f}synthetic import"])],
        }
    }

    #[test]
    fn version_13_archives_with_imports_round_trip() {
        let mut archive = imported_archive();
        let mut hevy = batch(&new_id(), &["2026-01-02 08:00\u{1f}synthetic hevy"]);
        hevy.source = ImportSource::Hevy;
        archive.imports.push(hevy);
        archive.validate().expect("valid");
        let json = serde_json::to_string(&archive).expect("json");
        assert!(json.contains("\"imports\"") && json.contains("\"import_batch\""));
        assert!(json.contains("\"source\":\"hevy\""));
        let read: Archive = serde_json::from_str(&json).expect("read");
        assert_eq!(read, archive);
        let empty = serde_json::to_string(&Archive {
            imports: Vec::new(),
            ..imported_archive_without_marks()
        })
        .expect("json");
        assert!(!empty.contains("imports") && !empty.contains("import_batch"));
    }

    fn imported_archive_without_marks() -> Archive {
        let mut archive = imported_archive();
        archive.imports.clear();
        archive.exercises[0].import_batch = None;
        archive.workouts[0].import_batch = None;
        archive
    }

    #[test]
    fn archives_refuse_inconsistent_imports() {
        let unknown = |archive: &mut Archive| archive.workouts[0].import_batch = Some(new_id());
        let unknown_exercise =
            |archive: &mut Archive| archive.exercises[0].import_batch = Some(new_id());
        let unfinished = |archive: &mut Archive| archive.workouts[0].finished_ms = None;
        let duplicate_batch = |archive: &mut Archive| {
            let copy = archive.imports[0].clone();
            archive.imports.push(copy);
        };
        let key_twice_in_batch = |archive: &mut Archive| {
            let copy = archive.imports[0].workouts[0].clone();
            archive.imports[0].workouts.push(copy);
        };
        let key_in_two_batches = |archive: &mut Archive| {
            let key = archive.imports[0].workouts[0].key.clone();
            archive.imports.push(batch(&new_id(), &[&key]));
        };
        let bad_digest = |archive: &mut Archive| archive.imports[0].workouts[0].digest = "x".into();
        type Change<'a> = &'a dyn Fn(&mut Archive);
        let cases: [(&str, Change); 7] = [
            ("a workout names a missing batch", &unknown),
            ("an exercise names a missing batch", &unknown_exercise),
            ("an unfinished workout is marked", &unfinished),
            ("a batch ID repeats", &duplicate_batch),
            ("a key repeats within a batch", &key_twice_in_batch),
            ("a key repeats across batches", &key_in_two_batches),
            ("a digest isn't SHA-256 hex", &bad_digest),
        ];
        for (case, change) in cases {
            let mut archive = imported_archive();
            change(&mut archive);
            assert!(archive.validate().is_err(), "{case}");
        }
        let source: Result<ImportBatch, _> = serde_json::from_str(
            r#"{"id":"00000000-0000-4000-8000-000000000001","source":"fitbod","imported_ms":1,"workouts":[]}"#,
        );
        assert!(
            source.is_err(),
            "only Strong and Hevy are sources in this version"
        );
    }

    /// Keys are unique per source: the same workout key may come from Strong and from Hevy, but
    /// not twice from Hevy (spec 014, data-model.md "Import batch" `source`).
    #[test]
    fn import_keys_are_unique_within_each_source() {
        let hevy = |keys: &[&str]| {
            let mut batch = batch(&new_id(), keys);
            batch.source = ImportSource::Hevy;
            batch
        };
        let mut archive = imported_archive();
        let key = archive.imports[0].workouts[0].key.clone();
        archive.imports.push(hevy(&[&key]));
        archive
            .validate()
            .expect("the same key from two sources is valid");
        archive.imports.push(hevy(&[&key]));
        assert!(
            archive.validate().is_err(),
            "a key repeated across Hevy batches is refused"
        );
    }
}
