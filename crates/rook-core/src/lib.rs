use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

mod library;
mod manage;
pub use library::*;
pub use manage::*;

pub const MAX_EXERCISES: usize = 50;
pub const MAX_SETS: u32 = 100;
pub const MAX_REST_SECONDS: u32 = 3_600;
pub const KG_PER_POUND: f64 = 0.453_592_37;
pub const ARCHIVE_VERSION: u32 = 3;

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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            unit: WeightUnit::Kg,
            rest_alerts: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasureType {
    WeightReps,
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
}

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
pub struct WorkoutExercise {
    pub id: String,
    pub template_id: String,
    pub exercise_id: String,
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
    /// User exercises only; bundled entries resolve from the compiled library.
    pub exercises: Vec<Exercise>,
    pub routines: Vec<Routine>,
    pub workouts: Vec<Workout>,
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
    pub fn from_draft(
        id: Option<String>,
        name: String,
        exercises: Vec<ExerciseDraft>,
        catalog: &[Exercise],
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
            plans.push(ExercisePlan {
                id: exercise.id.unwrap_or_else(new_id),
                exercise_id,
                sets: exercise.sets,
                reps: exercise.reps,
                weight_kg: exercise.weight_kg,
                rest_seconds: exercise.rest_seconds,
            });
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
            validate_values(exercise.weight_kg, exercise.reps)?;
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
    pub fn from_routine(
        routine: &Routine,
        catalog: &[Exercise],
        started_ms: i64,
        previous: Option<&Self>,
    ) -> Result<Self, ValidationError> {
        let mut exercises = Vec::with_capacity(routine.exercises.len());
        for plan in &routine.exercises {
            let exercise = catalog
                .iter()
                .find(|exercise| exercise.id == plan.exercise_id)
                .ok_or_else(|| ValidationError("A routine exercise no longer exists.".into()))?;
            let earlier = previous.and_then(|workout| {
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
                sets: (0..plan.sets)
                    .map(|index| {
                        let last = earlier
                            .and_then(|exercise| exercise.sets.get(index as usize))
                            .filter(|set| set.completed);
                        WorkoutSet {
                            id: new_id(),
                            weight_kg: last.map_or(plan.weight_kg, |set| set.weight_kg),
                            reps: last.map_or(plan.reps, |set| set.reps),
                            completed: false,
                        }
                    })
                    .collect(),
            });
        }
        Ok(Self {
            id: new_id(),
            routine_id: routine.id.clone(),
            routine_name: routine.name.clone(),
            started_ms,
            finished_ms: None,
            rest_end_ms: None,
            exercises,
        })
    }

    pub fn completed_sets(&self) -> u32 {
        self.exercises
            .iter()
            .flat_map(|exercise| &exercise.sets)
            .filter(|set| set.completed)
            .count() as u32
    }

    pub fn volume_kg(&self) -> f64 {
        self.exercises
            .iter()
            .flat_map(|exercise| &exercise.sets)
            .filter(|set| set.completed)
            .map(|set| set.weight_kg * f64::from(set.reps))
            .sum()
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_id(&self.id)?;
        validate_id(&self.routine_id)?;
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
            !self.exercises.is_empty() && self.exercises.len() <= MAX_EXERCISES,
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
                validate_values(set.weight_kg, set.reps)?;
            }
        }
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
        let mut ids = HashSet::new();
        let mut active = 0;
        for workout in &self.workouts {
            workout.validate()?;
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

    use super::{Settings, WorkoutSet};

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
                    })
                    .collect(),
            })
            .collect(),
        workouts: workouts
            .into_iter()
            .map(|workout| Workout {
                id: workout.id,
                routine_id: workout.routine_id,
                routine_name: workout.routine_name,
                started_ms: workout.started_ms,
                finished_ms: workout.finished_ms,
                rest_end_ms: workout.rest_end_ms,
                exercises: workout
                    .exercises
                    .into_iter()
                    .map(|exercise| WorkoutExercise {
                        exercise_id: exercise.template_id.clone(),
                        id: exercise.id,
                        template_id: exercise.template_id,
                        name: exercise.name,
                        rest_seconds: exercise.rest_seconds,
                        sets: exercise.sets,
                    })
                    .collect(),
            })
            .collect(),
    };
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
        }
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
        )
        .expect("routine");
        let mut archive = Archive {
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: vec![exercise.clone()],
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
        )
        .expect("routine");
        assert!(created.is_empty());
        let mut archive = Archive {
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: Vec::new(),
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
}
