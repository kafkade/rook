//! Bundled starter exercise library (ADR 0004).
//!
//! `data/exercises.json` is compiled into the binary, so the library works
//! offline and is never copied into the user's database. Entries are never
//! removed: a retired entry gains `replaced_by` and stays resolvable for
//! existing routines and history. `data/exercise-ids.txt` freezes every ID
//! that has shipped.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::{
    DistanceUnit, Equipment, Exercise, MeasureType, Muscle, ValidationError, normalized_name,
    require, validate_id, validate_name,
};

pub const LIBRARY_VERSION: u32 = 1;
pub const LIBRARY_PREFIX: &str = "rook:";
pub const MAX_SEARCH_CHARS: usize = 120;
const LIBRARY_JSON: &str = include_str!("../data/exercises.json");
const MAX_LIBRARY_ID_CHARS: usize = 80;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryExercise {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub measure: MeasureType,
    pub equipment: Option<Equipment>,
    pub primary_muscles: Vec<Muscle>,
    pub secondary_muscles: Vec<Muscle>,
    #[serde(default)]
    pub replaced_by: Option<String>,
    /// The distance unit new sets start in when nothing was logged yet.
    #[serde(default)]
    pub distance_unit: Option<DistanceUnit>,
}

impl LibraryExercise {
    /// Catalog form; retired entries appear archived so they are not offered.
    pub fn to_exercise(&self) -> Exercise {
        Exercise {
            import_batch: None,
            id: self.id.clone(),
            name: self.name.clone(),
            measure: self.measure,
            equipment: self.equipment,
            primary_muscles: self.primary_muscles.clone(),
            secondary_muscles: self.secondary_muscles.clone(),
            archived: self.replaced_by.is_some(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LibraryFile {
    version: u32,
    exercises: Vec<LibraryExercise>,
}

#[derive(Debug)]
pub struct Library {
    exercises: Vec<LibraryExercise>,
    index: HashMap<String, usize>,
}

impl Library {
    pub fn exercises(&self) -> &[LibraryExercise] {
        &self.exercises
    }

    pub fn get(&self, id: &str) -> Option<&LibraryExercise> {
        self.index.get(id).map(|&index| &self.exercises[index])
    }

    pub fn contains(&self, id: &str) -> bool {
        self.index.contains_key(id)
    }

    /// The active entry whose name or alias is `name` under `import::import_name`, which
    /// ignores case, spacing and hyphens (spec 012, research R7).
    pub fn find_import_name(&self, name: &str) -> Option<&LibraryExercise> {
        self.exercises
            .iter()
            .filter(|entry| entry.replaced_by.is_none())
            .find(|entry| {
                std::iter::once(&entry.name)
                    .chain(&entry.aliases)
                    .any(|term| crate::import::import_name(term) == name)
            })
    }
}

/// The bundled library, parsed and validated once per process.
pub fn library() -> Result<&'static Library, ValidationError> {
    static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| parse_library(LIBRARY_JSON).map_err(|error| error.0))
        .as_ref()
        .map_err(|message| ValidationError(message.clone()))
}

/// The library's default distance unit for an exercise, if it has one.
pub fn distance_hint(id: &str) -> Option<DistanceUnit> {
    library()
        .ok()
        .and_then(|library| library.get(id))
        .and_then(|exercise| exercise.distance_unit)
}

pub fn is_library_id(id: &str) -> bool {
    id.starts_with(LIBRARY_PREFIX)
}

fn valid_library_id(id: &str) -> bool {
    id.strip_prefix(LIBRARY_PREFIX).is_some_and(|slug| {
        id.len() <= MAX_LIBRARY_ID_CHARS
            && !slug.is_empty()
            && slug.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9'))
            })
    })
}

fn parse_library(json: &str) -> Result<Library, ValidationError> {
    let file: LibraryFile = serde_json::from_str(json)
        .map_err(|_| ValidationError("The bundled exercise library is invalid.".into()))?;
    require(
        file.version == LIBRARY_VERSION,
        "The bundled exercise library version is not supported.",
    )?;
    let mut index = HashMap::new();
    let mut terms = HashSet::new();
    for (position, exercise) in file.exercises.iter().enumerate() {
        require(
            valid_library_id(&exercise.id),
            "A bundled exercise has an invalid identifier.",
        )?;
        require(
            index.insert(exercise.id.clone(), position).is_none(),
            "Duplicate bundled exercise identifiers.",
        )?;
        // Names and aliases must be unique so typed names and imports map to one entry.
        for term in std::iter::once(&exercise.name).chain(&exercise.aliases) {
            validate_name(term)?;
            require(
                terms.insert(normalized_name(term)),
                "A bundled exercise name or alias is used more than once.",
            )?;
        }
        exercise.to_exercise().validate_muscles()?;
    }
    for exercise in &file.exercises {
        if let Some(replacement) = &exercise.replaced_by {
            require(
                index
                    .get(replacement)
                    .is_some_and(|&target| file.exercises[target].replaced_by.is_none()),
                "A retired bundled exercise must name an active replacement.",
            )?;
        }
    }
    Ok(Library {
        exercises: file.exercises,
        index,
    })
}

/// Validates a reference to a user (UUID) or bundled (`rook:`) exercise.
pub fn validate_exercise_id(id: &str) -> Result<(), ValidationError> {
    if is_library_id(id) {
        require(
            library()?.contains(id),
            "A record refers to an unknown library exercise.",
        )
    } else {
        validate_id(id)
    }
}

/// The full catalog: user exercises followed by every bundled entry.
pub fn catalog(user: &[Exercise]) -> Result<Vec<Exercise>, ValidationError> {
    let library = library()?;
    Ok(user
        .iter()
        .cloned()
        .chain(library.exercises().iter().map(LibraryExercise::to_exercise))
        .collect())
}

/// Lowercase alphanumeric words, so "pull up" finds "Pull-up".
pub(crate) fn search_text(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|character| {
            if character.is_alphanumeric() {
                character
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Active exercises matching every query word in the name or one alias,
/// filtered by primary muscle and equipment. Name-prefix matches rank first,
/// then other name matches, then alias matches; ties sort by name.
pub fn search_exercises<'a>(
    catalog: &'a [Exercise],
    query: &str,
    muscle: Option<Muscle>,
    equipment: Option<Equipment>,
) -> Result<Vec<&'a Exercise>, ValidationError> {
    let library = library()?;
    let query = search_text(&query.chars().take(MAX_SEARCH_CHARS).collect::<String>());
    let words: Vec<&str> = query.split_whitespace().collect();
    let matches = |text: &str| words.iter().all(|word| text.contains(word));
    let mut results: Vec<(u8, String, &Exercise)> = catalog
        .iter()
        .filter(|exercise| !exercise.archived)
        .filter(|exercise| muscle.is_none_or(|muscle| exercise.primary_muscles.contains(&muscle)))
        .filter(|exercise| equipment.is_none_or(|equipment| exercise.equipment == Some(equipment)))
        .filter_map(|exercise| {
            let name = search_text(&exercise.name);
            let rank = if name.starts_with(query.as_str()) {
                0
            } else if matches(&name) {
                1
            } else if library.get(&exercise.id).is_some_and(|entry| {
                entry
                    .aliases
                    .iter()
                    .any(|alias| matches(&search_text(alias)))
            }) {
                2
            } else {
                return None;
            };
            Some((rank, name, exercise))
        })
        .collect();
    results.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.id.cmp(&right.2.id))
    });
    Ok(results
        .into_iter()
        .map(|(_, _, exercise)| exercise)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROZEN_IDS: &str = include_str!("../data/exercise-ids.txt");

    #[test]
    fn bundled_library_loads_and_validates() {
        let library = library().expect("bundled library");
        assert!(library.exercises().len() >= 150);
        assert!(
            library
                .exercises()
                .iter()
                .all(|exercise| exercise.replaced_by.is_none()
                    && !exercise.primary_muscles.is_empty()
                    && exercise.equipment.is_some())
        );
    }

    #[test]
    fn shipped_ids_are_never_removed_and_new_ids_are_recorded() {
        let library = library().expect("bundled library");
        let frozen: Vec<&str> = FROZEN_IDS.lines().collect();
        for id in &frozen {
            assert!(
                library.contains(id),
                "{id} shipped and must stay resolvable; retire it with replaced_by instead"
            );
        }
        let frozen: HashSet<&str> = frozen.into_iter().collect();
        for exercise in library.exercises() {
            assert!(
                frozen.contains(exercise.id.as_str()),
                "{} must be appended to data/exercise-ids.txt",
                exercise.id
            );
        }
    }

    fn entry(id: &str, name: &str, aliases: &[&str], replaced_by: Option<&str>) -> String {
        format!(
            r#"{{"id":"{id}","name":"{name}","aliases":{aliases:?},"measure":"weight_reps","equipment":"barbell","primary_muscles":["chest"],"secondary_muscles":[]{}}}"#,
            replaced_by.map_or(String::new(), |id| format!(r#","replaced_by":"{id}""#))
        )
    }

    fn file(version: u32, entries: &[String]) -> String {
        format!(
            r#"{{"version":{version},"exercises":[{}]}}"#,
            entries.join(",")
        )
    }

    #[test]
    fn invalid_library_files_are_rejected() {
        let press = entry("rook:press", "Press", &["Strict press"], None);
        assert!(parse_library(&file(1, std::slice::from_ref(&press))).is_ok());
        let retired = entry("rook:old-press", "Old press", &[], Some("rook:press"));
        assert!(parse_library(&file(1, &[press.clone(), retired])).is_ok());
        for invalid in [
            file(2, std::slice::from_ref(&press)),
            file(1, &[entry("rook:Press", "Press", &[], None)]),
            file(1, &[entry("rook:press-", "Press", &[], None)]),
            file(1, &[entry("press", "Press", &[], None)]),
            file(1, &[press.clone(), entry("rook:press", "Other", &[], None)]),
            file(
                1,
                &[
                    press.clone(),
                    entry("rook:other", "  strict PRESS", &[], None),
                ],
            ),
            file(1, &[entry("rook:gone", "Gone", &[], Some("rook:missing"))]),
            file(
                1,
                &[
                    entry("rook:a", "A", &[], Some("rook:b")),
                    entry("rook:b", "B", &[], Some("rook:a")),
                ],
            ),
            r#"{"version":1,"exercises":[],"extra":true}"#.into(),
        ] {
            assert!(parse_library(&invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn search_matches_names_and_aliases_and_filters() {
        let mut user = Exercise::user("Synthetic pull-up").expect("exercise");
        user.primary_muscles = vec![Muscle::Lats];
        let mut archived = Exercise::user("Pull-up archived").expect("exercise");
        archived.archived = true;
        let catalog = catalog(&[user.clone(), archived]).expect("catalog");
        let ids = |query: &str, muscle, equipment| -> Vec<String> {
            search_exercises(&catalog, query, muscle, equipment)
                .expect("search")
                .into_iter()
                .map(|exercise| exercise.id.clone())
                .collect()
        };

        let pull = ids("pull up", None, None);
        assert_eq!(pull[0], "rook:pull-up", "name prefix ranks first");
        assert!(pull.contains(&user.id));
        assert!(pull.iter().all(|id| !id.contains("archived")));
        assert_eq!(
            ids("OHP", None, None),
            ["rook:overhead-press"],
            "aliases match"
        );
        assert!(ids("db  BENCH", None, None).contains(&"rook:dumbbell-bench-press".to_owned()));
        assert!(ids("no such movement", None, None).is_empty());

        let lats = ids("", Some(Muscle::Lats), None);
        assert!(lats.contains(&user.id) && lats.contains(&"rook:lat-pulldown".to_owned()));
        assert!(!lats.contains(&"rook:barbell-bench-press".to_owned()));
        let cable_lats = ids("", Some(Muscle::Lats), Some(Equipment::Cable));
        assert!(cable_lats.contains(&"rook:lat-pulldown".to_owned()));
        assert!(
            !cable_lats.contains(&user.id),
            "no equipment never matches a filter"
        );
        assert!(
            catalog
                .iter()
                .filter(|exercise| cable_lats.contains(&exercise.id))
                .all(|exercise| exercise.equipment == Some(Equipment::Cable)
                    && exercise.primary_muscles.contains(&Muscle::Lats))
        );
        assert_eq!(
            ids("", None, None).len(),
            catalog.iter().filter(|exercise| !exercise.archived).count()
        );
        assert!(ids(&"x".repeat(10_000), None, None).is_empty());
    }

    #[test]
    fn exercise_references_accept_uuids_and_known_library_ids_only() {
        assert!(validate_exercise_id("rook:barbell-bench-press").is_ok());
        assert!(validate_exercise_id(&crate::new_id()).is_ok());
        assert!(validate_exercise_id("rook:not-in-library").is_err());
        assert!(validate_exercise_id("barbell-bench-press").is_err());
    }

    /// SC-006 (spec 012): Strong names seen in public sources, kept apart from the library's
    /// own aliases, match automatically.
    #[test]
    fn sourced_strong_names_match_library_movements() {
        let library = library().expect("library");
        let names: Vec<&str> = include_str!("../tests/fixtures/strong/names.txt")
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| line.split('\t').next().unwrap_or(line))
            .collect();
        assert!(!names.is_empty());
        let matched = names
            .iter()
            .filter(|name| {
                library
                    .find_import_name(&crate::import::import_name(name))
                    .is_some()
            })
            .count();
        assert!(
            matched * 10 >= names.len() * 9,
            "{matched} of {} sourced Strong names match",
            names.len()
        );
    }

    /// SC-006 (spec 014): at least 90% of Hevy's sourced names for library movements match,
    /// each to the movement it names (research R10).
    #[test]
    fn sourced_hevy_names_match_library_movements() {
        let library = library().expect("library");
        let rows: Vec<(&str, &str)> = include_str!("../tests/fixtures/hevy/names.txt")
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let name = fields.next()?;
                let target = fields.nth(1)?;
                Some((name, target))
            })
            .collect();
        assert!(rows.len() >= 100, "the fixture has {} names", rows.len());
        let mut misses = Vec::new();
        for (name, target) in &rows {
            let wanted = library
                .exercises()
                .iter()
                .find(|entry| entry.name == *target)
                .unwrap_or_else(|| panic!("{target} is a library movement"));
            let found = library.find_import_name(&crate::import::import_name(name));
            if found.map(|found| found.id.as_str()) != Some(wanted.id.as_str()) {
                misses.push(*name);
            }
        }
        let matched = rows.len() - misses.len();
        assert!(
            matched * 10 >= rows.len() * 9,
            "{matched} of {} sourced Hevy names match; misses: {misses:?}",
            rows.len()
        );
    }

    /// Every name and alias finds its own entry for imports, so no entry hides another, and
    /// no alias names an assisted movement before a real export confirms its loads (R7).
    #[test]
    fn import_names_find_their_own_entry_and_skip_assisted_names() {
        let library = library().expect("library");
        for entry in library.exercises() {
            for term in std::iter::once(&entry.name).chain(&entry.aliases) {
                let found = library
                    .find_import_name(&crate::import::import_name(term))
                    .map(|found| found.id.as_str());
                assert_eq!(found, Some(entry.id.as_str()), "{term}");
                assert!(!term.to_lowercase().contains("(assisted)"), "{term}");
            }
        }
        for name in [
            "Bench Press (Barbell)",
            "Squat (Barbell)",
            "Pull Up",
            "Lat Pulldown (Cable)",
        ] {
            assert!(
                library
                    .find_import_name(&crate::import::import_name(name))
                    .is_some(),
                "{name}"
            );
        }
    }
}
