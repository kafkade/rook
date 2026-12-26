//! The routine arrangement and its rules (spec 007, ADR 0016): the order of
//! routines, the folders that hold them, the starting order for data saved
//! before arrangements existed, and how a routine is duplicated.
//!
//! Every operation checks its input before changing anything, so a failed one
//! leaves the arrangement as it was.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    ExercisePlan, Routine, ValidationError, new_id, normalized_name, require, unique_id,
    validate_name,
};

const MAX_NAME_CHARS: usize = 120;
const COPY: &str = " copy";

/// Where every routine appears. List order is display order, and each routine
/// is listed exactly once, in one folder or in `unfiled`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutineLayout {
    pub folders: Vec<RoutineFolder>,
    /// Routines in no folder, shown after the folders.
    pub unfiled: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutineFolder {
    pub id: String,
    pub name: String,
    pub routines: Vec<String>,
}

fn missing_routine() -> ValidationError {
    ValidationError("The routine no longer exists.".into())
}

impl RoutineLayout {
    /// The arrangement for data saved before arrangements existed: no folders,
    /// in the alphabetical order those versions showed (FR-012).
    pub fn starting(routines: &[Routine]) -> Self {
        let mut order: Vec<_> = routines
            .iter()
            .map(|routine| (routine.name.to_lowercase(), &routine.id))
            .collect();
        order.sort();
        Self {
            folders: Vec::new(),
            unfiled: order.into_iter().map(|(_, id)| id.clone()).collect(),
        }
    }

    pub fn validate(&self, routines: &[Routine]) -> Result<(), ValidationError> {
        let mut folder_ids = HashSet::new();
        let mut names = HashSet::new();
        for folder in &self.folders {
            unique_id(&folder.id, &mut folder_ids)?;
            validate_name(&folder.name)?;
            require(
                folder.name.trim() == folder.name,
                "A folder name has surrounding whitespace.",
            )?;
            require(
                names.insert(normalized_name(&folder.name)),
                "Two folders have the same name.",
            )?;
        }
        let known: HashSet<&str> = routines.iter().map(|routine| routine.id.as_str()).collect();
        let mut listed = HashSet::new();
        for (_, id) in self.placements() {
            require(
                known.contains(id),
                "The routine order lists an unknown routine.",
            )?;
            require(
                listed.insert(id),
                "The routine order lists a routine more than once.",
            )?;
        }
        require(
            listed.len() == known.len(),
            "The routine order is missing a routine.",
        )
    }

    /// Every routine ID in display order, with the ID of its folder.
    pub fn placements(&self) -> impl Iterator<Item = (Option<&str>, &str)> {
        self.folders
            .iter()
            .flat_map(|folder| {
                folder
                    .routines
                    .iter()
                    .map(|id| (Some(folder.id.as_str()), id.as_str()))
            })
            .chain(self.unfiled.iter().map(|id| (None, id.as_str())))
    }

    /// Adds a new routine at the end of No folder (FR-007).
    pub fn append(&mut self, routine_id: &str) {
        self.unfiled.push(routine_id.to_owned());
    }

    /// Forgets a deleted routine.
    pub fn remove(&mut self, routine_id: &str) -> Result<(), ValidationError> {
        let (folder, position) = self.locate(routine_id)?;
        self.list_mut(folder).remove(position);
        Ok(())
    }

    /// Adds a new routine directly after `original_id`, in the same folder.
    pub fn insert_after(
        &mut self,
        original_id: &str,
        routine_id: &str,
    ) -> Result<(), ValidationError> {
        let (folder, position) = self.locate(original_id)?;
        self.list_mut(folder)
            .insert(position + 1, routine_id.to_owned());
        Ok(())
    }

    /// Moves a routine to a folder, or to none. `to_index` counts positions
    /// after the routine is taken out; without one it goes to the end.
    pub fn move_routine(
        &mut self,
        id: &str,
        folder_id: Option<&str>,
        to_index: Option<usize>,
    ) -> Result<(), ValidationError> {
        let (from, position) = self.locate(id)?;
        let target = folder_id.map(|id| self.folder_index(id)).transpose()?;
        let end = self.list_mut(target).len() - usize::from(from == target);
        let to = to_index.unwrap_or(end);
        require(to <= end, "Choose a position within the folder.")?;
        let routine = self.list_mut(from).remove(position);
        self.list_mut(target).insert(to, routine);
        Ok(())
    }

    /// Adds a folder at the end, moves `routine_id` into it when given, and
    /// returns the folder's ID.
    pub fn create_folder(
        &mut self,
        name: &str,
        routine_id: Option<&str>,
    ) -> Result<String, ValidationError> {
        let name = self.folder_name(name, None)?;
        let from = routine_id.map(|id| self.locate(id)).transpose()?;
        let routines = from
            .map(|(folder, position)| self.list_mut(folder).remove(position))
            .into_iter()
            .collect();
        let id = new_id();
        self.folders.push(RoutineFolder {
            id: id.clone(),
            name,
            routines,
        });
        Ok(id)
    }

    pub fn rename_folder(&mut self, id: &str, name: &str) -> Result<(), ValidationError> {
        let index = self.folder_index(id)?;
        self.folders[index].name = self.folder_name(name, Some(id))?;
        Ok(())
    }

    /// Moves a folder and its routines so the folder ends at `to_index`.
    pub fn move_folder(&mut self, id: &str, to_index: usize) -> Result<(), ValidationError> {
        let from = self.folder_index(id)?;
        require(
            to_index < self.folders.len(),
            "Choose a position among the folders.",
        )?;
        let folder = self.folders.remove(from);
        self.folders.insert(to_index, folder);
        Ok(())
    }

    /// Removes a folder. Its routines move to the end of No folder, or, with
    /// `delete_routines`, leave the arrangement and are returned so the caller
    /// deletes them too.
    pub fn delete_folder(
        &mut self,
        id: &str,
        delete_routines: bool,
    ) -> Result<Vec<String>, ValidationError> {
        let index = self.folder_index(id)?;
        let routines = self.folders.remove(index).routines;
        if delete_routines {
            return Ok(routines);
        }
        self.unfiled.extend(routines);
        Ok(Vec::new())
    }

    /// The trimmed name, unless it's invalid or another folder has it.
    fn folder_name(&self, name: &str, except: Option<&str>) -> Result<String, ValidationError> {
        let name = name.trim();
        validate_name(name)?;
        let wanted = normalized_name(name);
        require(
            !self.folders.iter().any(|folder| {
                Some(folder.id.as_str()) != except && normalized_name(&folder.name) == wanted
            }),
            "Another folder already has this name.",
        )?;
        Ok(name.to_owned())
    }

    fn folder_index(&self, id: &str) -> Result<usize, ValidationError> {
        self.folders
            .iter()
            .position(|folder| folder.id == id)
            .ok_or_else(|| ValidationError("The folder no longer exists.".into()))
    }

    /// A routine's folder index, or none, and its position there.
    fn locate(&self, routine_id: &str) -> Result<(Option<usize>, usize), ValidationError> {
        let position = |list: &[String]| list.iter().position(|id| id == routine_id);
        self.folders
            .iter()
            .enumerate()
            .find_map(|(index, folder)| Some((Some(index), position(&folder.routines)?)))
            .or_else(|| Some((None, position(&self.unfiled)?)))
            .ok_or_else(missing_routine)
    }

    fn list_mut(&mut self, folder: Option<usize>) -> &mut Vec<String> {
        match folder {
            Some(index) => &mut self.folders[index].routines,
            None => &mut self.unfiled,
        }
    }
}

impl Routine {
    /// An independent copy with new identifiers and the first free "copy" name
    /// among `routines` (FR-009, FR-010). Entries keep their exercise links,
    /// including links to archived exercises, so history stays combined.
    pub fn duplicate(&self, routines: &[Self]) -> Self {
        Self {
            id: new_id(),
            name: copy_name(&self.name, routines),
            exercises: self
                .exercises
                .iter()
                .map(|plan| ExercisePlan {
                    id: new_id(),
                    ..plan.clone()
                })
                .collect(),
        }
    }
}

fn copy_name(original: &str, routines: &[Routine]) -> String {
    let taken: HashSet<String> = routines
        .iter()
        .map(|routine| normalized_name(&routine.name))
        .collect();
    let base = copy_base(original.trim());
    let mut number = 1_u32;
    loop {
        let suffix = match number {
            1 => COPY.to_owned(),
            _ => format!("{COPY} {number}"),
        };
        let kept: String = base
            .chars()
            .take(MAX_NAME_CHARS - suffix.len())
            .collect::<String>()
            .trim_end()
            .to_owned();
        let name = kept + &suffix;
        if !taken.contains(&normalized_name(&name)) {
            return name;
        }
        number += 1;
    }
}

/// The name without a trailing " copy" or " copy N" (N ≥ 2).
fn copy_base(name: &str) -> &str {
    let unnumbered = name.rsplit_once(' ').and_then(|(rest, number)| {
        let numbered = number.bytes().all(|byte| byte.is_ascii_digit())
            && !number.starts_with('0')
            && number.parse::<u32>().is_ok_and(|number| number >= 2);
        (numbered && rest.ends_with(COPY)).then_some(rest)
    });
    let name = unnumbered.unwrap_or(name);
    name.strip_suffix(COPY).unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Exercise, MeasureType};

    fn routine(name: &str) -> Routine {
        Routine {
            id: new_id(),
            name: name.into(),
            exercises: vec![ExercisePlan {
                id: new_id(),
                exercise_id: "rook:barbell-bench-press".into(),
                sets: 3,
                reps: 5,
                weight_kg: 60.0,
                rest_seconds: 120,
                measure: MeasureType::WeightReps,
                target_seconds: None,
                target_distance_m: None,
                distance_unit: None,
            }],
        }
    }

    /// Two folders of two and one routines, an empty folder, and two unfiled.
    fn arranged() -> (Vec<Routine>, RoutineLayout) {
        let routines: Vec<_> = ["A", "B", "C", "D", "E"].map(routine).into();
        let id = |index: usize| routines[index].id.clone();
        let folder = |name: &str, routines| RoutineFolder {
            id: new_id(),
            name: name.into(),
            routines,
        };
        let layout = RoutineLayout {
            folders: vec![
                folder("Strength", vec![id(0), id(1)]),
                folder("Travel", vec![id(2)]),
                folder("Deload", Vec::new()),
            ],
            unfiled: vec![id(3), id(4)],
        };
        layout.validate(&routines).expect("valid arrangement");
        (routines, layout)
    }

    #[test]
    fn every_validation_rule_rejects_its_violation() {
        type Change = fn(&mut RoutineLayout);
        let cases: [(&str, Change); 11] = [
            ("missing", |layout| {
                layout.unfiled.pop();
            }),
            ("repeated in a list", |layout| {
                let id = layout.unfiled[0].clone();
                layout.unfiled.push(id);
            }),
            ("repeated across lists", |layout| {
                let id = layout.unfiled[0].clone();
                layout.folders[2].routines.push(id);
            }),
            ("repeated instead of another", |layout| {
                layout.unfiled[1] = layout.unfiled[0].clone();
            }),
            ("unknown", |layout| layout.unfiled.push(new_id())),
            ("folder ID", |layout| layout.folders[0].id = "folder".into()),
            ("repeated folder ID", |layout| {
                layout.folders[1].id = layout.folders[0].id.clone();
            }),
            ("repeated folder name", |layout| {
                layout.folders[1].name = "STRENGTH".into();
            }),
            ("blank name", |layout| layout.folders[0].name = " ".into()),
            ("long name", |layout| {
                layout.folders[0].name = "é".repeat(121)
            }),
            ("untrimmed name", |layout| {
                layout.folders[0].name = "Strength ".into();
            }),
        ];
        for (rule, change) in cases {
            let (routines, mut layout) = arranged();
            change(&mut layout);
            assert!(layout.validate(&routines).is_err(), "{rule}");
        }
        let (routines, mut layout) = arranged();
        layout.folders[0].name = "é".repeat(120);
        assert!(layout.validate(&routines).is_ok());
    }

    #[test]
    fn the_starting_order_is_alphabetical_with_ties_by_identifier() {
        let mut routines: Vec<_> = ["b", "a", "C", "A", "Édith"].map(routine).into();
        routines[1].id = "ffffffff-0000-4000-8000-000000000000".into();
        routines[3].id = "00000000-0000-4000-8000-000000000001".into();
        let layout = RoutineLayout::starting(&routines);
        let expected: Vec<_> = [3, 1, 0, 2, 4].map(|i| routines[i].id.clone()).into();
        assert_eq!(layout.unfiled, expected);
        assert!(layout.folders.is_empty());
        layout.validate(&routines).expect("valid");
    }

    #[test]
    fn a_routine_moves_from_every_position_to_every_other() {
        let routines: Vec<_> = ["A", "B", "C", "D", "E"].map(routine).into();
        let start = RoutineLayout::starting(&routines);
        for from in 0..5 {
            for to in 0..5 {
                let id = &start.unfiled[from];
                let mut layout = start.clone();
                layout.move_routine(id, None, Some(to)).expect("move");
                assert_eq!(&layout.unfiled[to], id);
                let rest = |list: &[String]| -> Vec<String> {
                    list.iter().filter(|item| *item != id).cloned().collect()
                };
                assert_eq!(rest(&layout.unfiled), rest(&start.unfiled));
                assert_eq!(layout == start, from == to);
            }
            let id = &start.unfiled[from];
            let mut layout = start.clone();
            layout.move_routine(id, None, None).expect("move to end");
            assert_eq!(layout.unfiled.last(), Some(id));
        }
        let mut layout = start.clone();
        let id = start.unfiled[0].clone();
        assert!(layout.move_routine(&id, None, Some(5)).is_err());
        assert!(layout.move_routine(&new_id(), None, Some(0)).is_err());
        assert!(layout.move_routine(&id, Some(&new_id()), None).is_err());
        assert_eq!(layout, start);
    }

    #[test]
    fn routines_move_between_folders_and_out() {
        let (routines, start) = arranged();
        let targets: Vec<_> = start
            .folders
            .iter()
            .map(|folder| Some(folder.id.clone()))
            .chain([None])
            .collect();
        for routine in &routines {
            for target in &targets {
                let target = target.as_deref();
                let others = start
                    .placements()
                    .filter(|(folder, id)| *folder == target && *id != routine.id)
                    .count();
                for index in (0..=others).map(Some).chain([None]) {
                    let mut layout = start.clone();
                    layout
                        .move_routine(&routine.id, target, index)
                        .expect("move");
                    layout.validate(&routines).expect("each listed once");
                    let listed: Vec<_> = layout
                        .placements()
                        .filter(|(folder, _)| *folder == target)
                        .collect();
                    assert_eq!(listed[index.unwrap_or(others)].1, routine.id);
                }
                let mut layout = start.clone();
                assert!(
                    layout
                        .move_routine(&routine.id, target, Some(others + 1))
                        .is_err()
                );
                assert_eq!(layout, start);
            }
        }
    }

    #[test]
    fn folders_are_created_renamed_and_moved() {
        let (routines, start) = arranged();
        let mut layout = start.clone();
        let id = layout.create_folder("  Hypertrophy ", None).expect("new");
        assert_eq!(layout.folders[..3], start.folders[..]);
        assert_eq!(
            layout.folders[3],
            RoutineFolder {
                id,
                name: "Hypertrophy".into(),
                routines: Vec::new()
            }
        );

        let mut layout = start.clone();
        layout
            .create_folder("Hypertrophy", Some(&routines[1].id))
            .expect("new with a routine");
        layout.validate(&routines).expect("listed once");
        assert_eq!(layout.folders[3].routines, [routines[1].id.clone()]);
        assert_eq!(layout.folders[0].routines, [routines[0].id.clone()]);

        let strength = start.folders[0].id.clone();
        let mut layout = start.clone();
        layout.rename_folder(&strength, "STRENGTH").expect("case");
        assert_eq!(layout.folders[0].name, "STRENGTH");
        layout.rename_folder(&strength, " Power ").expect("rename");
        assert_eq!(layout.folders[0].name, "Power");
        assert_eq!(layout.folders[0].routines, start.folders[0].routines);

        let mut layout = start.clone();
        let long = "x".repeat(121);
        for name in ["", "  ", long.as_str(), "travel", " TRAVEL  "] {
            assert!(layout.create_folder(name, None).is_err(), "{name}");
            assert!(layout.rename_folder(&strength, name).is_err(), "{name}");
        }
        assert!(layout.create_folder("New", Some(&new_id())).is_err());
        assert!(layout.rename_folder(&new_id(), "New").is_err());
        assert_eq!(layout, start);

        for from in 0..3 {
            for to in 0..3 {
                let mut layout = start.clone();
                let folder = &start.folders[from];
                layout.move_folder(&folder.id, to).expect("move");
                assert_eq!(&layout.folders[to], folder);
                let rest = |layout: &RoutineLayout| -> Vec<RoutineFolder> {
                    let mut folders = layout.folders.clone();
                    folders.retain(|item| item.id != folder.id);
                    folders
                };
                assert_eq!(rest(&layout), rest(&start));
            }
        }
        assert!(layout.move_folder(&strength, 3).is_err());
        assert!(layout.move_folder(&new_id(), 0).is_err());
        assert_eq!(layout, start);
    }

    #[test]
    fn deleting_a_folder_keeps_or_releases_its_routines() {
        let (routines, start) = arranged();
        let id = |index: usize| routines[index].id.clone();
        let strength = &start.folders[0].id;

        let mut layout = start.clone();
        assert!(layout.delete_folder(strength, false).expect("k").is_empty());
        assert_eq!(layout.unfiled, [id(3), id(4), id(0), id(1)]);
        assert_eq!(layout.folders, start.folders[1..]);

        let mut layout = start.clone();
        let removed = layout.delete_folder(strength, true).expect("delete");
        assert_eq!(removed, [id(0), id(1)]);
        assert_eq!(layout.unfiled, start.unfiled);
        assert_eq!(layout.folders, start.folders[1..]);

        for delete_routines in [false, true] {
            let mut layout = start.clone();
            let removed = layout.delete_folder(&start.folders[2].id, delete_routines);
            assert!(removed.expect("empty folder").is_empty());
            layout.validate(&routines).expect("every routine kept");
            let after = layout.clone();
            assert!(layout.delete_folder(&new_id(), delete_routines).is_err());
            assert_eq!(layout, after);
        }
    }

    #[test]
    fn copies_take_the_first_free_name() {
        let long = "x".repeat(120);
        let spaced = format!("{} {}", "x".repeat(114), "y".repeat(5));
        let cases: [(&str, &[&str], String); 13] = [
            ("Upper A", &[], "Upper A copy".into()),
            ("Upper A", &["Upper A copy"], "Upper A copy 2".into()),
            ("Upper A", &["UPPER a  Copy"], "Upper A copy 2".into()),
            (
                "Upper A",
                &["Upper A copy", "Upper A copy 2"],
                "Upper A copy 3".into(),
            ),
            ("Upper A", &["Upper A copy 2"], "Upper A copy".into()),
            ("Upper A copy", &[], "Upper A copy 2".into()),
            ("Upper A copy 2", &["Upper A copy"], "Upper A copy 3".into()),
            ("Upper A copy 1", &[], "Upper A copy 1 copy".into()),
            ("Week 2", &[], "Week 2 copy".into()),
            ("copy", &[], "copy copy".into()),
            (&long, &[], format!("{} copy", "x".repeat(115))),
            (
                &long,
                &[&format!("{} copy", "x".repeat(115))],
                format!("{} copy 2", "x".repeat(113)),
            ),
            (&spaced, &[], format!("{} copy", "x".repeat(114))),
        ];
        for (original, others, expected) in cases {
            let routines: Vec<_> = std::iter::once(&original)
                .chain(others)
                .map(|name| routine(name))
                .collect();
            let copy = routines[0].duplicate(&routines);
            assert_eq!(copy.name, expected, "{original} with {others:?}");
            copy.validate().expect("valid copy");
        }
    }

    #[test]
    fn a_copy_differs_only_in_name_and_identifiers() {
        let mut archived = Exercise::user("Synthetic archived").expect("exercise");
        archived.archived = true;
        let mut original = routine("Upper A");
        let mut second = original.exercises[0].clone();
        second.id = new_id();
        second.exercise_id = archived.id;
        second.rest_seconds = 45;
        original.exercises.push(second);
        let copy = original.duplicate(std::slice::from_ref(&original));

        assert_ne!(copy.id, original.id);
        assert_eq!(copy.exercises.len(), 2);
        for (copied, plan) in copy.exercises.iter().zip(&original.exercises) {
            assert!(original.exercises.iter().all(|item| item.id != copied.id));
            let same_id = ExercisePlan {
                id: plan.id.clone(),
                ..copied.clone()
            };
            assert_eq!(&same_id, plan);
        }
        assert_ne!(copy.exercises[0].id, copy.exercises[1].id);
    }

    #[test]
    fn created_deleted_and_duplicated_routines_change_only_their_own_place() {
        let (routines, start) = arranged();
        let new = new_id();
        let mut layout = start.clone();
        layout.append(&new);
        assert_eq!(layout.unfiled.last(), Some(&new));
        layout.remove(&new).expect("remove");
        assert_eq!(layout, start);

        layout.insert_after(&routines[0].id, &new).expect("insert");
        assert_eq!(
            layout.folders[0].routines,
            [routines[0].id.clone(), new.clone(), routines[1].id.clone()]
        );
        layout.remove(&new).expect("remove from a folder");
        assert!(layout.remove(&new).is_err());
        assert!(layout.insert_after(&new, &new_id()).is_err());
        assert_eq!(layout, start);
    }
}
