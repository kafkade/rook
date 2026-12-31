//! User exercise management (#18, ADR 0004): create, edit, archive, and merge.
//!
//! Bundled library entries are read-only. Name collisions are checked only
//! against active user exercises when a name is created, changed, or restored;
//! archives keep accepting older stores that already contain equal names.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashSet};
use std::hash::{Hash, Hasher};

use crate::{
    Archive, Equipment, Exercise, MeasureType, Muscle, ValidationError, catalog,
    default_distance_unit, distance_hint, is_library_id, last_distance_unit, library, new_id,
    normalized_name, require, reset_plan_targets, validate_name,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ExerciseInput {
    pub name: String,
    pub measure: MeasureType,
    pub equipment: Option<Equipment>,
    pub primary_muscles: Vec<Muscle>,
    pub secondary_muscles: Vec<Muscle>,
}

/// How much stored work references an exercise.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExerciseUsage {
    pub exercise_id: String,
    pub routines: u32,
    /// Finished workouts with at least one completed set of the exercise other than a warm-up.
    pub sessions: u32,
    pub completed_sets: u32,
    pub last_finished_ms: Option<i64>,
    pub in_active_workout: bool,
}

/// What a merge will move, plus a fingerprint of the affected records so a
/// confirmation cannot apply to data that changed after the preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePreview {
    pub source_ids: Vec<String>,
    pub source_names: Vec<String>,
    pub target_id: String,
    pub target_name: String,
    /// Combined usage of every source; `exercise_id` is empty.
    pub sources: ExerciseUsage,
    pub fingerprint: String,
}

fn read_only() -> ValidationError {
    ValidationError("Library exercises can't be changed. Create your own exercise instead.".into())
}

fn user_index(user: &[Exercise], id: &str) -> Result<usize, ValidationError> {
    if is_library_id(id) {
        return Err(read_only());
    }
    user.iter()
        .position(|exercise| exercise.id == id)
        .ok_or_else(|| ValidationError("The exercise no longer exists.".into()))
}

fn reject_collision(
    user: &[Exercise],
    name: &str,
    except: Option<&str>,
) -> Result<(), ValidationError> {
    let wanted = normalized_name(name);
    let taken = user.iter().any(|exercise| {
        !exercise.archived
            && Some(exercise.id.as_str()) != except
            && normalized_name(&exercise.name) == wanted
    });
    require(
        !taken,
        "You already have an exercise with this name. Merge the two instead of keeping duplicates.",
    )
}

fn apply_input(exercise: &mut Exercise, input: ExerciseInput) -> Result<(), ValidationError> {
    validate_name(&input.name)?;
    exercise.name = input.name.trim().to_owned();
    exercise.measure = input.measure;
    exercise.equipment = input.equipment;
    exercise.primary_muscles = input.primary_muscles;
    exercise.secondary_muscles = input.secondary_muscles;
    exercise.validate()
}

pub fn create_user_exercise(
    user: &[Exercise],
    input: ExerciseInput,
) -> Result<Exercise, ValidationError> {
    reject_collision(user, &input.name, None)?;
    let mut exercise = Exercise {
        import_batch: None,
        id: new_id(),
        name: String::new(),
        measure: MeasureType::WeightReps,
        equipment: None,
        primary_muscles: Vec::new(),
        secondary_muscles: Vec::new(),
        archived: false,
    };
    apply_input(&mut exercise, input)?;
    Ok(exercise)
}

/// Edits a user exercise. Workout snapshots keep their performed names.
pub fn edit_user_exercise(
    user: &[Exercise],
    id: &str,
    input: ExerciseInput,
) -> Result<Exercise, ValidationError> {
    let mut exercise = user[user_index(user, id)?].clone();
    if !exercise.archived {
        reject_collision(user, &input.name, Some(id))?;
    }
    apply_input(&mut exercise, input)?;
    Ok(exercise)
}

pub fn set_user_exercise_archived(
    user: &[Exercise],
    id: &str,
    archived: bool,
) -> Result<Exercise, ValidationError> {
    let mut exercise = user[user_index(user, id)?].clone();
    if exercise.archived && !archived {
        reject_collision(user, &exercise.name, Some(id))?;
    }
    exercise.archived = archived;
    Ok(exercise)
}

/// Usage for every exercise referenced by routines or workouts.
pub fn exercise_usage(archive: &Archive) -> Vec<ExerciseUsage> {
    let mut usage: std::collections::BTreeMap<String, ExerciseUsage> = Default::default();
    fn entry<'a>(
        usage: &'a mut std::collections::BTreeMap<String, ExerciseUsage>,
        id: &str,
    ) -> &'a mut ExerciseUsage {
        usage.entry(id.to_owned()).or_insert_with(|| ExerciseUsage {
            exercise_id: id.to_owned(),
            ..ExerciseUsage::default()
        })
    }
    for routine in &archive.routines {
        let ids: BTreeSet<&str> = routine
            .exercises
            .iter()
            .map(|plan| plan.exercise_id.as_str())
            .collect();
        for id in ids {
            entry(&mut usage, id).routines += 1;
        }
    }
    for workout in &archive.workouts {
        let mut completed: std::collections::BTreeMap<&str, u32> = Default::default();
        for exercise in &workout.exercises {
            *completed.entry(exercise.exercise_id.as_str()).or_default() += exercise
                .sets
                .iter()
                .filter(|set| set.counts_as_work())
                .count()
                as u32;
        }
        for (id, sets) in completed {
            let item = entry(&mut usage, id);
            match workout.finished_ms {
                Some(finished) if sets > 0 => {
                    item.sessions += 1;
                    item.completed_sets += sets;
                    item.last_finished_ms = Some(
                        item.last_finished_ms
                            .map_or(finished, |last| last.max(finished)),
                    );
                }
                Some(_) => {}
                None => item.in_active_workout = true,
            }
        }
    }
    usage.into_values().collect()
}

/// Combined usage of a set of exercises, counting each workout once.
fn combined_usage(archive: &Archive, ids: &HashSet<&str>) -> ExerciseUsage {
    let mut usage = ExerciseUsage {
        routines: archive
            .routines
            .iter()
            .filter(|routine| {
                routine
                    .exercises
                    .iter()
                    .any(|plan| ids.contains(plan.exercise_id.as_str()))
            })
            .count() as u32,
        ..ExerciseUsage::default()
    };
    for workout in &archive.workouts {
        let rows: Vec<_> = workout
            .exercises
            .iter()
            .filter(|exercise| ids.contains(exercise.exercise_id.as_str()))
            .collect();
        if rows.is_empty() {
            continue;
        }
        let sets = rows
            .iter()
            .flat_map(|exercise| &exercise.sets)
            .filter(|set| set.counts_as_work())
            .count() as u32;
        match workout.finished_ms {
            Some(finished) if sets > 0 => {
                usage.sessions += 1;
                usage.completed_sets += sets;
                usage.last_finished_ms = Some(
                    usage
                        .last_finished_ms
                        .map_or(finished, |last| last.max(finished)),
                );
            }
            Some(_) => {}
            None => usage.in_active_workout = true,
        }
    }
    usage
}

fn encode<T: serde::Serialize>(value: &T) -> Result<String, ValidationError> {
    serde_json::to_string(value)
        .map_err(|_| ValidationError("A record could not be compared.".into()))
}

/// Digest of the sources, the target, and every record that references a source.
fn fingerprint(
    archive: &Archive,
    sources: &HashSet<&str>,
    target: &str,
) -> Result<String, ValidationError> {
    let mut hasher = DefaultHasher::new();
    let mut ids: Vec<_> = sources.iter().collect();
    ids.sort();
    ids.hash(&mut hasher);
    target.hash(&mut hasher);
    for exercise in archive
        .exercises
        .iter()
        .filter(|exercise| sources.contains(exercise.id.as_str()) || exercise.id == target)
    {
        encode(exercise)?.hash(&mut hasher);
    }
    for routine in archive.routines.iter().filter(|routine| {
        routine
            .exercises
            .iter()
            .any(|plan| sources.contains(plan.exercise_id.as_str()))
    }) {
        encode(routine)?.hash(&mut hasher);
    }
    for workout in archive.workouts.iter().filter(|workout| {
        workout
            .exercises
            .iter()
            .any(|exercise| sources.contains(exercise.exercise_id.as_str()))
    }) {
        encode(workout)?.hash(&mut hasher);
    }
    for (id, seconds) in archive
        .settings
        .rest_defaults
        .iter()
        .filter(|(id, _)| sources.contains(id.as_str()) || *id == target)
    {
        (id, seconds).hash(&mut hasher);
    }
    for (id, choice) in archive
        .settings
        .plates
        .bar_choices
        .iter()
        .filter(|(id, _)| sources.contains(id.as_str()) || *id == target)
    {
        (id, choice).hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}

fn source_set<'a>(
    archive: &Archive,
    sources: &'a [String],
    target: &str,
) -> Result<(HashSet<&'a str>, Vec<String>), ValidationError> {
    require(
        !sources.is_empty(),
        "Choose at least one exercise to merge.",
    )?;
    let mut set = HashSet::new();
    let mut names = Vec::new();
    for source in sources {
        require(set.insert(source.as_str()), "An exercise was chosen twice.")?;
        require(
            source != target,
            "Choose a different exercise to merge into.",
        )?;
        names.push(
            archive.exercises[user_index(&archive.exercises, source)?]
                .name
                .clone(),
        );
    }
    Ok((set, names))
}

fn target_name(archive: &Archive, target: &str) -> Result<String, ValidationError> {
    if is_library_id(target) {
        let entry = library()?
            .get(target)
            .ok_or_else(|| ValidationError("The target exercise no longer exists.".into()))?;
        require(
            entry.replaced_by.is_none(),
            "This library exercise was retired. Choose its replacement instead.",
        )?;
        return Ok(entry.name.clone());
    }
    let exercise = archive
        .exercises
        .iter()
        .find(|exercise| exercise.id == target)
        .ok_or_else(|| ValidationError("The target exercise no longer exists.".into()))?;
    require(
        !exercise.archived,
        "Restore the archived exercise before merging into it.",
    )?;
    Ok(exercise.name.clone())
}

pub fn merge_preview(
    archive: &Archive,
    sources: &[String],
    target: &str,
) -> Result<MergePreview, ValidationError> {
    let (set, source_names) = source_set(archive, sources, target)?;
    Ok(MergePreview {
        source_ids: sources.to_vec(),
        source_names,
        target_id: target.to_owned(),
        target_name: target_name(archive, target)?,
        sources: combined_usage(archive, &set),
        fingerprint: fingerprint(archive, &set, target)?,
    })
}

/// Moves every routine entry and logged exercise from each source to `target`
/// and removes the sources. Rows, template IDs, set IDs, and performed names
/// are kept, so history reads exactly as it was performed.
pub fn merge_exercises(
    archive: &Archive,
    sources: &[String],
    target: &str,
    expected_fingerprint: &str,
) -> Result<Archive, ValidationError> {
    let preview = merge_preview(archive, sources, target)?;
    require(
        preview.fingerprint == expected_fingerprint,
        "Your data changed since the preview. Review the merge again.",
    )?;
    let set: HashSet<&str> = sources.iter().map(String::as_str).collect();
    let mut merged = archive.clone();
    merged
        .exercises
        .retain(|exercise| !set.contains(exercise.id.as_str()));
    for plan in merged
        .routines
        .iter_mut()
        .flat_map(|routine| routine.exercises.iter_mut())
        .filter(|plan| set.contains(plan.exercise_id.as_str()))
    {
        plan.exercise_id = target.to_owned();
    }
    let target_measure = catalog(&merged.exercises)?
        .into_iter()
        .find(|exercise| exercise.id == target)
        .map_or(MeasureType::WeightReps, |exercise| exercise.measure);
    reset_targets_for(&mut merged, target, target_measure);
    // The target keeps its own remembered rest; otherwise the source with the
    // smallest ID wins, the same canonical order the fingerprint uses.
    let mut ordered: Vec<&str> = set.iter().copied().collect();
    ordered.sort_unstable();
    let inherited = ordered
        .iter()
        .find_map(|id| merged.settings.rest_defaults.get(*id).copied());
    merged
        .settings
        .rest_defaults
        .retain(|id, _| !set.contains(id.as_str()));
    if let Some(seconds) = inherited {
        merged
            .settings
            .rest_defaults
            .entry(target.to_owned())
            .or_insert(seconds);
    }
    // Remembered bars follow the same rule.
    let choices = &mut merged.settings.plates.bar_choices;
    let inherited = ordered.iter().find_map(|id| choices.get(*id).cloned());
    choices.retain(|id, _| !set.contains(id.as_str()));
    if let Some(choice) = inherited {
        choices.entry(target.to_owned()).or_insert(choice);
    }
    for exercise in merged
        .workouts
        .iter_mut()
        .flat_map(|workout| workout.exercises.iter_mut())
        .filter(|exercise| set.contains(exercise.exercise_id.as_str()))
    {
        exercise.exercise_id = target.to_owned();
    }
    merged.validate()?;
    Ok(merged)
}

/// Resets routine targets written for another measure than `measure` for
/// one exercise, keeping each slot's ID, set count, and rest. Used when an
/// exercise's measure changes or a merge relinks plans to another measure.
pub fn reset_targets_for(archive: &mut Archive, exercise_id: &str, measure: MeasureType) {
    let unit = default_distance_unit(
        last_distance_unit(&archive.workouts, exercise_id).or(distance_hint(exercise_id)),
        &archive.settings,
    );
    for plan in archive
        .routines
        .iter_mut()
        .flat_map(|routine| routine.exercises.iter_mut())
        .filter(|plan| plan.exercise_id == exercise_id && plan.measure != measure)
    {
        reset_plan_targets(plan, measure, unit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ARCHIVE_VERSION, ExercisePlan, Routine, Settings, Workout, WorkoutExercise, WorkoutSet,
    };

    fn input(name: &str) -> ExerciseInput {
        ExerciseInput {
            name: name.into(),
            measure: MeasureType::WeightReps,
            equipment: Some(Equipment::Barbell),
            primary_muscles: vec![Muscle::Chest],
            secondary_muscles: vec![Muscle::Triceps],
        }
    }

    #[test]
    fn create_edit_and_restore_reject_active_user_name_collisions_only() {
        let press = create_user_exercise(&[], input("Synthetic press")).expect("create");
        assert_eq!(press.equipment, Some(Equipment::Barbell));
        let user = vec![press.clone()];
        assert!(create_user_exercise(&user, input("  synthetic   PRESS")).is_err());
        assert!(
            create_user_exercise(&user, input("Barbell bench press")).is_ok(),
            "library names may be reused"
        );
        let row = create_user_exercise(&user, input("Synthetic row")).expect("row");
        let mut user = vec![press.clone(), row.clone()];
        assert!(edit_user_exercise(&user, &row.id, input("Synthetic press")).is_err());
        let renamed = edit_user_exercise(&user, &press.id, input("Synthetic PRESS")).expect("self");
        assert_eq!(renamed.name, "Synthetic PRESS");

        user[1] = set_user_exercise_archived(&user, &row.id, true).expect("archive");
        let mut duplicate = create_user_exercise(&user, input("Synthetic row")).expect("free name");
        duplicate.id = new_id();
        user.push(duplicate);
        assert!(
            set_user_exercise_archived(&user, &row.id, false).is_err(),
            "restoring a colliding name is refused"
        );
        assert!(
            edit_user_exercise(&user, "rook:barbell-bench-press", input("Mine")).is_err(),
            "library entries are read-only"
        );
        assert!(set_user_exercise_archived(&user, "rook:barbell-bench-press", true).is_err());
        let mut invalid = input("Synthetic");
        invalid.secondary_muscles = vec![Muscle::Chest];
        assert!(create_user_exercise(&[], invalid).is_err());
    }

    fn set(completed: bool) -> WorkoutSet {
        WorkoutSet {
            completed,
            weight_unit: Some(crate::WeightUnit::Kg),
            ..WorkoutSet::new(60.0, 5, crate::SetKind::Working)
        }
    }

    fn logged(exercise_id: &str, name: &str, sets: Vec<WorkoutSet>) -> WorkoutExercise {
        WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: exercise_id.into(),
            name: name.into(),
            rest_seconds: 60,
            sets,
            note: None,
            measure: MeasureType::WeightReps,
        }
    }

    fn fixture() -> (Archive, Exercise, Exercise) {
        let source = create_user_exercise(&[], input("Old bench")).expect("source");
        let other = create_user_exercise(&[], input("Synthetic row")).expect("other");
        let plan = |exercise_id: &str| ExercisePlan {
            id: new_id(),
            exercise_id: exercise_id.into(),
            sets: 3,
            reps: 5,
            weight_kg: 60.0,
            rest_seconds: 60,
            measure: MeasureType::WeightReps,
            target_seconds: None,
            target_distance_m: None,
            distance_unit: None,
        };
        let workout = |started_ms, finished_ms, exercises| Workout {
            import_batch: None,
            id: new_id(),
            routine_id: Some(new_id()),
            routine_name: "Synthetic".into(),
            started_ms,
            finished_ms,
            rest_end_ms: None,
            rest_start_ms: None,
            rest_set_id: None,
            pauses: Vec::new(),
            edited_ms: None,
            exercises,
            note: None,
        };
        let mut archive = Archive {
            imports: Vec::new(),
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: vec![source.clone(), other.clone()],
            routines: vec![Routine {
                id: new_id(),
                name: "Synthetic".into(),
                exercises: vec![
                    plan(&source.id),
                    plan("rook:barbell-bench-press"),
                    plan(&other.id),
                ],
            }],
            workouts: vec![
                workout(
                    3_000,
                    None,
                    vec![logged(&source.id, "Old bench", vec![set(true)])],
                ),
                workout(
                    2_000,
                    Some(2_500),
                    vec![
                        logged(&source.id, "Old bench", vec![set(true), set(false)]),
                        logged(
                            "rook:barbell-bench-press",
                            "Barbell bench press",
                            vec![set(true)],
                        ),
                    ],
                ),
                workout(
                    1_000,
                    Some(1_500),
                    vec![logged(
                        &source.id,
                        "Bench (2025)",
                        vec![set(true), set(true)],
                    )],
                ),
            ],
            layout: crate::RoutineLayout::default(),
        };
        archive.layout = crate::RoutineLayout::starting(&archive.routines);
        archive.validate().expect("fixture");
        (archive, source, other)
    }

    #[test]
    fn merge_preview_counts_usage_and_validates_source_and_target() {
        let (archive, source, other) = fixture();
        let one = |id: &str| vec![id.to_owned()];
        let preview =
            merge_preview(&archive, &one(&source.id), "rook:barbell-bench-press").expect("preview");
        assert_eq!(preview.source_names, ["Old bench"]);
        assert_eq!(preview.target_name, "Barbell bench press");
        assert_eq!(
            (
                preview.sources.routines,
                preview.sources.sessions,
                preview.sources.completed_sets,
                preview.sources.last_finished_ms,
                preview.sources.in_active_workout
            ),
            (1, 2, 3, Some(2_500), true)
        );
        assert!(merge_preview(&archive, &one("rook:barbell-bench-press"), &source.id).is_err());
        assert!(merge_preview(&archive, &one(&source.id), &source.id).is_err());
        assert!(merge_preview(&archive, &one(&source.id), "rook:no-such-movement").is_err());
        assert!(merge_preview(&archive, &one(&source.id), &new_id()).is_err());
        assert!(merge_preview(&archive, &[], &other.id).is_err());
        assert!(
            merge_preview(&archive, &[source.id.clone(), source.id.clone()], &other.id).is_err()
        );
        let mut archived = archive.clone();
        archived.exercises[1].archived = true;
        assert!(merge_preview(&archived, &one(&source.id), &other.id).is_err());
    }

    #[test]
    fn merge_moves_every_reference_keeps_rows_and_performed_names_and_removes_the_source() {
        let (archive, source, _) = fixture();
        let target = "rook:barbell-bench-press";
        let sources = vec![source.id.clone()];
        let preview = merge_preview(&archive, &sources, target).expect("preview");
        let merged =
            merge_exercises(&archive, &sources, target, &preview.fingerprint).expect("merge");
        assert!(
            merged
                .exercises
                .iter()
                .all(|exercise| exercise.id != source.id)
        );
        let all_refs = merged
            .routines
            .iter()
            .flat_map(|routine| {
                routine
                    .exercises
                    .iter()
                    .map(|plan| plan.exercise_id.as_str())
            })
            .chain(
                merged
                    .workouts
                    .iter()
                    .flat_map(|workout| workout.exercises.iter().map(|e| e.exercise_id.as_str())),
            );
        assert!(all_refs.into_iter().all(|id| id != source.id));
        assert_eq!(merged.routines[0].exercises.len(), 3, "both slots kept");
        for (before, after) in archive.workouts.iter().zip(&merged.workouts) {
            assert_eq!(before.exercises.len(), after.exercises.len());
            for (old, new) in before.exercises.iter().zip(&after.exercises) {
                assert_eq!(
                    (&old.id, &old.template_id, &old.name, &old.sets),
                    (&new.id, &new.template_id, &new.name, &new.sets)
                );
            }
        }
        let usage = combined_usage(&merged, &HashSet::from([target]));
        assert_eq!((usage.sessions, usage.completed_sets), (2, 4));
    }

    #[test]
    fn merged_bar_choices_follow_the_rest_default_rule_and_the_fingerprint() {
        let (mut archive, source, other) = fixture();
        let technique = crate::Bar {
            id: crate::new_id(),
            name: "Technique bar".into(),
            weight: 15.0,
        };
        let mut inventory = crate::PlateInventory::default_kg();
        inventory.bars.push(technique.clone());
        let plates = &mut archive.settings.plates;
        plates
            .replace_inventory(crate::WeightUnit::Kg, inventory)
            .expect("inventory");
        plates
            .choose_bar(&other.id, crate::WeightUnit::Kg, &technique.id)
            .expect("choice");
        let target = "rook:barbell-bench-press";
        let sources = vec![source.id.clone(), other.id.clone()];
        let preview = merge_preview(&archive, &sources, target).expect("preview");
        let merged =
            merge_exercises(&archive, &sources, target, &preview.fingerprint).expect("merge");
        let choices = &merged.settings.plates.bar_choices;
        assert_eq!(
            choices.keys().collect::<Vec<_>>(),
            [target],
            "sources removed"
        );
        assert_eq!(
            merged
                .settings
                .plates
                .bar_for(target, crate::WeightUnit::Kg)
                .expect("bar"),
            &technique
        );

        let mut kept = archive.clone();
        kept.settings
            .plates
            .choose_bar(target, crate::WeightUnit::Kg, crate::DEFAULT_KG_BAR_ID)
            .expect("default");
        let mut own = crate::PlateInventory::default_kg();
        let heavy = crate::Bar {
            id: crate::new_id(),
            name: "Heavy bar".into(),
            weight: 25.0,
        };
        own.bars.extend([technique.clone(), heavy.clone()]);
        kept.settings
            .plates
            .replace_inventory(crate::WeightUnit::Kg, own)
            .expect("inventory");
        kept.settings
            .plates
            .choose_bar(target, crate::WeightUnit::Kg, &heavy.id)
            .expect("target choice");
        let preview = merge_preview(&kept, &sources, target).expect("preview");
        assert_ne!(
            preview.fingerprint,
            merge_preview(&archive, &sources, target)
                .expect("preview")
                .fingerprint,
            "bar choices are part of the fingerprint"
        );
        let merged = merge_exercises(&kept, &sources, target, &preview.fingerprint).expect("merge");
        assert_eq!(
            merged
                .settings
                .plates
                .bar_for(target, crate::WeightUnit::Kg)
                .expect("bar"),
            &heavy,
            "the target keeps its own bar"
        );
    }

    #[test]
    fn sessions_count_only_finished_workouts_with_a_completed_set() {
        let (mut archive, source, _) = fixture();
        archive.workouts[2].exercises[0].sets = vec![set(false)];
        archive.workouts[2].exercises.push(logged(
            "rook:barbell-bench-press",
            "Barbell bench press",
            vec![set(true)],
        ));
        let usage = exercise_usage(&archive);
        let of = |id: &str| usage.iter().find(|item| item.exercise_id == id).cloned();
        let source = of(&source.id).expect("source usage");
        assert_eq!((source.sessions, source.completed_sets), (1, 1));
        assert!(source.in_active_workout);
        assert_eq!(of("rook:barbell-bench-press").expect("library").sessions, 2);
    }

    #[test]
    fn several_sources_merge_in_one_step_and_shared_workouts_count_once() {
        let (archive, source, other) = fixture();
        let sources = vec![source.id.clone(), other.id.clone()];
        let target = "rook:barbell-bench-press";
        let mut shared = archive.clone();
        shared.workouts[1]
            .exercises
            .push(logged(&other.id, "Synthetic row", vec![set(true)]));
        let preview = merge_preview(&shared, &sources, target).expect("preview");
        assert_eq!(preview.source_names, ["Old bench", "Synthetic row"]);
        assert_eq!(
            (preview.sources.sessions, preview.sources.completed_sets),
            (2, 4)
        );
        let merged =
            merge_exercises(&shared, &sources, target, &preview.fingerprint).expect("merge");
        assert!(merged.exercises.is_empty());
    }

    #[test]
    fn merging_into_another_measure_resets_relinked_targets_but_not_history() {
        let (archive, source, _) = fixture();
        let sources = vec![source.id.clone()];
        let preview = merge_preview(&archive, &sources, "rook:plank").expect("preview");
        let merged =
            merge_exercises(&archive, &sources, "rook:plank", &preview.fingerprint).expect("merge");
        let plan = &merged.routines[0].exercises[0];
        assert_eq!(
            (
                plan.exercise_id.as_str(),
                plan.measure,
                plan.target_seconds,
                plan.reps
            ),
            ("rook:plank", MeasureType::Duration, Some(60), 0)
        );
        assert_eq!(
            merged.routines[0].exercises[1].measure,
            MeasureType::WeightReps,
            "other slots untouched"
        );
        assert!(
            merged.workouts[1]
                .exercises
                .iter()
                .all(|exercise| exercise.measure == MeasureType::WeightReps),
            "history keeps the measure it was performed with"
        );
    }

    #[test]
    fn merge_refuses_when_affected_records_changed_after_the_preview() {
        let (mut archive, source, other) = fixture();
        let sources = vec![source.id.clone()];
        let preview = merge_preview(&archive, &sources, &other.id).expect("preview");
        archive.workouts[1].exercises[0].sets[1].completed = true;
        assert!(merge_exercises(&archive, &sources, &other.id, &preview.fingerprint).is_err());
        let fresh = merge_preview(&archive, &sources, &other.id).expect("preview");
        assert!(merge_exercises(&archive, &sources, &other.id, &fresh.fingerprint).is_ok());
    }
}
