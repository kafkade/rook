//! Importing a Strong CSV (specs/012-strong-csv-import) or a Hevy CSV
//! (specs/014-hevy-csv-import). Formats, limits and rules follow `research.md` in those specs
//! and are documented for readers in `docs/csv-import.md`. The file is untrusted: every limit is checked while reading, and
//! nothing here panics on any input.

use std::collections::{HashMap, HashSet};

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::export::{CsvUnit, ZoneSpan, instant_for_local, validate_zone};
use crate::{
    Archive, DEFAULT_REST_SECONDS, DistanceUnit, Effort, Exercise, ImportBatch, ImportSource,
    ImportedWorkout, KG_PER_POUND, Library, LibraryExercise, MAX_EXERCISE_NOTE_CHARS,
    MAX_EXERCISES, MAX_SET_NOTE_CHARS, MAX_SETS, MAX_WORKOUT_NOTE_CHARS, MeasureType, SetKind,
    WeightUnit, Workout, WorkoutExercise, WorkoutSet, library, new_id, normalized_name,
};

/// Largest file rook reads; the app refuses bigger files before reading them (research R2).
pub const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
/// Most data rows in one file.
pub const MAX_ROWS: usize = 250_000;
/// Most values in one row.
pub const MAX_COLUMNS: usize = 32;
/// Longest single value, in bytes.
pub const MAX_FIELD_BYTES: usize = 4_096;
/// Problems listed by line; the rest are counted.
pub const MAX_LISTED_ISSUES: usize = 500;
/// Heaviest load accepted, in kilograms.
pub const MAX_IMPORT_WEIGHT_KG: f64 = 2_000.0;
/// Longest workout accepted (spec edge case "Durations").
pub const MAX_WORKOUT_SECONDS: u32 = 86_400;
/// The title of a workout whose name is empty in the file.
pub const DEFAULT_WORKOUT_NAME: &str = "Strong workout";
/// A Hevy workout with no title gets this name (spec 014, research R5).
pub const HEVY_DEFAULT_WORKOUT_NAME: &str = "Hevy workout";

/// What the lifter chose for one Strong exercise name (data-model.md "Import choices").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetChoice {
    Automatic,
    Existing(String),
    Create,
}

/// A choice for every row with this name, matched ignoring case, spacing and hyphens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportTarget {
    pub name: String,
    pub choice: TargetChoice,
}

/// The lifter's choices: the units for a file that doesn't state them, and exercise targets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportChoices {
    pub unit: Option<CsvUnit>,
    pub targets: Vec<ImportTarget>,
}

/// Which units the file states (research R1). `Unstated` needs the lifter's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileUnits {
    Unstated,
    /// Stated in the header: kilograms or pounds, metres or another distance unit.
    Stated {
        weight: Option<WeightUnit>,
        distance: Option<DistanceUnit>,
    },
    /// A unit on each row that has a weight or distance.
    PerRow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    /// The row or workout isn't imported.
    Rejected,
    /// A repeat of an earlier row; imported once.
    Repeat,
    /// Imported, with something changed or left out.
    Warning,
}

/// A problem with the file, by physical line. Reasons never quote the file's contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportIssue {
    pub line: u32,
    pub kind: IssueKind,
    pub reason: String,
}

/// One distinct exercise name in the file and what it becomes.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportMatch {
    /// The name as first written in the file.
    pub name: String,
    pub rows: u32,
    /// The existing exercise; `None` when the import creates one.
    pub exercise_id: Option<String>,
    pub exercise_name: String,
    pub measure: MeasureType,
    pub created: bool,
    /// Whether every row fits the exercise's measure (data-model.md fit table).
    pub fits: bool,
}

/// A file workout named by its date as written and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedWorkoutRef {
    pub date_text: String,
    pub name: String,
}

/// What an import would add, computed without writing (data-model.md "Import preview").
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPreview {
    /// The app the file came from, recognized by its header (spec 014, research R8).
    pub source: ImportSource,
    pub layout_name: String,
    pub units: FileUnits,
    pub new_workouts: u32,
    pub new_sets: u32,
    pub already_imported: u32,
    pub changed: u32,
    pub rejected_workouts: u32,
    pub skipped_rows: u32,
    pub first_ms: Option<i64>,
    pub last_ms: Option<i64>,
    pub matches: Vec<ImportMatch>,
    pub changed_workouts: Vec<ImportedWorkoutRef>,
    /// Workouts skipped because the other app's import already holds them (spec 014, D2).
    pub other_source: u32,
    pub other_source_workouts: Vec<ImportedWorkoutRef>,
    pub issues: Vec<ImportIssue>,
    pub issue_total: u32,
    pub unknown_columns: Vec<String>,
    /// Digest of the planned records and the library records they depend on (research R10).
    pub fingerprint: String,
}

/// What a confirmed import added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSummary {
    pub batch_id: String,
    pub workouts: u32,
    pub sets: u32,
    pub exercises_created: u32,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ImportError {
    /// The file can't be imported at all; nothing was read into rook.
    #[error("{0}")]
    Refused(&'static str),
    /// Every workout in the file is already imported, changed since, or rejected.
    #[error("There's nothing new to import in this file.")]
    NothingToImport,
    /// The library changed since the preview (research R10).
    #[error("Your library changed since the preview. Review the import again.")]
    Changed,
    /// The choices can't be applied, or the import breaks a rule.
    #[error("{0}")]
    Invalid(String),
}

/// Everything an import would write, built without writing (research R10).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPlan {
    pub preview: ImportPreview,
    /// `None` when no workout is new.
    pub batch: Option<ImportBatch>,
    /// User exercises the import creates, each marked with the batch.
    pub exercises: Vec<Exercise>,
    /// New finished workouts, each marked with the batch.
    pub workouts: Vec<Workout>,
    units_needed: bool,
}

impl ImportPlan {
    /// Checks a plan rebuilt inside the write transaction against the preview the lifter
    /// confirmed, and what it would add.
    pub fn commit(
        &self,
        choices: &ImportChoices,
        fingerprint: &str,
    ) -> Result<ImportSummary, ImportError> {
        if self.preview.fingerprint != fingerprint {
            return Err(ImportError::Changed);
        }
        if self.units_needed && choices.unit.is_none() {
            return Err(ImportError::Invalid(
                "Choose the units this file uses before importing.".into(),
            ));
        }
        if self.preview.matches.iter().any(|found| !found.fits) {
            return Err(ImportError::Invalid(
                "Choose an exercise that fits each name's values before importing.".into(),
            ));
        }
        let Some(batch) = &self.batch else {
            return Err(ImportError::NothingToImport);
        };
        Ok(ImportSummary {
            batch_id: batch.id.clone(),
            workouts: self.preview.new_workouts,
            sets: self.preview.new_sets,
            exercises_created: count(self.exercises.len()),
        })
    }
}

/// Reads a Strong or Hevy CSV and plans its import onto `archive`, writing nothing. `zone` converts
/// the file's local times (research R4); `now_ms` stamps the batch and refuses future workouts.
pub fn plan_import(
    file: &[u8],
    choices: &ImportChoices,
    archive: &Archive,
    zone: &[ZoneSpan],
    now_ms: i64,
) -> Result<ImportPlan, ImportError> {
    validate_zone(zone).map_err(|error| ImportError::Invalid(error.to_string()))?;
    let text = decode(file)?;
    let (delimiter, layout) = detect(text)?;
    let source = layout.source();
    let records = read_records(text, delimiter)?;
    let mut issues = Issues::default();
    let mut skipped_rows = 0u32;
    let mut rows = Vec::new();
    for read in records.into_iter().skip(1) {
        match read {
            Read::Bad { line, reason } => issues.reject(line, reason),
            Read::Record(record) => match layout.row(&record, delimiter == ';', &mut issues) {
                RowOutcome::Row(row) => rows.push(*row),
                RowOutcome::Skip => skipped_rows += 1,
                RowOutcome::Reject(reason) => issues.reject(record.line, reason),
            },
        }
    }
    if rows.is_empty() && skipped_rows == 0 && issues.list.is_empty() {
        return Err(ImportError::Refused("The file has no sets to import."));
    }
    let units = layout.file_units();
    let fallback = match archive.settings.unit {
        WeightUnit::Kg => CsvUnit::Kilograms,
        WeightUnit::Lb => CsvUnit::Pounds,
    };
    let chosen = choices.unit.unwrap_or(fallback);
    let resolve = Resolve {
        weight: layout.weight_unit().unwrap_or(match chosen {
            CsvUnit::Kilograms => WeightUnit::Kg,
            CsvUnit::Pounds => WeightUnit::Lb,
        }),
        distance: layout.distance_unit().unwrap_or(match chosen {
            CsvUnit::Kilograms => DistanceUnit::Km,
            CsvUnit::Pounds => DistanceUnit::Mi,
        }),
    };

    let imported: HashMap<&str, &str> = archive
        .imports
        .iter()
        .filter(|batch| batch.source == source)
        .flat_map(|batch| &batch.workouts)
        .map(|workout| (workout.key.as_str(), workout.digest.as_str()))
        .collect();
    // Workouts the other app's imports hold, by start minute and name (spec 014, D2, R7).
    let elsewhere: HashSet<(&str, &str)> = archive
        .imports
        .iter()
        .filter(|batch| batch.source != source)
        .flat_map(|batch| &batch.workouts)
        .filter_map(|workout| minute_key(&workout.key))
        .collect();
    let mut other_source_workouts = Vec::new();
    let mut already_imported = 0u32;
    let mut changed_workouts = Vec::new();
    let mut rejected_workouts = 0u32;
    let mut candidates = Vec::new();
    for mut group in group_workouts(rows, source, &mut issues) {
        drop_repeats(&mut group, &mut issues);
        let first_line = group.blocks[0].rows[0].line;
        let digest = digest(&group, &resolve);
        match imported.get(group.key.as_str()) {
            Some(stored) if *stored == digest => {
                already_imported += 1;
                continue;
            }
            Some(_) => {
                changed_workouts.push(ImportedWorkoutRef {
                    date_text: group.date_text.clone(),
                    name: group.name.clone(),
                });
                continue;
            }
            None => {}
        }
        if minute_key(&group.key).is_some_and(|key| elsewhere.contains(&key)) {
            other_source_workouts.push(ImportedWorkoutRef {
                date_text: group.date_text.clone(),
                name: group.name.clone(),
            });
            continue;
        }
        let duration = match group.duration(&mut issues) {
            Some(seconds) if seconds > MAX_WORKOUT_SECONDS => {
                issues.reject(first_line, "The workout is longer than 24 hours.");
                rejected_workouts += 1;
                continue;
            }
            Some(seconds) => seconds.max(60),
            None => 60,
        };
        let started_ms = instant_for_local(group.local_seconds, zone);
        if started_ms <= 0 {
            issues.reject(first_line, "The workout starts before 1970.");
            rejected_workouts += 1;
            continue;
        }
        if started_ms > now_ms {
            issues.reject(first_line, "The workout starts in the future.");
            rejected_workouts += 1;
            continue;
        }
        if group.blocks.len() > MAX_EXERCISES
            || group
                .blocks
                .iter()
                .any(|block| block.rows.len() > MAX_SETS as usize)
        {
            issues.reject(
                first_line,
                "The workout has more than 50 exercises or 100 sets of one exercise.",
            );
            rejected_workouts += 1;
            continue;
        }
        candidates.push(Candidate {
            group,
            digest,
            started_ms,
            duration,
        });
    }

    let batch_id = new_id();
    let mut matcher = Matcher::new(archive, choices, &batch_id)?;
    for candidate in &candidates {
        for block in &candidate.group.blocks {
            matcher.note(&block.name, &block.rows);
        }
    }
    let matches = matcher.resolve()?;

    let mut workouts = Vec::new();
    let mut keys = Vec::new();
    let mut new_sets = 0u32;
    for candidate in candidates {
        match build_workout(
            &candidate,
            &matcher,
            &resolve,
            archive,
            &batch_id,
            source,
            &mut issues,
        ) {
            Built::Workout(workout) => {
                new_sets += workout.completed_sets();
                keys.push(ImportedWorkout {
                    key: candidate.group.key.clone(),
                    digest: candidate.digest.clone(),
                });
                workouts.push(*workout);
            }
            Built::Rejected => rejected_workouts += 1,
            Built::Pending => {}
        }
    }
    let used: HashSet<&str> = workouts
        .iter()
        .flat_map(|workout| &workout.exercises)
        .map(|row| row.exercise_id.as_str())
        .collect();
    let exercises: Vec<Exercise> = matcher
        .created()
        .into_iter()
        .filter(|exercise| used.contains(exercise.id.as_str()))
        .collect();
    let batch = (!workouts.is_empty()).then(|| ImportBatch {
        id: batch_id.clone(),
        source,
        imported_ms: now_ms,
        workouts: keys,
    });

    let issue_total = count(issues.list.len());
    let mut listed = issues.list;
    listed.sort_by_key(|issue| issue.line);
    listed.truncate(MAX_LISTED_ISSUES);
    let mut preview = ImportPreview {
        source,
        layout_name: layout.layout_name().into(),
        units,
        new_workouts: count(workouts.len()),
        new_sets,
        already_imported,
        changed: count(changed_workouts.len()),
        rejected_workouts,
        skipped_rows,
        first_ms: workouts.iter().map(|workout| workout.started_ms).min(),
        last_ms: workouts.iter().map(|workout| workout.started_ms).max(),
        matches,
        changed_workouts,
        other_source: count(other_source_workouts.len()),
        other_source_workouts,
        issues: listed,
        issue_total,
        unknown_columns: layout.unknown().to_vec(),
        fingerprint: String::new(),
    };
    preview.fingerprint = fingerprint(&preview, &workouts, &exercises, archive, choices);
    Ok(ImportPlan {
        preview,
        batch,
        exercises,
        workouts,
        units_needed: units == FileUnits::Unstated,
    })
}

/// A workout key's start to the minute and its name: Strong writes seconds and Hevy doesn't, so
/// the same session from both apps meets here (spec 014, research R7).
fn minute_key(key: &str) -> Option<(&str, &str)> {
    let (start, name) = key.split_once('\u{1f}')?;
    Some((start.get(..16)?, name))
}

/// One import as the list of imports shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportBatchSummary {
    pub id: String,
    pub source: ImportSource,
    pub imported_ms: i64,
    /// Workouts the import added, including any deleted since.
    pub workouts: u32,
    /// Exercises it created that still carry its mark.
    pub exercises: u32,
}

/// Every import, newest first.
pub fn batch_summaries(archive: &Archive) -> Vec<ImportBatchSummary> {
    let mut batches: Vec<ImportBatchSummary> = archive
        .imports
        .iter()
        .map(|batch| ImportBatchSummary {
            id: batch.id.clone(),
            source: batch.source,
            imported_ms: batch.imported_ms,
            workouts: count(batch.workouts.len()),
            exercises: count(
                archive
                    .exercises
                    .iter()
                    .filter(|exercise| exercise.import_batch.as_deref() == Some(batch.id.as_str()))
                    .count(),
            ),
        })
        .collect();
    batches
        .sort_by(|left, right| (right.imported_ms, &right.id).cmp(&(left.imported_ms, &left.id)));
    batches
}

/// What removing an import deletes and keeps (research R11, D2 = A).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchRemoval {
    /// Every workout the import added that still exists, edited or not.
    pub workouts: Vec<String>,
    pub edited: u32,
    /// Exercises it created that nothing outside the import uses.
    pub remove_exercises: Vec<String>,
    /// Exercises it created that a routine, another workout, or a setting uses; they lose
    /// the import's mark and become the lifter's.
    pub keep_exercises: Vec<String>,
}

pub fn plan_batch_removal(archive: &Archive, batch_id: &str) -> Result<BatchRemoval, ImportError> {
    if !archive.imports.iter().any(|batch| batch.id == batch_id) {
        return Err(ImportError::Invalid("This import no longer exists.".into()));
    }
    let in_batch = |workout: &&Workout| workout.import_batch.as_deref() == Some(batch_id);
    let workouts: Vec<&Workout> = archive.workouts.iter().filter(in_batch).collect();
    let mut used: HashSet<&str> = archive
        .routines
        .iter()
        .flat_map(|routine| &routine.exercises)
        .map(|plan| plan.exercise_id.as_str())
        .collect();
    used.extend(
        archive
            .workouts
            .iter()
            .filter(|workout| !in_batch(workout))
            .flat_map(|workout| &workout.exercises)
            .map(|row| row.exercise_id.as_str()),
    );
    used.extend(archive.settings.rest_defaults.keys().map(String::as_str));
    used.extend(
        archive
            .settings
            .plates
            .bar_choices
            .keys()
            .map(String::as_str),
    );
    let (keep, remove): (Vec<&Exercise>, Vec<&Exercise>) = archive
        .exercises
        .iter()
        .filter(|exercise| exercise.import_batch.as_deref() == Some(batch_id))
        .partition(|exercise| used.contains(exercise.id.as_str()));
    Ok(BatchRemoval {
        workouts: workouts.iter().map(|workout| workout.id.clone()).collect(),
        edited: count(
            workouts
                .iter()
                .filter(|workout| workout.edited_ms.is_some())
                .count(),
        ),
        remove_exercises: remove.iter().map(|exercise| exercise.id.clone()).collect(),
        keep_exercises: keep.iter().map(|exercise| exercise.id.clone()).collect(),
    })
}

impl BatchRemoval {
    /// The archive without the import (validated by the caller).
    pub fn apply(&self, archive: &mut Archive, batch_id: &str) {
        archive
            .workouts
            .retain(|workout| !self.workouts.contains(&workout.id));
        archive
            .exercises
            .retain(|exercise| !self.remove_exercises.contains(&exercise.id));
        for exercise in &mut archive.exercises {
            if self.keep_exercises.contains(&exercise.id) {
                exercise.import_batch = None;
            }
        }
        archive.imports.retain(|batch| batch.id != batch_id);
    }
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

#[derive(Default)]
struct Issues {
    list: Vec<ImportIssue>,
}

impl Issues {
    fn push(&mut self, line: u32, kind: IssueKind, reason: &str) {
        self.list.push(ImportIssue {
            line,
            kind,
            reason: reason.to_owned(),
        });
    }

    fn reject(&mut self, line: u32, reason: &str) {
        self.push(line, IssueKind::Rejected, reason);
    }

    fn warn(&mut self, line: u32, reason: &str) {
        self.push(line, IssueKind::Warning, reason);
    }
}

// Reading (research R2).

fn decode(file: &[u8]) -> Result<&str, ImportError> {
    if file.len() > MAX_FILE_BYTES {
        return Err(ImportError::Refused("The file is larger than 32 MB."));
    }
    let file = file.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(file);
    let text = std::str::from_utf8(file)
        .map_err(|_| ImportError::Refused("The file isn't UTF-8 text."))?;
    if text.trim().is_empty() {
        return Err(ImportError::Refused("The file is empty."));
    }
    Ok(text)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) line: u32,
    pub(crate) fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Read {
    Record(Record),
    Bad { line: u32, reason: &'static str },
}

const UNCLOSED_QUOTE: &str = "A quoted value never ends.";

/// RFC 4180 records with their first physical line. Records past a fault are kept apart, so one
/// bad row never fails the file; an unclosed quote swallows the rest, as an editor shows it.
pub(crate) fn read_records(text: &str, delimiter: char) -> Result<Vec<Read>, ImportError> {
    let mut records = Vec::new();
    let mut chars = text.chars().peekable();
    let mut line: u32 = 1;
    while chars.peek().is_some() {
        let start = line;
        let mut fields: Vec<String> = Vec::new();
        let mut field = String::new();
        let mut bad: Option<&'static str> = None;
        let mut in_quotes = false;
        let mut quote_line = line;
        let mut at_start = true;
        let mut after_quote = false;
        let mut quoted_any = false;
        let push = |field: &mut String, bad: &mut Option<&'static str>, c: char| {
            if field.len() + c.len_utf8() > MAX_FIELD_BYTES {
                bad.get_or_insert("A value is longer than 4,096 bytes.");
            } else {
                field.push(c);
            }
        };
        loop {
            let Some(c) = chars.next() else {
                if in_quotes {
                    bad = Some(UNCLOSED_QUOTE);
                }
                break;
            };
            if in_quotes {
                match c {
                    '"' if chars.peek() == Some(&'"') => {
                        chars.next();
                        push(&mut field, &mut bad, '"');
                    }
                    '"' => {
                        in_quotes = false;
                        after_quote = true;
                    }
                    '\r' => {
                        if chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                        push(&mut field, &mut bad, '\n');
                        line = line.saturating_add(1);
                    }
                    '\n' => {
                        push(&mut field, &mut bad, '\n');
                        line = line.saturating_add(1);
                    }
                    _ => push(&mut field, &mut bad, c),
                }
                continue;
            }
            if c == delimiter {
                if fields.len() < MAX_COLUMNS {
                    fields.push(std::mem::take(&mut field));
                } else {
                    field.clear();
                    bad.get_or_insert("The row has more than 32 values.");
                }
                at_start = true;
                after_quote = false;
                continue;
            }
            if c == '\n' || c == '\r' {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                line = line.saturating_add(1);
                break;
            }
            if after_quote {
                bad.get_or_insert("A value has text after its closing quote.");
                continue;
            }
            if c == '"' {
                if at_start {
                    in_quotes = true;
                    quoted_any = true;
                    quote_line = line;
                    at_start = false;
                } else {
                    bad.get_or_insert("A quote appears inside an unquoted value.");
                }
                continue;
            }
            at_start = false;
            push(&mut field, &mut bad, c);
        }
        if fields.len() < MAX_COLUMNS {
            fields.push(field);
        } else {
            bad.get_or_insert("The row has more than 32 values.");
        }
        match bad {
            Some(UNCLOSED_QUOTE) => records.push(Read::Bad {
                line: quote_line,
                reason: UNCLOSED_QUOTE,
            }),
            Some(reason) => records.push(Read::Bad {
                line: start,
                reason,
            }),
            None if fields.len() == 1 && fields[0].trim().is_empty() && !quoted_any => {}
            None => records.push(Read::Record(Record {
                line: start,
                fields,
            })),
        }
        if records.len() > MAX_ROWS + 1 {
            return Err(ImportError::Refused("The file has more than 250,000 rows."));
        }
    }
    Ok(records)
}

/// The delimiter and layout of the first record: a Strong header with `,` then `;` (spec 012,
/// research R1), else Hevy's with `,` (spec 014, research R1, R8).
fn detect(text: &str) -> Result<(char, Layout), ImportError> {
    let first_line = text.lines().next().unwrap_or("");
    for delimiter in [',', ';'] {
        if let Ok(records) = read_records(first_line, delimiter)
            && let Some(Read::Record(record)) = records.first()
        {
            if let Some(header) = Header::parse(&record.fields) {
                return Ok((delimiter, Layout::Strong(header)));
            }
            if delimiter == ','
                && let Some(header) = HevyHeader::parse(&record.fields)
            {
                return Ok((delimiter, Layout::Hevy(header)));
            }
        }
    }
    Err(ImportError::Refused(
        "This isn't a Strong or Hevy export: its first line isn't a header rook recognizes.",
    ))
}

/// The file's app and header.
enum Layout {
    Strong(Header),
    Hevy(HevyHeader),
}

impl Layout {
    fn source(&self) -> ImportSource {
        match self {
            Self::Strong(_) => ImportSource::Strong,
            Self::Hevy(_) => ImportSource::Hevy,
        }
    }

    fn row(&self, record: &Record, decimal_comma: bool, issues: &mut Issues) -> RowOutcome {
        match self {
            Self::Strong(header) => header.row(record, decimal_comma, issues),
            Self::Hevy(header) => header.row(record, issues),
        }
    }

    fn file_units(&self) -> FileUnits {
        match self {
            Self::Strong(header) => header.file_units(),
            Self::Hevy(header) => FileUnits::Stated {
                weight: header.weight_unit,
                distance: header.distance_unit,
            },
        }
    }

    fn weight_unit(&self) -> Option<WeightUnit> {
        match self {
            Self::Strong(header) => header.weight_unit,
            Self::Hevy(header) => header.weight_unit,
        }
    }

    fn distance_unit(&self) -> Option<DistanceUnit> {
        match self {
            Self::Strong(header) => header.distance_unit,
            Self::Hevy(header) => header.distance_unit,
        }
    }

    fn layout_name(&self) -> &'static str {
        match self {
            Self::Strong(header) => header.layout_name(),
            Self::Hevy(_) => "Hevy",
        }
    }

    fn unknown(&self) -> &[String] {
        match self {
            Self::Strong(header) => &header.unknown,
            Self::Hevy(header) => &header.unknown,
        }
    }
}

// Hevy's header and rows (spec 014, research R1–R5).

#[derive(Debug, Default)]
struct HevyHeader {
    width: usize,
    title: usize,
    start: usize,
    end: usize,
    exercise: usize,
    set_type: usize,
    description: Option<usize>,
    superset: Option<usize>,
    exercise_notes: Option<usize>,
    set_index: Option<usize>,
    weight: Option<usize>,
    weight_unit: Option<WeightUnit>,
    reps: Option<usize>,
    distance: Option<usize>,
    distance_unit: Option<DistanceUnit>,
    duration: Option<usize>,
    rpe: Option<usize>,
    unknown: Vec<String>,
}

const END_UNREADABLE: &str =
    "The end time is missing or not after the start; the workout gets one minute.";

impl HevyHeader {
    /// Hevy's required columns in any order and case, with at least one value column. A
    /// repeated column, such as a second weight, is listed with the unknown ones.
    fn parse(fields: &[String]) -> Option<Self> {
        let mut header = HevyHeader {
            width: fields.len(),
            ..HevyHeader::default()
        };
        let (mut title, mut start, mut end, mut exercise, mut set_type) =
            (None, None, None, None, None);
        for (index, raw) in fields.iter().enumerate() {
            let name = normalized_name(raw);
            let slot = |slot: &mut Option<usize>| {
                let free = slot.is_none();
                if free {
                    *slot = Some(index);
                }
                free
            };
            let taken = match name.as_str() {
                "title" => slot(&mut title),
                "start_time" => slot(&mut start),
                "end_time" => slot(&mut end),
                "description" => slot(&mut header.description),
                "exercise_title" => slot(&mut exercise),
                "superset_id" => slot(&mut header.superset),
                "exercise_notes" => slot(&mut header.exercise_notes),
                "set_index" => slot(&mut header.set_index),
                "set_type" => slot(&mut set_type),
                "weight_kg" | "weight_lbs" => {
                    let free = slot(&mut header.weight);
                    if free {
                        header.weight_unit = Some(if name == "weight_kg" {
                            WeightUnit::Kg
                        } else {
                            WeightUnit::Lb
                        });
                    }
                    free
                }
                "reps" => slot(&mut header.reps),
                "distance_km" | "distance_miles" => {
                    let free = slot(&mut header.distance);
                    if free {
                        header.distance_unit = Some(if name == "distance_km" {
                            DistanceUnit::Km
                        } else {
                            DistanceUnit::Mi
                        });
                    }
                    free
                }
                "duration_seconds" => slot(&mut header.duration),
                "rpe" => slot(&mut header.rpe),
                _ => false,
            };
            if !taken {
                header.unknown.push(raw.trim().chars().take(60).collect());
            }
        }
        header.title = title?;
        header.start = start?;
        header.end = end?;
        header.exercise = exercise?;
        header.set_type = set_type?;
        let values = [header.weight, header.reps, header.distance, header.duration];
        values.iter().any(Option::is_some).then_some(header)
    }

    fn row(&self, record: &Record, issues: &mut Issues) -> RowOutcome {
        let fields = &record.fields;
        if fields.len() < self.width {
            return RowOutcome::Reject("The row has fewer values than the header.");
        }
        if fields.len() > self.width {
            return RowOutcome::Reject("The row has more values than the header.");
        }
        let get = |index: Option<usize>| index.map_or("", |index| fields[index].trim());
        let Some((date_text, local_seconds)) = parse_hevy_time(get(Some(self.start))) else {
            return RowOutcome::Reject("The start time isn't in a recognized form.");
        };
        let duration = match parse_hevy_time(get(Some(self.end))) {
            Some((_, end)) if end > local_seconds => {
                Ok(u32::try_from(end - local_seconds).unwrap_or(u32::MAX))
            }
            _ => Err(END_UNREADABLE),
        };
        let exercise = match exercise_name(get(Some(self.exercise))) {
            Ok(exercise) => exercise,
            Err(reason) => return RowOutcome::Reject(reason),
        };
        let values = match read_values(
            get(self.weight),
            get(self.reps),
            get(self.distance),
            get(self.duration),
            false,
        ) {
            Ok(values) => values,
            Err(reason) => return RowOutcome::Reject(reason),
        };
        if values.weight.abs() > MAX_IMPORT_WEIGHT_KG / KG_PER_POUND {
            return RowOutcome::Reject("The weight is over 2,000 kg.");
        }
        if values.is_empty() {
            return RowOutcome::Skip;
        }
        let kind = match get(Some(self.set_type)).to_ascii_lowercase().as_str() {
            "warmup" => SetKind::Warmup,
            "dropset" => SetKind::Drop,
            "failure" => SetKind::Failure,
            "normal" | "" => SetKind::Working,
            _ => {
                issues.warn(
                    record.line,
                    "An unknown set type was imported as a working set.",
                );
                SetKind::Working
            }
        };
        // Hevy numbers sets from 0 within each exercise (research R5).
        let number = get(self.set_index)
            .parse::<u32>()
            .ok()
            .and_then(|index| index.checked_add(1));
        RowOutcome::Row(Box::new(Row {
            line: record.line,
            date_text,
            local_seconds,
            workout_name: unguard(get(Some(self.title))).to_owned(),
            duration: Some(duration),
            exercise: exercise.to_owned(),
            kind,
            number,
            weight: values.weight,
            weight_unit: self.weight_unit,
            reps: values.reps as u32,
            distance: values.distance,
            distance_unit: self.distance_unit,
            seconds: values.seconds.round() as u32,
            note: None,
            workout_note: text_value(get(self.description)),
            rpe: read_rpe(get(self.rpe), false, record.line, issues),
            exercise_note: text_value(get(self.exercise_notes)),
            superset: text_value(get(self.superset)),
        }))
    }
}

/// An exercise name as written, or why it can't be one.
fn exercise_name(text: &str) -> Result<&str, &'static str> {
    let exercise = unguard(text);
    if exercise.is_empty() {
        return Err("The row has no exercise name.");
    }
    if exercise.chars().count() > 120 {
        return Err("The exercise name is longer than 120 characters.");
    }
    Ok(exercise)
}

/// A row's weight, reps, distance and time, in the file's units.
struct Values {
    weight: f64,
    reps: f64,
    distance: f64,
    seconds: f64,
}

impl Values {
    fn is_empty(&self) -> bool {
        self.weight == 0.0 && self.reps == 0.0 && self.distance == 0.0 && self.seconds == 0.0
    }
}

fn read_values(
    weight: &str,
    reps: &str,
    distance: &str,
    seconds: &str,
    decimal_comma: bool,
) -> Result<Values, &'static str> {
    let number = |text: &str| parse_number(text, decimal_comma);
    let weight = number(weight).map_err(|()| "A weight isn't a readable number.")?;
    let reps = number(reps).map_err(|()| "The reps aren't a readable number.")?;
    let distance = number(distance).map_err(|()| "A distance isn't a readable number.")?;
    let seconds = number(seconds).map_err(|()| "A time isn't a readable number.")?;
    if reps < 0.0 || distance < 0.0 || seconds < 0.0 {
        return Err("Reps, distances and times can't be negative.");
    }
    if reps.fract() != 0.0 || reps > 100_000.0 {
        return Err("The reps aren't a whole number in range.");
    }
    if seconds > f64::from(MAX_WORKOUT_SECONDS) {
        return Err("A time is longer than 24 hours.");
    }
    Ok(Values {
        weight,
        reps,
        distance,
        seconds,
    })
}

/// RPE rounded to half steps in 1–10; anything else is left out with a warning.
fn read_rpe(text: &str, decimal_comma: bool, line: u32, issues: &mut Issues) -> Option<f64> {
    match text {
        "" => None,
        text => match parse_number(text, decimal_comma) {
            Ok(value) if (1.0..=10.0).contains(&((value * 2.0).round() / 2.0)) => {
                Some((value * 2.0).round() / 2.0)
            }
            Ok(_) => {
                issues.warn(line, "The RPE is outside 1–10 and was left out.");
                None
            }
            Err(()) => {
                issues.warn(line, "The RPE isn't readable and was left out.");
                None
            }
        },
    }
}

// Strong's header (spec 012, research R1).

#[derive(Debug, Default)]
struct Header {
    width: usize,
    date: usize,
    workout_name: usize,
    exercise: usize,
    set_order: usize,
    duration: Option<(usize, DurationForm)>,
    weight: Option<usize>,
    weight_unit: Option<WeightUnit>,
    weight_unit_column: Option<usize>,
    reps: Option<usize>,
    distance: Option<usize>,
    distance_unit: Option<DistanceUnit>,
    distance_unit_column: Option<usize>,
    seconds: Option<usize>,
    notes: Option<usize>,
    workout_notes: Option<usize>,
    rpe: Option<usize>,
    workout_number: Option<usize>,
    unknown: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DurationForm {
    Tokens,
    Seconds,
}

impl Header {
    fn parse(fields: &[String]) -> Option<Self> {
        let mut header = Header {
            width: fields.len(),
            ..Header::default()
        };
        let (mut date, mut workout_name, mut exercise, mut set_order) = (None, None, None, None);
        for (index, raw) in fields.iter().enumerate() {
            let name = normalized_name(raw);
            let slot = |slot: &mut Option<usize>| {
                if slot.is_none() {
                    *slot = Some(index);
                }
            };
            match name.as_str() {
                "date" => slot(&mut date),
                "workout name" => slot(&mut workout_name),
                "exercise name" => slot(&mut exercise),
                "set order" => slot(&mut set_order),
                "duration" | "workout duration" if header.duration.is_none() => {
                    header.duration = Some((index, DurationForm::Tokens));
                }
                "duration (sec)" | "duration (seconds)" if header.duration.is_none() => {
                    header.duration = Some((index, DurationForm::Seconds));
                }
                "weight" | "weight (kg)" | "weight (kgs)" | "weight (lb)" | "weight (lbs)"
                    if header.weight.is_none() =>
                {
                    header.weight = Some(index);
                    header.weight_unit = match name.as_str() {
                        "weight (kg)" | "weight (kgs)" => Some(WeightUnit::Kg),
                        "weight (lb)" | "weight (lbs)" => Some(WeightUnit::Lb),
                        _ => None,
                    };
                }
                "weight unit" => slot(&mut header.weight_unit_column),
                "reps" => slot(&mut header.reps),
                "distance" | "distance (meters)" | "distance (metres)" | "distance (m)"
                | "distance (km)" | "distance (mi)" | "distance (miles)"
                    if header.distance.is_none() =>
                {
                    header.distance = Some(index);
                    header.distance_unit = match name.as_str() {
                        "distance (meters)" | "distance (metres)" | "distance (m)" => {
                            Some(DistanceUnit::M)
                        }
                        "distance (km)" => Some(DistanceUnit::Km),
                        "distance (mi)" | "distance (miles)" => Some(DistanceUnit::Mi),
                        _ => None,
                    };
                }
                "distance unit" => slot(&mut header.distance_unit_column),
                "seconds" => slot(&mut header.seconds),
                "notes" => slot(&mut header.notes),
                "workout notes" => slot(&mut header.workout_notes),
                "rpe" => slot(&mut header.rpe),
                "workout #" => slot(&mut header.workout_number),
                _ => header.unknown.push(raw.trim().chars().take(60).collect()),
            }
        }
        header.date = date?;
        header.workout_name = workout_name?;
        header.exercise = exercise?;
        header.set_order = set_order?;
        Some(header)
    }

    fn per_row(&self) -> bool {
        self.weight_unit_column.is_some() || self.distance_unit_column.is_some()
    }

    fn file_units(&self) -> FileUnits {
        let weight_needs = self.weight.is_some()
            && self.weight_unit.is_none()
            && self.weight_unit_column.is_none();
        let distance_needs = self.distance.is_some()
            && self.distance_unit.is_none()
            && self.distance_unit_column.is_none();
        if weight_needs || distance_needs {
            FileUnits::Unstated
        } else if self.per_row() {
            FileUnits::PerRow
        } else {
            FileUnits::Stated {
                weight: self.weight_unit,
                distance: self.distance_unit,
            }
        }
    }

    fn layout_name(&self) -> &'static str {
        if self.per_row() {
            "Strong, units on each row"
        } else if self.weight_unit.is_some() || self.distance_unit.is_some() {
            "Strong, units in the header"
        } else {
            "Strong, no units"
        }
    }

    fn row(&self, record: &Record, decimal_comma: bool, issues: &mut Issues) -> RowOutcome {
        let fields = &record.fields;
        if fields.len() < self.width {
            return RowOutcome::Reject("The row has fewer values than the header.");
        }
        if fields.len() > self.width {
            return RowOutcome::Reject("The row has more values than the header.");
        }
        let get = |index: Option<usize>| index.map_or("", |index| fields[index].trim());
        let set_order = get(Some(self.set_order));
        if set_order.eq_ignore_ascii_case("rest timer") {
            return RowOutcome::Skip;
        }
        let Some((date_text, local_seconds)) = parse_date(get(Some(self.date))) else {
            return RowOutcome::Reject("The date isn't in a recognized form.");
        };
        let exercise = match exercise_name(get(Some(self.exercise))) {
            Ok(exercise) => exercise,
            Err(reason) => return RowOutcome::Reject(reason),
        };
        let values = match read_values(
            get(self.weight),
            get(self.reps),
            get(self.distance),
            get(self.seconds),
            decimal_comma,
        ) {
            Ok(values) => values,
            Err(reason) => return RowOutcome::Reject(reason),
        };
        let Values {
            weight,
            reps,
            distance,
            seconds,
        } = values;
        let weight_unit = match self.weight_unit_column {
            Some(index) => match parse_weight_unit(fields[index].trim()) {
                Ok(unit) => unit,
                Err(()) => return RowOutcome::Reject("The weight unit isn't kg or lbs."),
            },
            None => self.weight_unit,
        };
        if self.weight_unit_column.is_some() && weight != 0.0 && weight_unit.is_none() {
            return RowOutcome::Reject("A weight has no unit.");
        }
        let distance_unit = match self.distance_unit_column {
            Some(index) => match parse_distance_unit(fields[index].trim()) {
                Ok(unit) => unit,
                Err(()) => return RowOutcome::Reject("The distance unit isn't recognized."),
            },
            None => self.distance_unit,
        };
        if self.distance_unit_column.is_some() && distance != 0.0 && distance_unit.is_none() {
            return RowOutcome::Reject("A distance has no unit.");
        }
        if weight.abs() > MAX_IMPORT_WEIGHT_KG / KG_PER_POUND {
            return RowOutcome::Reject("The weight is over 2,000 kg.");
        }
        if weight == 0.0 && reps == 0.0 && distance == 0.0 && seconds == 0.0 {
            return RowOutcome::Skip;
        }
        let (kind, set_number) = match set_order.to_ascii_uppercase().as_str() {
            "W" => (SetKind::Warmup, None),
            "D" => (SetKind::Drop, None),
            "F" => (SetKind::Failure, None),
            "" => (SetKind::Working, None),
            text => match text.parse::<u32>() {
                Ok(number) => (SetKind::Working, Some(number)),
                Err(_) => {
                    issues.warn(
                        record.line,
                        "An unknown set marker was imported as a working set.",
                    );
                    (SetKind::Working, None)
                }
            },
        };
        let rpe = read_rpe(get(self.rpe), decimal_comma, record.line, issues);
        let duration = self.duration.map(|(index, form)| {
            let text = fields[index].trim();
            match form {
                _ if text.is_empty() => Ok(0),
                DurationForm::Tokens => parse_duration_tokens(text),
                DurationForm::Seconds => match parse_number(text, decimal_comma) {
                    Ok(value) if value >= 0.0 && value < f64::from(u32::MAX) => {
                        Ok(value.round() as u32)
                    }
                    _ => Err(()),
                },
            }
            .map_err(|()| DURATION_UNREADABLE)
        });
        RowOutcome::Row(Box::new(Row {
            line: record.line,
            date_text,
            local_seconds,
            workout_name: unguard(get(Some(self.workout_name))).to_owned(),
            duration,
            exercise: exercise.to_owned(),
            kind,
            number: set_number,
            weight,
            weight_unit,
            reps: reps as u32,
            distance,
            distance_unit,
            seconds: seconds.round() as u32,
            note: text_value(get(self.notes)),
            workout_note: text_value(get(self.workout_notes)),
            rpe,
            exercise_note: None,
            superset: None,
        }))
    }
}

enum RowOutcome {
    Row(Box<Row>),
    Skip,
    Reject(&'static str),
}

/// One set row, values in the file's units; `None` units come from the lifter's choice.
#[derive(Debug, Clone)]
struct Row {
    line: u32,
    date_text: String,
    local_seconds: i64,
    workout_name: String,
    /// The workout's length, or why it can't be read (a warning; the workout gets one minute).
    duration: Option<Result<u32, &'static str>>,
    exercise: String,
    kind: SetKind,
    number: Option<u32>,
    weight: f64,
    weight_unit: Option<WeightUnit>,
    reps: u32,
    distance: f64,
    distance_unit: Option<DistanceUnit>,
    seconds: u32,
    note: Option<String>,
    workout_note: Option<String>,
    rpe: Option<f64>,
    /// Hevy's note on the exercise in this workout (spec 014).
    exercise_note: Option<String>,
    /// Hevy's superset, shared by exercises performed together (spec 014).
    superset: Option<String>,
}

const DURATION_UNREADABLE: &str = "The duration isn't readable; the workout gets one minute.";

fn text_value(text: &str) -> Option<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = unguard(text.trim());
    (!text.is_empty()).then(|| text.to_owned())
}

/// Removes the `'` that spreadsheet-safe exports, rook's among them, put before a text value
/// starting with `=`, `+`, `-`, `@`, a tab or a carriage return (spec 011, research R4).
fn unguard(text: &str) -> &str {
    match text.strip_prefix('\'') {
        Some(rest) if rest.starts_with(['=', '+', '-', '@', '\t', '\r']) => rest,
        _ => text,
    }
}

/// `.` decimals; `,` too in the semicolon layout. Empty is zero.
fn parse_number(text: &str, decimal_comma: bool) -> Result<f64, ()> {
    if text.is_empty() {
        return Ok(0.0);
    }
    let text = if decimal_comma {
        text.replace(',', ".")
    } else {
        text.to_owned()
    };
    if !text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+'))
    {
        return Err(());
    }
    match text.parse::<f64>() {
        Ok(value) if value.is_finite() => Ok(value),
        _ => Err(()),
    }
}

fn parse_weight_unit(text: &str) -> Result<Option<WeightUnit>, ()> {
    match text.to_ascii_lowercase().as_str() {
        "" => Ok(None),
        "kg" | "kgs" => Ok(Some(WeightUnit::Kg)),
        "lb" | "lbs" => Ok(Some(WeightUnit::Lb)),
        _ => Err(()),
    }
}

fn parse_distance_unit(text: &str) -> Result<Option<DistanceUnit>, ()> {
    match text.to_ascii_lowercase().as_str() {
        "" => Ok(None),
        "km" | "kms" | "kilometers" | "kilometres" => Ok(Some(DistanceUnit::Km)),
        "mi" | "mile" | "miles" => Ok(Some(DistanceUnit::Mi)),
        "m" | "meters" | "metres" => Ok(Some(DistanceUnit::M)),
        "yd" | "yds" | "yards" => Ok(Some(DistanceUnit::Yd)),
        _ => Err(()),
    }
}

/// `45m`, `1h 5m`, `2h`, `30s`, `1h 5m 10s`: each unit at most once, in that order.
fn parse_duration_tokens(text: &str) -> Result<u32, ()> {
    let mut seconds: u32 = 0;
    let mut last = 0;
    for token in text.split_whitespace() {
        let mut chars = token.chars();
        let unit = chars.next_back();
        let digits = chars.as_str();
        let (rank, scale) = match unit {
            Some('h') => (1, 3_600),
            Some('m') => (2, 60),
            Some('s') => (3, 1),
            _ => return Err(()),
        };
        if rank <= last || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(());
        }
        last = rank;
        let value: u32 = digits.parse().map_err(|_| ())?;
        seconds = value
            .checked_mul(scale)
            .and_then(|part| seconds.checked_add(part))
            .ok_or(())?;
    }
    if last == 0 { Err(()) } else { Ok(seconds) }
}

/// `YYYY-MM-DD HH:MM:SS`, also without seconds or with `T`: the normalized text and local
/// seconds since 1970-01-01T00:00 (research R3).
fn parse_date(text: &str) -> Option<(String, i64)> {
    let (date, time) = text.split_once([' ', 'T'])?;
    let digits = |part: &str, length: usize| -> Option<u32> {
        (part.len() == length && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    let mut date_parts = date.split('-');
    let year = digits(date_parts.next()?, 4)?;
    let month = digits(date_parts.next()?, 2)?;
    let day = digits(date_parts.next()?, 2)?;
    let mut time_parts = time.trim().split(':');
    let hour = digits(time_parts.next()?, 2)?;
    let minute = digits(time_parts.next()?, 2)?;
    let second = match time_parts.next() {
        Some(part) => digits(part, 2)?,
        None => 0,
    };
    if date_parts.next().is_some() || time_parts.next().is_some() {
        return None;
    }
    let local = local_seconds(year, month, day, hour, minute, second)?;
    Some((
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"),
        local,
    ))
}

/// Seconds since 1970-01-01T00:00 for a valid local date and time.
fn local_seconds(
    year: u32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> Option<i64> {
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if year < 1000 || day == 0 || day > days_in_month || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = days_from_civil(i64::from(year), month, day);
    Some(days * 86_400 + i64::from(hour * 3_600 + minute * 60 + second))
}

/// Hevy's `15 Jul 2026, 09:52`, also with `:SS` or a 12-hour time ending in AM or PM, and the
/// `YYYY-MM-DD HH:MM[:SS]` Strong writes: the start normalized to `YYYY-MM-DD HH:MM`, with `:SS`
/// only when the file has seconds, and local seconds (spec 014, research R3). Anything else,
/// such as a month in another language or a numeric day and month, has no certain meaning.
fn parse_hevy_time(text: &str) -> Option<(String, i64)> {
    let text = text.trim();
    if text.as_bytes().first().is_some_and(u8::is_ascii_digit) && text.get(4..5) == Some("-") {
        let (normalized, local) = parse_date(text)?;
        let with_seconds = text.matches(':').count() == 2;
        let normalized = if with_seconds {
            normalized
        } else {
            normalized.get(..16)?.to_owned()
        };
        return Some((normalized, local));
    }
    let digits = |part: &str, shortest: usize, longest: usize| -> Option<u32> {
        (part.len() >= shortest
            && part.len() <= longest
            && part.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| part.parse().ok())
        .flatten()
    };
    let (date, time) = text.split_once(", ")?;
    let mut parts = date.split(' ');
    let day = digits(parts.next()?, 1, 2)?;
    let month = match parts.next()?.to_ascii_lowercase().as_str() {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" | "sept" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    };
    let year = digits(parts.next()?, 4, 4)?;
    if parts.next().is_some() {
        return None;
    }
    let (clock, meridiem) = match time.split_once(' ') {
        Some((clock, meridiem)) => (clock, Some(meridiem.to_ascii_lowercase())),
        None => (time, None),
    };
    let mut pieces = clock.split(':');
    let hour = digits(pieces.next()?, 1, 2)?;
    let minute = digits(pieces.next()?, 2, 2)?;
    let second = match pieces.next() {
        Some(piece) => Some(digits(piece, 2, 2)?),
        None => None,
    };
    if pieces.next().is_some() {
        return None;
    }
    let hour = match meridiem.as_deref() {
        None => hour,
        Some("am") if (1..=12).contains(&hour) => hour % 12,
        Some("pm") if (1..=12).contains(&hour) => hour % 12 + 12,
        Some(_) => return None,
    };
    let local = local_seconds(year, month, day, hour, minute, second.unwrap_or(0))?;
    let mut normalized = format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}");
    if let Some(second) = second {
        normalized.push_str(&format!(":{second:02}"));
    }
    Some((normalized, local))
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = i64::from((month + 9) % 12);
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

// Workouts and repeats (research R5, R6).

/// Strong names match ignoring case, spacing and punctuation, the library's own rule for
/// telling names apart, so `Pull Up` finds `Pull-up` and `Shoulder Press (Machine)` finds
/// `Shoulder press machine` (research R7).
pub fn import_name(name: &str) -> String {
    crate::library::search_text(name)
}

struct Block {
    name: String,
    rows: Vec<Row>,
}

struct Group {
    key: String,
    date_text: String,
    name: String,
    local_seconds: i64,
    blocks: Vec<Block>,
}

impl Group {
    /// The first readable duration among the workout's rows.
    fn duration(&self, issues: &mut Issues) -> Option<u32> {
        for row in self.blocks.iter().flat_map(|block| &block.rows) {
            match row.duration {
                Some(Ok(seconds)) => return Some(seconds),
                Some(Err(reason)) => {
                    issues.warn(row.line, reason);
                    return None;
                }
                None => {}
            }
        }
        None
    }

    fn rows(&self) -> impl Iterator<Item = &Row> {
        self.blocks.iter().flat_map(|block| &block.rows)
    }
}

const SUPERSETS_NOT_KEPT: &str =
    "Supersets aren't kept: their exercises are imported one after another.";

/// Rows into workouts by start and name, and into exercises by consecutive name. For Hevy, a
/// set numbered 1 again also starts a new exercise, and a superset's rows are gathered by
/// exercise whichever order Hevy wrote them in (spec 014, research R5).
fn group_workouts(rows: Vec<Row>, source: ImportSource, issues: &mut Issues) -> Vec<Group> {
    let hevy = source == ImportSource::Hevy;
    let mut groups: Vec<Group> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for row in rows {
        let key = format!(
            "{}\u{1f}{}",
            row.date_text,
            normalized_name(&row.workout_name)
        );
        let position = *index.entry(key.clone()).or_insert_with(|| {
            groups.push(Group {
                key,
                date_text: row.date_text.clone(),
                name: row.workout_name.clone(),
                local_seconds: row.local_seconds,
                blocks: Vec::new(),
            });
            groups.len() - 1
        });
        let group = &mut groups[position];
        let name = import_name(&row.exercise);
        match group.blocks.last_mut() {
            Some(block) if block.name == name && !(hevy && row.number == Some(1)) => {
                block.rows.push(row);
            }
            _ => group.blocks.push(Block {
                name,
                rows: vec![row],
            }),
        }
    }
    if hevy {
        let mut warned = false;
        for group in &mut groups {
            let mut gathered: Vec<Block> = Vec::new();
            for block in std::mem::take(&mut group.blocks) {
                if let Some(superset) = block.rows[0].superset.clone() {
                    if !warned {
                        issues.warn(block.rows[0].line, SUPERSETS_NOT_KEPT);
                        warned = true;
                    }
                    if let Some(earlier) = gathered.iter_mut().find(|earlier| {
                        earlier.name == block.name
                            && earlier.rows[0].superset.as_deref() == Some(superset.as_str())
                    }) {
                        earlier.rows.extend(block.rows);
                        continue;
                    }
                }
                gathered.push(block);
            }
            group.blocks = gathered;
        }
    }
    groups
}

/// A numbered set repeated within an exercise, and an exercise block repeating an earlier
/// one exactly, are kept once (research R5).
fn drop_repeats(group: &mut Group, issues: &mut Issues) {
    let mut seen_blocks: HashSet<String> = HashSet::new();
    let mut kept = Vec::new();
    for mut block in std::mem::take(&mut group.blocks) {
        let mut numbers = HashSet::new();
        block.rows.retain(|row| match row.number {
            Some(number) if !numbers.insert(number) => {
                issues.push(
                    row.line,
                    IssueKind::Repeat,
                    "This set repeats an earlier row.",
                );
                false
            }
            _ => true,
        });
        let signature = format!(
            "{}\n{}",
            block.name,
            block.rows.iter().map(row_text).collect::<String>()
        );
        if seen_blocks.insert(signature) {
            kept.push(block);
        } else {
            issues.push(
                block.rows[0].line,
                IssueKind::Repeat,
                "These sets repeat earlier rows.",
            );
        }
    }
    group.blocks = kept;
}

fn row_text(row: &Row) -> String {
    format!(
        "{:?}|{:?}|{}|{:?}|{}|{}|{:?}|{}|{:?}|{:?}\n",
        row.kind,
        row.number,
        row.weight,
        row.weight_unit,
        row.reps,
        row.distance,
        row.distance_unit,
        row.seconds,
        row.rpe,
        row.note
    )
}

/// The units a row's values are read in: its own, else the header's or the lifter's choice.
struct Resolve {
    weight: WeightUnit,
    distance: DistanceUnit,
}

impl Resolve {
    fn weight_unit(&self, row: &Row) -> WeightUnit {
        row.weight_unit.unwrap_or(self.weight)
    }

    fn weight_kg(&self, row: &Row) -> f64 {
        self.weight_unit(row).to_kg(row.weight)
    }

    fn distance_unit(&self, row: &Row) -> DistanceUnit {
        row.distance_unit.unwrap_or(self.distance)
    }

    fn distance_m(&self, row: &Row) -> f64 {
        self.distance_unit(row).to_metres(row.distance)
    }
}

/// SHA-256 of a workout's rows in SI units, independent of the layout (research R6).
fn digest(group: &Group, resolve: &Resolve) -> String {
    let first = group.rows().next();
    let minutes = first
        .and_then(|row| row.duration)
        .and_then(Result::ok)
        .map_or(0, |seconds| (seconds + 30) / 60);
    let note = group.rows().find_map(|row| row.workout_note.clone());
    let mut text = format!("{minutes}|{note:?}\n");
    for block in &group.blocks {
        for row in &block.rows {
            text.push_str(&format!(
                "{}|{:?}|{:?}|{:.3}|{}|{:.1}|{}|{:?}|{:?}\n",
                block.name,
                row.kind,
                row.number,
                resolve.weight_kg(row),
                row.reps,
                resolve.distance_m(row),
                row.seconds,
                row.rpe,
                row.note
            ));
        }
        // Hevy's exercise notes; Strong rows have none, so Strong digests are unchanged.
        if let Some(note) = block.rows.iter().find_map(|row| row.exercise_note.as_ref()) {
            text.push_str(&format!("{}|note|{note:?}\n", block.name));
        }
    }
    hex(&Sha256::digest(text.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Candidate {
    group: Group,
    digest: String,
    started_ms: i64,
    duration: u32,
}

// Matching (research R7).

struct Name {
    first: String,
    rows: Vec<Row>,
}

enum Target {
    Existing(Exercise),
    Created(Exercise),
}

struct Matcher<'a> {
    archive: &'a Archive,
    choices: HashMap<String, &'a TargetChoice>,
    batch_id: &'a str,
    order: Vec<String>,
    names: HashMap<String, Name>,
    targets: HashMap<String, Target>,
}

impl<'a> Matcher<'a> {
    fn new(
        archive: &'a Archive,
        choices: &'a ImportChoices,
        batch_id: &'a str,
    ) -> Result<Self, ImportError> {
        Ok(Self {
            archive,
            choices: choices
                .targets
                .iter()
                .map(|target| (import_name(&target.name), &target.choice))
                .collect(),
            batch_id,
            order: Vec::new(),
            names: HashMap::new(),
            targets: HashMap::new(),
        })
    }

    fn note(&mut self, name: &str, rows: &[Row]) {
        let entry = self.names.entry(name.to_owned()).or_insert_with(|| {
            self.order.push(name.to_owned());
            Name {
                first: rows[0].exercise.clone(),
                rows: Vec::new(),
            }
        });
        entry.rows.extend(rows.iter().cloned());
    }

    fn resolve(&mut self) -> Result<Vec<ImportMatch>, ImportError> {
        let library = library().map_err(|error| ImportError::Invalid(error.0))?;
        let mut matches = Vec::new();
        for key in self.order.clone() {
            let name = &self.names[&key];
            let assisted = name.first.to_ascii_lowercase().contains("(assisted)");
            let choice = self.choices.get(&key).copied();
            let existing = match choice {
                Some(TargetChoice::Existing(id)) => Some(
                    self.archive
                        .exercises
                        .iter()
                        .find(|exercise| &exercise.id == id)
                        .cloned()
                        .or_else(|| library.get(id).map(|entry| entry.to_exercise()))
                        .ok_or_else(|| {
                            ImportError::Invalid("A chosen exercise no longer exists.".into())
                        })?,
                ),
                Some(TargetChoice::Create) => None,
                Some(TargetChoice::Automatic) | None => self.automatic(&key, library),
            };
            let rows: Vec<&Row> = name.rows.iter().collect();
            let (target, fits) = match existing {
                Some(exercise) => {
                    let fits = rows.iter().all(|row| fits(exercise.measure, row, assisted));
                    (Target::Existing(exercise), fits)
                }
                None => {
                    let mut exercise = Exercise::user(&name.first)
                        .map_err(|error| ImportError::Invalid(error.0))?;
                    exercise.measure = infer_measure(&rows);
                    exercise.import_batch = Some(self.batch_id.to_owned());
                    (Target::Created(exercise), true)
                }
            };
            let (exercise, created) = match &target {
                Target::Existing(exercise) => (exercise, false),
                Target::Created(exercise) => (exercise, true),
            };
            matches.push(ImportMatch {
                name: name.first.clone(),
                rows: count(rows.len()),
                exercise_id: (!created).then(|| exercise.id.clone()),
                exercise_name: exercise.name.clone(),
                measure: exercise.measure,
                created,
                fits,
            });
            self.targets.insert(key, target);
        }
        Ok(matches)
    }

    /// A user exercise with the name (active first), then a library name or alias.
    fn automatic(&self, key: &str, library: &Library) -> Option<Exercise> {
        self.archive
            .exercises
            .iter()
            .filter(|exercise| import_name(&exercise.name) == key)
            .min_by_key(|exercise| (exercise.archived, exercise.id.clone()))
            .cloned()
            .or_else(|| {
                library
                    .find_import_name(key)
                    .map(LibraryExercise::to_exercise)
            })
    }

    fn target(&self, name: &str) -> Option<(&Exercise, bool)> {
        match self.targets.get(name)? {
            Target::Existing(exercise) => Some((exercise, false)),
            Target::Created(exercise) => Some((exercise, true)),
        }
    }

    fn created(&self) -> Vec<Exercise> {
        self.order
            .iter()
            .filter_map(|key| match self.targets.get(key) {
                Some(Target::Created(exercise)) => Some(exercise.clone()),
                _ => None,
            })
            .collect()
    }

    fn fits(&self, name: &str) -> bool {
        self.names.get(name).is_some_and(|entry| {
            let assisted = entry.first.to_ascii_lowercase().contains("(assisted)");
            match self.target(name) {
                Some((exercise, false)) => entry
                    .rows
                    .iter()
                    .all(|row| fits(exercise.measure, row, assisted)),
                Some((_, true)) => true,
                None => false,
            }
        })
    }
}

/// Whether a row's values fit a measure (data-model.md fit table).
fn fits(measure: MeasureType, row: &Row, assisted: bool) -> bool {
    let (load, reps, distance, time) = (
        row.weight != 0.0,
        row.reps > 0,
        row.distance > 0.0,
        row.seconds > 0,
    );
    let positive = row.weight >= 0.0;
    match measure {
        MeasureType::WeightReps => reps && !distance && !time && positive,
        MeasureType::BodyweightReps => reps && !distance && !time && !(assisted && load),
        MeasureType::Reps => reps && !load && !distance && !time,
        MeasureType::Duration => time && !reps && !distance && positive,
        MeasureType::Distance => distance && !reps && !time && positive,
        MeasureType::DistanceDuration => distance && time && !reps && !load,
    }
}

/// The measure most of a new exercise's rows fit. A negative load means assisted
/// bodyweight; reps without any load prefer reps.
fn infer_measure(rows: &[&Row]) -> MeasureType {
    if rows.iter().any(|row| row.weight < 0.0) {
        return MeasureType::BodyweightReps;
    }
    let loaded = rows.iter().any(|row| row.weight != 0.0);
    let order = if loaded {
        [
            MeasureType::WeightReps,
            MeasureType::Reps,
            MeasureType::Duration,
            MeasureType::Distance,
            MeasureType::DistanceDuration,
        ]
    } else {
        [
            MeasureType::Reps,
            MeasureType::WeightReps,
            MeasureType::Duration,
            MeasureType::Distance,
            MeasureType::DistanceDuration,
        ]
    };
    let mut best = order[0];
    let mut most = 0;
    for measure in order {
        let fitting = rows.iter().filter(|row| fits(measure, row, false)).count();
        if fitting > most {
            best = measure;
            most = fitting;
        }
    }
    best
}

// Building (research R5, R8).

enum Built {
    Workout(Box<Workout>),
    Rejected,
    /// Held back until every name fits (FR-010).
    Pending,
}

fn cut(
    text: Option<String>,
    limit: usize,
    line: u32,
    issues: &mut Issues,
    reason: &str,
) -> Option<String> {
    let text = text?;
    if text.chars().count() <= limit {
        return Some(text);
    }
    issues.warn(line, reason);
    Some(
        text.chars()
            .take(limit)
            .collect::<String>()
            .trim_end()
            .to_owned(),
    )
}

fn build_workout(
    candidate: &Candidate,
    matcher: &Matcher<'_>,
    resolve: &Resolve,
    archive: &Archive,
    batch_id: &str,
    source: ImportSource,
    issues: &mut Issues,
) -> Built {
    let group = &candidate.group;
    let first_line = group.blocks[0].rows[0].line;
    if group.blocks.iter().any(|block| !matcher.fits(&block.name)) {
        return Built::Pending;
    }
    let mut name = group.name.clone();
    if name.is_empty() {
        name = match source {
            ImportSource::Strong => DEFAULT_WORKOUT_NAME,
            ImportSource::Hevy => HEVY_DEFAULT_WORKOUT_NAME,
        }
        .into();
    }
    if name.chars().count() > 120 {
        issues.warn(
            first_line,
            "The workout name was longer than 120 characters and was shortened.",
        );
        name = name
            .chars()
            .take(120)
            .collect::<String>()
            .trim_end()
            .to_owned();
    }
    let note_row = group.rows().find(|row| row.workout_note.is_some());
    let note = note_row.and_then(|row| {
        cut(
            row.workout_note.clone(),
            MAX_WORKOUT_NOTE_CHARS,
            row.line,
            issues,
            "A workout note was longer than 2,000 characters and was shortened.",
        )
    });
    let mut exercises = Vec::new();
    for block in &group.blocks {
        let Some((exercise, created)) = matcher.target(&block.name) else {
            return Built::Pending;
        };
        let assisted = block.rows[0]
            .exercise
            .to_ascii_lowercase()
            .contains("(assisted)");
        let mut sets = Vec::new();
        for row in &block.rows {
            if !fits(exercise.measure, row, assisted) {
                if created {
                    issues.reject(
                        row.line,
                        "The row's values don't fit the measure rook chose for this exercise.",
                    );
                }
                continue;
            }
            sets.push(build_set(exercise.measure, row, resolve, issues));
        }
        if sets.is_empty() {
            continue;
        }
        let note = block
            .rows
            .iter()
            .find(|row| row.exercise_note.is_some())
            .and_then(|row| {
                cut(
                    row.exercise_note.clone(),
                    MAX_EXERCISE_NOTE_CHARS,
                    row.line,
                    issues,
                    "An exercise note was longer than 1,000 characters and was shortened.",
                )
            });
        exercises.push(WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: exercise.id.clone(),
            // The name as performed, as for any workout (ADR 0004); the exercise keeps its own.
            name: block.rows[0].exercise.clone(),
            rest_seconds: archive
                .settings
                .rest_defaults
                .get(&exercise.id)
                .copied()
                .unwrap_or(DEFAULT_REST_SECONDS),
            sets,
            note,
            measure: exercise.measure,
        });
    }
    if exercises.is_empty() {
        return Built::Rejected;
    }
    let workout = Workout {
        id: new_id(),
        routine_id: None,
        routine_name: name,
        started_ms: candidate.started_ms,
        finished_ms: Some(candidate.started_ms + i64::from(candidate.duration) * 1_000),
        rest_end_ms: None,
        rest_start_ms: None,
        rest_set_id: None,
        pauses: Vec::new(),
        exercises,
        note,
        edited_ms: None,
        import_batch: Some(batch_id.to_owned()),
    };
    if workout.validate().is_err() {
        issues.reject(first_line, "The workout breaks one of rook's rules.");
        return Built::Rejected;
    }
    Built::Workout(Box::new(workout))
}

fn build_set(
    measure: MeasureType,
    row: &Row,
    resolve: &Resolve,
    issues: &mut Issues,
) -> WorkoutSet {
    let mut set = WorkoutSet::new(0.0, 0, row.kind);
    set.completed = true;
    if measure.uses_load() {
        let unit = resolve.weight_unit(row);
        set.weight_kg = unit.to_kg(row.weight);
        let needs_unit = matches!(
            measure,
            MeasureType::WeightReps | MeasureType::BodyweightReps
        );
        set.weight_unit = (needs_unit || row.weight != 0.0).then_some(unit);
    }
    if measure.uses_reps() {
        set.reps = row.reps;
    }
    if measure.uses_seconds() {
        set.seconds = Some(row.seconds);
    }
    if measure.uses_distance() {
        set.distance_m = Some(resolve.distance_m(row));
        set.distance_unit = Some(resolve.distance_unit(row));
    }
    set.effort = row.rpe.map(Effort::Rpe);
    set.note = cut(
        row.note.clone(),
        MAX_SET_NOTE_CHARS,
        row.line,
        issues,
        "A note was longer than 500 characters and was shortened.",
    );
    set
}

/// Digest of the preview, the planned records without their new IDs, the lifter's choices,
/// and the library records the plan depends on (research R10).
fn fingerprint(
    preview: &ImportPreview,
    workouts: &[Workout],
    exercises: &[Exercise],
    archive: &Archive,
    choices: &ImportChoices,
) -> String {
    let mut text = format!("{preview:?}\n{choices:?}\n");
    for exercise in exercises {
        text.push_str(&format!("{}|{:?}\n", exercise.name, exercise.measure));
    }
    for workout in workouts {
        text.push_str(&format!(
            "{}|{}|{:?}|{:?}\n",
            workout.routine_name, workout.started_ms, workout.finished_ms, workout.note
        ));
        for row in &workout.exercises {
            let sets: Vec<_> = row
                .sets
                .iter()
                .map(|set| {
                    (
                        set.kind,
                        set.weight_kg,
                        set.weight_unit,
                        set.reps,
                        set.seconds,
                        set.distance_m,
                        set.distance_unit,
                        set.effort,
                        set.note.clone(),
                    )
                })
                .collect();
            let exercise_id = if exercises
                .iter()
                .any(|created| created.id == row.exercise_id)
            {
                "created"
            } else {
                row.exercise_id.as_str()
            };
            text.push_str(&format!("{exercise_id}|{}|{sets:?}\n", row.rest_seconds));
        }
    }
    let mut library_exercises: Vec<&Exercise> = archive.exercises.iter().collect();
    library_exercises.sort_by(|left, right| left.id.cmp(&right.id));
    text.push_str(&format!(
        "{library_exercises:?}\n{:?}\n{:?}\n{:?}\n",
        archive.imports, archive.settings.rest_defaults, archive.settings.unit
    ));
    hex(&Sha256::digest(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::ZoneSpan;
    use crate::{
        ARCHIVE_VERSION, Archive, Effort, Exercise, ImportBatch, ImportSource, ImportedWorkout,
        KG_PER_POUND, RoutineLayout, SetKind, Settings,
    };

    const NO_UNIT: &str = include_str!("../tests/fixtures/strong/no-unit.csv");
    const NEWER: &str = include_str!("../tests/fixtures/strong/newer.csv");
    const METRIC: &str = include_str!("../tests/fixtures/strong/metric.csv");
    const PER_ROW: &str = include_str!("../tests/fixtures/strong/per-row.csv");
    const BAD_ROWS: &str = include_str!("../tests/fixtures/strong/bad-rows.csv");
    const HEADER: &str = "Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE";
    const UTC: [ZoneSpan; 1] = [ZoneSpan {
        from_ms: 0,
        offset_seconds: 0,
    }];
    /// 2026-12-31T00:00:00Z: after every fixture date except the "future" one.
    const NOW: i64 = 1_798_675_200_000;

    fn empty() -> Archive {
        Archive {
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: Vec::new(),
            routines: Vec::new(),
            workouts: Vec::new(),
            layout: RoutineLayout::default(),
            imports: Vec::new(),
        }
    }

    fn kilograms() -> ImportChoices {
        ImportChoices {
            unit: Some(CsvUnit::Kilograms),
            targets: Vec::new(),
        }
    }

    fn plan(text: &str, archive: &Archive, choices: &ImportChoices) -> ImportPlan {
        plan_import(text.as_bytes(), choices, archive, &UTC, NOW).expect("plan")
    }

    fn refused(bytes: &[u8]) -> &'static str {
        match plan_import(bytes, &kilograms(), &empty(), &UTC, NOW) {
            Err(ImportError::Refused(reason)) => reason,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    fn lines(plan: &ImportPlan, kind: IssueKind) -> Vec<u32> {
        plan.preview
            .issues
            .iter()
            .filter(|issue| issue.kind == kind)
            .map(|issue| issue.line)
            .collect()
    }

    /// Commits a plan onto `archive` the way the store does, and checks the result is valid.
    fn applied(mut archive: Archive, plan: &ImportPlan) -> Archive {
        archive.exercises.extend(plan.exercises.iter().cloned());
        archive.workouts.extend(plan.workouts.iter().cloned());
        archive.imports.extend(plan.batch.iter().cloned());
        archive
            .validate()
            .expect("the planned records are valid together");
        archive
    }

    /// Strong workouts already imported must stay "already imported" whatever else the import
    /// learns: these keys and digests were produced before Hevy support (spec 014, T003).
    #[test]
    fn strong_keys_and_digests_are_unchanged() {
        const SHARED: &str = include_str!("../tests/fixtures/strong/shared-with-hevy.csv");
        let expected: [(&str, &[(&str, &str)]); 6] = [
            (
                NO_UNIT,
                &[
                    (
                        "2025-03-03 07:30:00\u{1f}synthetic push",
                        "84729a3e2e260d76acefae11134bac8057ed86cab1e486ae5df4aa9817cbdaef",
                    ),
                    (
                        "2025-03-05 18:00:00\u{1f}synthetic run",
                        "474f10b3e9a626765743ef81c35f15f0977f4d6b7b9d951cae2630f939b8e2ac",
                    ),
                ],
            ),
            (
                NEWER,
                &[
                    (
                        "2025-03-03 07:30:00\u{1f}synthetic push",
                        "84729a3e2e260d76acefae11134bac8057ed86cab1e486ae5df4aa9817cbdaef",
                    ),
                    (
                        "2025-03-05 18:00:00\u{1f}synthetic run",
                        "3b8b156f5fc36437519fd0ee6747c931b93e67faef9f697500162a2fd3e261b9",
                    ),
                    (
                        "2025-03-07 07:30:00\u{1f}synthetic pull",
                        "cf37cb9a5eba4318da62730bd1186d2b0c818b1524af5b2434a49cb362cdb7a2",
                    ),
                    (
                        "2025-03-09 07:30:00\u{1f}synthetic legs",
                        "33e8a111dd21a30432a415e1bafb3d784f65d69295d6014211e2e756774b65c2",
                    ),
                ],
            ),
            (
                METRIC,
                &[
                    (
                        "2025-04-01 06:45:00\u{1f}synthetic legs",
                        "69e1a66613990bab735f1f5b4624e6d055aa0bde909c7924d54642cf89b09e46",
                    ),
                    (
                        "2025-04-02 07:00:00\u{1f}synthetic cardio",
                        "8a5326027ccc24e6b5a2a3b83eba37cde2aeb6bbf302114ceabf9924f73dfb46",
                    ),
                ],
            ),
            (
                PER_ROW,
                &[(
                    "2025-05-10 09:00:00\u{1f}synthetic mixed",
                    "654dd25377f03681b5e0e6d653d4b70b6533071ec254516b884f17f7df33a1b5",
                )],
            ),
            (
                BAD_ROWS,
                &[(
                    "2025-06-01 08:00:00\u{1f}synthetic bad",
                    "c0e3b546d600ce833a12c97c06afe7d4b290ba27856c64ddefce7af0d3214a0c",
                )],
            ),
            (
                SHARED,
                &[
                    (
                        "2025-04-01 07:30:12\u{1f}synthetic shared a",
                        "2b6902f848a99998c01d5c8eded1d5788104510f1523bf96971c46afa99ecbb8",
                    ),
                    (
                        "2025-04-03 18:00:40\u{1f}synthetic shared b",
                        "dde45f24a9a4de90457afedbe64f2fc36f25d5dc44cd4b7e86b73f36e583125f",
                    ),
                    (
                        "2025-04-05 09:00:00\u{1f}synthetic strong only",
                        "0bd6aea61161445086b1377429cb7ec018a968fd1971476b83a66834758ddf56",
                    ),
                ],
            ),
        ];
        for (text, workouts) in expected {
            let planned = plan(text, &empty(), &kilograms());
            let found: Vec<(String, String)> = planned
                .batch
                .expect("a batch")
                .workouts
                .into_iter()
                .map(|workout| (workout.key, workout.digest))
                .collect();
            let wanted: Vec<(String, String)> = workouts
                .iter()
                .map(|(key, digest)| ((*key).to_owned(), (*digest).to_owned()))
                .collect();
            assert_eq!(found, wanted);
        }
    }

    // T011: reading the file.

    #[test]
    fn reader_follows_rfc_4180_and_counts_physical_lines() {
        let text = "a,\"b,1\",\"say \"\"hi\"\"\"\r\n\"two\nlines\",x,y\rlast,1,2";
        let records = read_records(text, ',').expect("records");
        let good: Vec<(u32, Vec<String>)> = records
            .into_iter()
            .map(|read| match read {
                Read::Record(record) => (record.line, record.fields),
                Read::Bad { line, reason } => panic!("line {line}: {reason}"),
            })
            .collect();
        assert_eq!(
            good[0],
            (1, vec!["a".into(), "b,1".into(), "say \"hi\"".into()])
        );
        assert_eq!(
            good[1],
            (2, vec!["two\nlines".into(), "x".into(), "y".into()])
        );
        assert_eq!(
            good[2].0, 4,
            "a quoted line break moves later rows' numbers"
        );
        assert_eq!(good.len(), 3);
    }

    #[test]
    fn reader_rejects_bad_records_individually_and_reports_unclosed_quotes_where_they_open() {
        let text = "ok,1\nbad \"quote\",2\n\"closed\"x,3\nfine,4\n\"never closed,5\nmore,6\n";
        let records = read_records(text, ',').expect("records");
        let summary: Vec<(u32, bool)> = records
            .iter()
            .map(|read| match read {
                Read::Record(record) => (record.line, true),
                Read::Bad { line, .. } => (*line, false),
            })
            .collect();
        assert_eq!(
            summary,
            vec![(1, true), (2, false), (3, false), (4, true), (5, false)]
        );
    }

    #[test]
    fn reader_limits_columns_field_length_rows_and_size() {
        let wide = vec!["x"; MAX_COLUMNS + 1].join(",");
        let long = "y".repeat(MAX_FIELD_BYTES + 1);
        let records = read_records(&format!("{wide}\n{long},1\n"), ',').expect("records");
        assert!(matches!(records[0], Read::Bad { line: 1, .. }));
        assert!(matches!(records[1], Read::Bad { line: 2, .. }));

        let rows = format!("{HEADER}\n{}", "\n".repeat(0) + &"x\n".repeat(MAX_ROWS + 1));
        assert!(refused(rows.as_bytes()).contains("250,000"));
        assert!(refused(&vec![b' '; MAX_FILE_BYTES + 1]).contains("32 MB"));
        assert!(refused(b"").contains("empty"));
        assert!(refused(&[0xff, 0xfe, b'D']).contains("UTF-8"));
        let with_mark = format!("\u{feff}{NO_UNIT}");
        assert_eq!(
            plan(&with_mark, &empty(), &kilograms())
                .preview
                .new_workouts,
            2,
            "a byte-order mark is ignored"
        );
    }

    #[test]
    fn durations_with_other_characters_are_unreadable_not_a_crash() {
        for text in ["1h 5\u{feff}", "é", "5m 1h", "m", "1h1m", "90"] {
            assert_eq!(parse_duration_tokens(text), Err(()), "{text}");
        }
        assert_eq!(parse_duration_tokens("1h 5m 10s"), Ok(3_910));
    }

    // T012: layouts and values.

    #[test]
    fn each_layout_is_recognized_by_its_header() {
        let no_unit = plan(NO_UNIT, &empty(), &kilograms()).preview;
        assert_eq!(no_unit.units, FileUnits::Unstated);
        let metric = plan(METRIC, &empty(), &ImportChoices::default()).preview;
        assert_eq!(
            metric.units,
            FileUnits::Stated {
                weight: Some(WeightUnit::Kg),
                distance: Some(DistanceUnit::M),
            }
        );
        assert_eq!(metric.new_workouts, 2);
        let per_row = plan(PER_ROW, &empty(), &ImportChoices::default()).preview;
        assert_eq!(per_row.units, FileUnits::PerRow);
        assert_eq!(per_row.new_sets, 3);

        let unknown =
            format!("{HEADER},Mood\n2025-01-01 10:00:00,W,30m,Mystery Lift,1,10,5,0,0,,,,ok\n");
        assert_eq!(
            plan(&unknown, &empty(), &kilograms())
                .preview
                .unknown_columns,
            vec!["Mood".to_owned()]
        );
        assert_eq!(
            refused(b"Day,Lift,Kilos\n1,2,3\n"),
            "This isn't a Strong or Hevy export: its first line isn't a header rook recognizes."
        );
        assert!(refused(format!("{HEADER}\n").as_bytes()).contains("no sets"));
    }

    #[test]
    fn units_follow_the_choice_the_header_or_each_row() {
        let set = |plan: &ImportPlan, exercise: &str| {
            plan.workouts
                .iter()
                .flat_map(|workout| &workout.exercises)
                .find(|row| row.name == exercise)
                .map(|row| row.sets[0].clone())
                .expect("set")
        };
        let kg = plan(NO_UNIT, &empty(), &kilograms());
        let mystery = set(&kg, "Mystery Lift");
        assert_eq!(
            (mystery.weight_kg, mystery.weight_unit),
            (20.0, Some(WeightUnit::Kg))
        );
        let run = set(&kg, "Running");
        assert_eq!(
            (run.distance_m, run.distance_unit),
            (Some(5_000.0), Some(DistanceUnit::Km))
        );

        let pounds = ImportChoices {
            unit: Some(CsvUnit::Pounds),
            targets: Vec::new(),
        };
        let lb = plan(NO_UNIT, &empty(), &pounds);
        let mystery = set(&lb, "Mystery Lift");
        assert!((mystery.weight_kg - 20.0 * KG_PER_POUND).abs() < 1e-9);
        assert_eq!(mystery.weight_unit, Some(WeightUnit::Lb));
        let run = set(&lb, "Running");
        assert_eq!(run.distance_unit, Some(DistanceUnit::Mi));

        let metric = plan(METRIC, &empty(), &ImportChoices::default());
        let squat = &metric.workouts[0].exercises[0].sets;
        assert_eq!(
            squat[1].weight_kg, 102.5,
            "decimal comma in the semicolon layout"
        );
        assert_eq!(squat[0].effort, Some(Effort::Rpe(7.5)));
        let run = set(&metric, "Running");
        assert_eq!((run.distance_m, run.seconds), (Some(4_000.0), Some(1_500)));

        let per_row = plan(PER_ROW, &empty(), &ImportChoices::default());
        let deadlift = &per_row.workouts[0].exercises[0].sets;
        assert!((deadlift[0].weight_kg - 225.0 * KG_PER_POUND).abs() < 1e-9);
        assert_eq!(deadlift[0].weight_unit, Some(WeightUnit::Lb));
        assert_eq!(
            (deadlift[1].weight_kg, deadlift[1].weight_unit),
            (100.0, Some(WeightUnit::Kg))
        );
        let run = set(&per_row, "Running");
        assert_eq!(run.distance_unit, Some(DistanceUnit::Mi));
    }

    #[test]
    fn values_markers_rpe_and_notes_follow_research_r3() {
        let plan = plan(NO_UNIT, &empty(), &kilograms());
        let push = plan
            .workouts
            .iter()
            .find(|workout| workout.routine_name == "Synthetic Push")
            .expect("push");
        assert_eq!(push.note.as_deref(), Some("Felt good, slept 8h"));
        assert_eq!(push.finished_ms, Some(push.started_ms + 65 * 60_000));
        let bench = &push.exercises[0].sets;
        let kinds: Vec<SetKind> = bench.iter().map(|set| set.kind).collect();
        assert_eq!(
            kinds,
            vec![
                SetKind::Warmup,
                SetKind::Working,
                SetKind::Working,
                SetKind::Drop
            ],
            "the Rest Timer row isn't a set"
        );
        assert_eq!(bench[1].note.as_deref(), Some("Paused, \"tempo\" reps"));
        assert_eq!(bench[1].effort, Some(Effort::Rpe(8.0)));
        assert_eq!(bench[2].effort, Some(Effort::Rpe(8.5)));
        assert!(bench.iter().all(|set| set.completed && !set.generated));
        let plank = &push.exercises[1].sets[0];
        assert_eq!(plank.seconds, Some(60));
        assert_eq!(plank.note.as_deref(), Some("line one\nline two"));
        assert_eq!(plan.preview.skipped_rows, 1);
    }

    #[test]
    fn bad_rows_are_listed_by_line_with_a_reason() {
        let plan = plan(BAD_ROWS, &empty(), &kilograms());
        assert_eq!(
            lines(&plan, IssueKind::Rejected),
            vec![3, 4, 5, 6, 7, 8, 9, 13, 14]
        );
        assert_eq!(lines(&plan, IssueKind::Warning), vec![11, 12]);
        assert_eq!(lines(&plan, IssueKind::Repeat), vec![15]);
        assert_eq!(plan.preview.skipped_rows, 1, "line 10 records nothing");
        assert_eq!(plan.preview.rejected_workouts, 2);
        assert_eq!(plan.preview.issue_total, 12);
        assert!(
            plan.preview
                .issues
                .iter()
                .all(|issue| !issue.reason.contains("Curl"))
        );
        let curls = &plan.workouts[0].exercises[0].sets;
        assert_eq!(curls.len(), 3, "sets 1 and 9, and the unknown marker");
        assert_eq!(curls[1].effort, None, "RPE 15 is left out");
    }

    // T013: local time.

    #[test]
    fn local_times_convert_through_the_zone_spans() {
        // A zone at +1 h that moves to +2 h at 2025-03-30T01:00:00Z and back at 2025-10-26T01:00:00Z.
        let zone = [
            ZoneSpan {
                from_ms: 0,
                offset_seconds: 3_600,
            },
            ZoneSpan {
                from_ms: 1_743_296_400_000,
                offset_seconds: 7_200,
            },
            ZoneSpan {
                from_ms: 1_761_440_400_000,
                offset_seconds: 3_600,
            },
        ];
        let at = |text: &str| {
            let row = format!("{HEADER}\n{text},W,30m,Mystery Lift,1,10,5,0,0,,,\n");
            let plan =
                plan_import(row.as_bytes(), &kilograms(), &empty(), &zone, NOW).expect("plan");
            plan.workouts[0].started_ms
        };
        assert_eq!(at("2025-01-15 12:00:00"), 1_736_938_800_000, "UTC+1");
        assert_eq!(at("2025-07-15 12:00:00"), 1_752_573_600_000, "UTC+2");
        assert_eq!(
            at("2025-10-26 02:30:00"),
            1_761_438_600_000,
            "a repeated local time takes the earlier instant"
        );
        assert_eq!(
            at("2025-03-30 02:30:00"),
            1_743_298_200_000,
            "a missing local time uses the offset before the change"
        );
        assert_eq!(at("2025-03-03 07:30"), at("2025-03-03T07:30:00"));
    }

    #[test]
    fn workouts_in_the_future_or_before_1970_are_rejected() {
        let text = format!(
            "{HEADER}\n2099-01-01 08:00:00,Future,30m,Mystery Lift,1,10,5,0,0,,,\n1969-12-31 08:00:00,Past,30m,Mystery Lift,1,10,5,0,0,,,\n"
        );
        let plan = plan(&text, &empty(), &kilograms());
        assert_eq!(plan.preview.rejected_workouts, 2);
        assert!(plan.workouts.is_empty());
    }

    // T014: building.

    #[test]
    fn rows_build_valid_workouts_in_order_with_rest_and_matches() {
        let mut archive = empty();
        let mine = Exercise::user("mystery   LIFT").expect("exercise");
        archive.settings.rest_defaults.insert(mine.id.clone(), 150);
        archive.exercises.push(mine.clone());
        let plan = plan(NO_UNIT, &archive, &kilograms());
        let names: Vec<(&str, bool)> = plan
            .preview
            .matches
            .iter()
            .map(|found| (found.exercise_name.as_str(), found.created))
            .collect();
        assert_eq!(
            names,
            vec![
                ("Barbell bench press", false),
                ("Plank", false),
                ("Running", false),
                ("mystery   LIFT", false),
            ]
        );
        assert!(plan.exercises.is_empty(), "every name matched");
        let run = &plan.workouts[1];
        assert_eq!(run.exercises[0].exercise_id, "rook:running");
        assert_eq!(
            run.exercises[1].exercise_id, mine.id,
            "a user exercise wins"
        );
        assert_eq!(run.exercises[1].rest_seconds, 150);
        assert_eq!(run.exercises[0].rest_seconds, crate::DEFAULT_REST_SECONDS);
        assert!(run.routine_id.is_none() && run.edited_ms.is_none());
        let batch = plan.batch.as_ref().expect("batch");
        assert!(
            plan.workouts
                .iter()
                .all(|workout| workout.import_batch.as_deref() == Some(batch.id.as_str()))
        );
        assert_eq!(batch.workouts.len(), 2);
        assert_eq!(
            batch.workouts[0].key,
            "2025-03-03 07:30:00\u{1f}synthetic push"
        );
        assert_eq!(plan.preview.new_sets, 8);
        assert_eq!(plan.preview.first_ms, Some(plan.workouts[0].started_ms));
        applied(archive, &plan);
    }

    #[test]
    fn created_exercises_infer_their_measure_from_the_values() {
        let text = format!(
            "{HEADER}\n\
             2025-01-01 10:00:00,W,30m,Synthetic Hold,1,0,0,0,45,,,\n\
             2025-01-01 10:00:00,W,30m,Synthetic Reps,1,0,12,0,0,,,\n\
             2025-01-01 10:00:00,W,30m,Synthetic Row,1,0,0,2.5,600,,,\n\
             2025-01-01 10:00:00,W,30m,Synthetic Carry,1,20,0,0.1,0,,,\n"
        );
        let plan = plan(&text, &empty(), &kilograms());
        let measures: Vec<MeasureType> = plan.exercises.iter().map(|e| e.measure).collect();
        assert_eq!(
            measures,
            vec![
                MeasureType::Duration,
                MeasureType::Reps,
                MeasureType::DistanceDuration,
                MeasureType::Distance,
            ]
        );
        applied(empty(), &plan);
    }

    #[test]
    fn limits_and_notes_follow_research_r5_and_r8() {
        let mut text = format!("{HEADER}\n");
        for index in 0..=crate::MAX_EXERCISES {
            text.push_str(&format!(
                "2025-01-01 10:00:00,Wide,30m,Lift {index},1,10,5,0,0,,,\n"
            ));
        }
        for _ in 0..=crate::MAX_SETS {
            text.push_str("2025-01-02 10:00:00,Long,30m,Lift,1,10,5,0,0,,,\n");
        }
        let note = "n".repeat(crate::MAX_SET_NOTE_CHARS + 10);
        let name = "w".repeat(130);
        text.push_str(&format!(
            "2025-01-03 10:00:00,{name},30m,Lift,1,10,5,0,0,{note},,\n"
        ));
        text.push_str("2025-01-04 10:00:00,,0m,Lift,1,10,5,0,0,,,\n");
        let plan = plan(&text, &empty(), &kilograms());
        assert_eq!(plan.preview.rejected_workouts, 1, "over 50 exercises");
        assert_eq!(
            lines(&plan, IssueKind::Repeat).len(),
            crate::MAX_SETS as usize,
            "set 1 repeated within one exercise"
        );
        let noted = &plan.workouts[1];
        assert_eq!(noted.routine_name.chars().count(), 120);
        assert_eq!(
            noted.exercises[0].sets[0]
                .note
                .as_ref()
                .map(|n| n.chars().count()),
            Some(crate::MAX_SET_NOTE_CHARS)
        );
        let unnamed = &plan.workouts[2];
        assert_eq!(unnamed.routine_name, DEFAULT_WORKOUT_NAME);
        assert_eq!(unnamed.finished_ms, Some(unnamed.started_ms + 60_000));
        assert_eq!(
            lines(&plan, IssueKind::Warning).len(),
            2,
            "name and note shortened"
        );

        let mut many_sets = format!("{HEADER}\n");
        for set in 1..=crate::MAX_SETS + 1 {
            many_sets.push_str(&format!(
                "2025-01-05 10:00:00,Sets,30m,Lift,{set},10,5,0,0,,,\n"
            ));
        }
        assert_eq!(
            plan_for(&many_sets).preview.rejected_workouts,
            1,
            "over 100 sets"
        );
        let long = format!("{HEADER}\n2025-01-06 10:00:00,Long,24h 1m,Lift,1,10,5,0,0,,,\n");
        assert_eq!(
            plan_for(&long).preview.rejected_workouts,
            1,
            "over 24 hours"
        );
    }

    fn plan_for(text: &str) -> ImportPlan {
        plan(text, &empty(), &kilograms())
    }

    #[test]
    fn a_previous_batch_marks_workouts_as_imported_or_changed() {
        let first = plan(NO_UNIT, &empty(), &kilograms());
        let archive = applied(empty(), &first);
        let again = plan(NO_UNIT, &archive, &kilograms());
        assert_eq!(
            (again.preview.new_workouts, again.preview.already_imported),
            (0, 2)
        );
        assert!(again.batch.is_none() && again.workouts.is_empty());
        let created = &first.exercises;
        assert_eq!(created.len(), 1);
        assert_eq!(created[0].measure, MeasureType::WeightReps);
        assert_eq!(
            created[0].import_batch.as_ref(),
            first.batch.as_ref().map(|batch| &batch.id)
        );
        let newer = plan(NEWER, &archive, &kilograms());
        assert_eq!(
            (
                newer.preview.new_workouts,
                newer.preview.already_imported,
                newer.preview.changed
            ),
            (2, 1, 1)
        );
        assert_eq!(
            newer.preview.changed_workouts,
            vec![ImportedWorkoutRef {
                date_text: "2025-03-05 18:00:00".into(),
                name: "Synthetic Run".into(),
            }]
        );
        let names: Vec<&str> = newer
            .workouts
            .iter()
            .map(|w| w.routine_name.as_str())
            .collect();
        assert_eq!(names, vec!["Synthetic Pull", "Synthetic Legs"]);
        assert_eq!(
            newer.workouts[0].exercises[0].exercise_id,
            first
                .exercises
                .iter()
                .find(|e| e.name == "Mystery Lift")
                .expect("created")
                .id,
            "a name created by one import matches the same exercise in the next"
        );
        applied(archive, &newer);
    }

    #[test]
    fn deleted_workouts_stay_imported_and_other_zones_still_match() {
        let first = plan(NO_UNIT, &empty(), &kilograms());
        let mut archive = applied(empty(), &first);
        archive.workouts.clear();
        let again = plan(NO_UNIT, &archive, &kilograms());
        assert_eq!(again.preview.already_imported, 2, "kept in the batch");
        let east = [ZoneSpan {
            from_ms: 0,
            offset_seconds: 9 * 3_600,
        }];
        let elsewhere =
            plan_import(NO_UNIT.as_bytes(), &kilograms(), &archive, &east, NOW).expect("plan");
        assert_eq!(
            elsewhere.preview.already_imported, 2,
            "keys use the file's date text"
        );
        let other_batch = ImportBatch {
            id: crate::new_id(),
            source: ImportSource::Strong,
            imported_ms: NOW,
            workouts: vec![ImportedWorkout {
                key: "2025-03-05 18:00:00\u{1f}synthetic run".into(),
                digest: "0".repeat(64),
            }],
        };
        let mut fresh = empty();
        fresh.imports.push(other_batch);
        assert_eq!(plan(NO_UNIT, &fresh, &kilograms()).preview.changed, 1);
    }

    #[test]
    fn a_repeated_block_in_one_workout_is_imported_once() {
        let workout = NO_UNIT.lines().skip(1).collect::<Vec<_>>();
        let run: Vec<&str> = workout
            .iter()
            .copied()
            .filter(|l| l.contains("Synthetic Run"))
            .collect();
        let text = format!("{HEADER}\n{}\n{}\n", run.join("\n"), run.join("\n"));
        let plan = plan(&text, &empty(), &kilograms());
        assert_eq!(plan.workouts[0].exercises.len(), 2);
        assert_eq!(
            lines(&plan, IssueKind::Repeat).len(),
            2,
            "one per repeated block"
        );
    }

    #[test]
    fn the_fingerprint_follows_the_plan_and_the_library() {
        let archive = empty();
        let one = plan(NO_UNIT, &archive, &kilograms());
        let two = plan(NO_UNIT, &archive, &kilograms());
        assert_eq!(
            one.preview.fingerprint, two.preview.fingerprint,
            "IDs don't count"
        );
        let mut changed = archive.clone();
        changed
            .exercises
            .push(Exercise::user("Synthetic other").expect("exercise"));
        assert_ne!(
            plan(NO_UNIT, &changed, &kilograms()).preview.fingerprint,
            one.preview.fingerprint
        );
        let pounds = ImportChoices {
            unit: Some(CsvUnit::Pounds),
            targets: Vec::new(),
        };
        assert_ne!(
            plan(NO_UNIT, &archive, &pounds).preview.fingerprint,
            one.preview.fingerprint
        );
        assert!(one.commit(&kilograms(), &one.preview.fingerprint).is_ok());
        assert_eq!(one.commit(&kilograms(), "stale"), Err(ImportError::Changed));
        let unit_missing = plan(NO_UNIT, &archive, &ImportChoices::default());
        assert!(matches!(
            unit_missing.commit(&ImportChoices::default(), &unit_missing.preview.fingerprint),
            Err(ImportError::Invalid(_))
        ));
        let nothing = plan(NO_UNIT, &applied(empty(), &one), &kilograms());
        assert_eq!(
            nothing.commit(&kilograms(), &nothing.preview.fingerprint),
            Err(ImportError::NothingToImport)
        );
    }

    #[test]
    fn a_rook_export_imports_with_every_value() {
        use crate::export::{strong_csv, tests::every_measure};
        let exported = strong_csv(&every_measure(), CsvUnit::Kilograms, &UTC).expect("csv");
        let plan = plan(&exported, &empty(), &kilograms());
        assert!(plan.preview.issues.is_empty(), "{:?}", plan.preview.issues);
        assert!(plan.preview.matches.iter().all(|found| found.fits));
        let imported = applied(empty(), &plan);
        let again = strong_csv(&imported, CsvUnit::Kilograms, &UTC).expect("csv");
        assert_eq!(again, exported, "SC-007");
        let pounds = strong_csv(&every_measure(), CsvUnit::Pounds, &UTC).expect("csv");
        let choice = ImportChoices {
            unit: Some(CsvUnit::Pounds),
            targets: Vec::new(),
        };
        let imported = applied(
            empty(),
            &plan_import(pounds.as_bytes(), &choice, &empty(), &UTC, NOW).expect("plan"),
        );
        assert_eq!(
            strong_csv(&imported, CsvUnit::Pounds, &UTC).expect("csv"),
            pounds
        );
    }

    // Spec 014: Hevy's workout export.

    const HEVY_KG_KM: &str = include_str!("../tests/fixtures/hevy/kg-km.csv");
    const HEVY_LBS_KM: &str = include_str!("../tests/fixtures/hevy/lbs-km.csv");
    const HEVY_BAD_ROWS: &str = include_str!("../tests/fixtures/hevy/bad-rows.csv");
    const HEVY_HEADER: &str = "title,start_time,end_time,description,exercise_title,superset_id,exercise_notes,set_index,set_type,weight_kg,reps,distance_km,duration_seconds,rpe";
    const NO_CHOICE: ImportChoices = ImportChoices {
        unit: None,
        targets: Vec::new(),
    };

    fn local_ms(year: i64, month: u32, day: u32, hour: i64, minute: i64) -> i64 {
        (days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60) * 1_000
    }

    fn workout<'a>(plan: &'a ImportPlan, name: &str) -> &'a Workout {
        plan.workouts
            .iter()
            .find(|workout| workout.routine_name == name)
            .unwrap_or_else(|| panic!("no workout {name}"))
    }

    fn reasons(plan: &ImportPlan, kind: IssueKind) -> Vec<(u32, String)> {
        plan.preview
            .issues
            .iter()
            .filter(|issue| issue.kind == kind)
            .map(|issue| (issue.line, issue.reason.clone()))
            .collect()
    }

    // T029, T030: importing again, within an app and across apps (spec 014, US3).

    const HEVY_NEWER: &str = include_str!("../tests/fixtures/hevy/newer.csv");
    const STRONG_SHARED: &str = include_str!("../tests/fixtures/strong/shared-with-hevy.csv");
    const HEVY_SHARED: &str = include_str!("../tests/fixtures/hevy/shared-with-strong.csv");

    #[test]
    fn hevy_workouts_imported_before_are_skipped_or_listed_as_changed() {
        let first = plan(HEVY_KG_KM, &empty(), &NO_CHOICE);
        let mut archive = applied(empty(), &first);
        let again = plan(HEVY_KG_KM, &archive, &NO_CHOICE);
        assert_eq!(
            (again.preview.new_workouts, again.preview.already_imported),
            (0, 4)
        );
        assert_eq!(
            again.commit(&NO_CHOICE, &again.preview.fingerprint),
            Err(ImportError::NothingToImport)
        );
        let newer = plan(HEVY_NEWER, &archive, &NO_CHOICE);
        assert_eq!(newer.preview.new_workouts, 2);
        assert_eq!(newer.preview.already_imported, 3);
        assert_eq!(
            newer.preview.changed_workouts,
            [ImportedWorkoutRef {
                date_text: "2025-03-07 06:15".into(),
                name: "Synthetic Run".into(),
            }]
        );
        archive
            .workouts
            .retain(|workout| workout.routine_name != "Synthetic Push");
        let deleted = plan(HEVY_KG_KM, &archive, &NO_CHOICE);
        assert_eq!(
            deleted.preview.new_workouts, 0,
            "a deleted import doesn't come back"
        );
    }

    #[test]
    fn workouts_imported_from_the_other_app_are_skipped_and_listed() {
        let shared = |plan: &ImportPlan| -> Vec<String> {
            plan.preview
                .other_source_workouts
                .iter()
                .map(|workout| format!("{} {}", workout.date_text, workout.name))
                .collect()
        };
        let strong = plan(STRONG_SHARED, &empty(), &kilograms());
        let after_strong = applied(empty(), &strong);
        let hevy = plan(HEVY_SHARED, &after_strong, &NO_CHOICE);
        assert_eq!(hevy.preview.other_source, 2);
        assert_eq!(
            shared(&hevy),
            [
                "2025-04-01 07:30 Synthetic Shared A",
                "2025-04-03 18:00 Synthetic Shared B"
            ],
            "matched to the minute although Strong wrote seconds"
        );
        assert_eq!(hevy.preview.new_workouts, 1);
        assert_eq!(hevy.workouts[0].routine_name, "Synthetic Hevy Only");
        assert_eq!(hevy.preview.already_imported, 0);

        let hevy_first = plan(HEVY_SHARED, &empty(), &NO_CHOICE);
        let after_hevy = applied(empty(), &hevy_first);
        let strong_second = plan(STRONG_SHARED, &after_hevy, &kilograms());
        assert_eq!(strong_second.preview.other_source, 2);
        assert_eq!(
            shared(&strong_second),
            [
                "2025-04-01 07:30:12 Synthetic Shared A",
                "2025-04-03 18:00:40 Synthetic Shared B"
            ]
        );
        assert_eq!(strong_second.preview.new_workouts, 1);

        let only_shared: String = HEVY_SHARED
            .lines()
            .take(3)
            .map(|line| format!("{line}\n"))
            .collect();
        let nothing = plan(&only_shared, &after_strong, &NO_CHOICE);
        assert_eq!(
            nothing.commit(&NO_CHOICE, &nothing.preview.fingerprint),
            Err(ImportError::NothingToImport)
        );

        let mut removed = after_strong.clone();
        let batch = removed.imports[0].id.clone();
        plan_batch_removal(&removed, &batch)
            .expect("removal")
            .apply(&mut removed, &batch);
        let after_removal = plan(HEVY_SHARED, &removed, &NO_CHOICE);
        assert_eq!(
            (
                after_removal.preview.new_workouts,
                after_removal.preview.other_source
            ),
            (3, 0),
            "removing the first copy's import lets the other file add it"
        );
    }

    // T027: a Hevy file follows spec 012's matching (spec 014, US2).

    #[test]
    fn hevy_names_match_like_strong_names() {
        let mut archive = empty();
        let mine = Exercise::user("Mystery Lift").expect("exercise");
        archive.exercises.push(mine.clone());
        let automatic = plan(HEVY_KG_KM, &archive, &NO_CHOICE);
        let found = |plan: &ImportPlan, name: &str| {
            plan.preview
                .matches
                .iter()
                .find(|found| found.name == name)
                .cloned()
                .unwrap_or_else(|| panic!("no match for {name}"))
        };
        assert_eq!(
            found(&automatic, "Mystery Lift").exercise_id.as_deref(),
            Some(mine.id.as_str()),
            "the lifter's own exercise first"
        );
        assert_eq!(
            found(&automatic, "Bench Press (Barbell)")
                .exercise_id
                .as_deref(),
            Some("rook:barbell-bench-press")
        );
        let unknown = found(&automatic, "Synthetic Curl (Dumbbell)");
        assert!(unknown.created && unknown.exercise_id.is_none());
        assert_eq!(
            unknown.measure,
            MeasureType::WeightReps,
            "inferred from the values"
        );

        let choose = |name: &str, choice: TargetChoice| ImportChoices {
            unit: None,
            targets: vec![ImportTarget {
                name: name.into(),
                choice,
            }],
        };
        let existing = plan(
            HEVY_KG_KM,
            &archive,
            &choose(
                "synthetic curl (dumbbell)",
                TargetChoice::Existing("rook:dumbbell-curl".into()),
            ),
        );
        assert_eq!(
            found(&existing, "Synthetic Curl (Dumbbell)")
                .exercise_id
                .as_deref(),
            Some("rook:dumbbell-curl")
        );
        assert!(
            existing
                .exercises
                .iter()
                .all(|exercise| exercise.name != "Synthetic Curl (Dumbbell)")
        );
        let created = plan(
            HEVY_KG_KM,
            &archive,
            &choose("Face Pull", TargetChoice::Create),
        );
        assert!(found(&created, "Face Pull").created);

        let unfit = plan(
            HEVY_KG_KM,
            &archive,
            &choose(
                "Running",
                TargetChoice::Existing("rook:barbell-curl".into()),
            ),
        );
        assert!(
            !found(&unfit, "Running").fits,
            "distance rows don't fit a curl"
        );
        assert!(matches!(
            unfit.commit(&NO_CHOICE, &unfit.preview.fingerprint),
            Err(ImportError::Invalid(_))
        ));
    }

    // T011: recognizing Hevy's header (research R1, R8).

    #[test]
    fn hevy_headers_are_recognized_in_any_order_and_case() {
        let kg = plan(HEVY_KG_KM, &empty(), &NO_CHOICE);
        assert_eq!(kg.preview.source, ImportSource::Hevy);
        assert_eq!(kg.preview.layout_name, "Hevy");
        assert!(kg.preview.unknown_columns.is_empty());
        let lbs = plan(HEVY_LBS_KM, &empty(), &NO_CHOICE);
        assert_eq!(lbs.preview.source, ImportSource::Hevy);
        assert_eq!(lbs.preview.new_workouts, 1);
        assert_eq!(
            plan(NO_UNIT, &empty(), &kilograms()).preview.source,
            ImportSource::Strong
        );

        let row =
            "Synthetic,\"1 Mar 2025, 10:00\",\"1 Mar 2025, 10:30\",,Push Up,,,0,normal,,10,,,";
        let extra = format!("{HEVY_HEADER},weight_lbs,mood\n{row},,calm\n");
        let extra = plan(&extra, &empty(), &NO_CHOICE);
        assert_eq!(extra.preview.unknown_columns, ["weight_lbs", "mood"]);

        let refusal =
            "This isn't a Strong or Hevy export: its first line isn't a header rook recognizes.";
        let without_type = HEVY_HEADER.replace(",set_type", "");
        assert_eq!(refused(format!("{without_type}\n").as_bytes()), refusal);
        assert_eq!(
            refused(b"title,start_time,end_time,exercise_title,set_type\nA,B,C,D,E\n"),
            refusal,
            "a header with no value column isn't Hevy's"
        );
        let semicolons = HEVY_HEADER.replace(',', ";");
        assert_eq!(refused(format!("{semicolons}\n").as_bytes()), refusal);
    }

    // T012: units from the header (research R2).

    #[test]
    fn hevy_units_come_from_the_header_and_need_no_choice() {
        let kg = plan(HEVY_KG_KM, &empty(), &NO_CHOICE);
        assert_eq!(
            kg.preview.units,
            FileUnits::Stated {
                weight: Some(WeightUnit::Kg),
                distance: Some(DistanceUnit::Km),
            }
        );
        kg.commit(&NO_CHOICE, &kg.preview.fingerprint)
            .expect("no unit choice is needed");
        let lbs = plan(HEVY_LBS_KM, &empty(), &NO_CHOICE);
        assert_eq!(
            lbs.preview.units,
            FileUnits::Stated {
                weight: Some(WeightUnit::Lb),
                distance: Some(DistanceUnit::Km),
            }
        );
        // A unit choice for a Strong file doesn't change a file that states its units.
        let values = |plan: &ImportPlan| -> Vec<_> {
            plan.workouts[0]
                .exercises
                .iter()
                .flat_map(|row| &row.sets)
                .map(|set| {
                    (
                        set.weight_kg,
                        set.weight_unit,
                        set.distance_m,
                        set.distance_unit,
                    )
                })
                .collect()
        };
        let chosen = plan(HEVY_LBS_KM, &empty(), &kilograms());
        assert_eq!(values(&chosen), values(&lbs));
        let legs = workout(&lbs, "Synthetic Legs");
        let squat = &legs.exercises[0].sets[1];
        assert_eq!(squat.weight_unit, Some(WeightUnit::Lb));
        assert!((squat.weight_kg - 225.0 * KG_PER_POUND).abs() < 1e-9);
        let treadmill = &legs.exercises[1].sets[0];
        assert_eq!(treadmill.distance_unit, Some(DistanceUnit::Km));
        assert_eq!(treadmill.distance_m, Some(2_000.0));
        assert_eq!(treadmill.seconds, Some(900));
    }

    // T013: times and workout length (research R3, R4).

    #[test]
    fn hevy_times_read_only_forms_with_one_meaning() {
        let read = |text: &str| parse_hevy_time(text).map(|(normalized, _)| normalized);
        assert_eq!(
            read("15 Jul 2026, 09:52").as_deref(),
            Some("2026-07-15 09:52")
        );
        assert_eq!(
            read("5 jan 2026, 17:00").as_deref(),
            Some("2026-01-05 17:00")
        );
        assert_eq!(
            read("5 Sept 2026, 7:05 PM").as_deref(),
            Some("2026-09-05 19:05")
        );
        assert_eq!(
            read("5 Sep 2026, 12:10 AM").as_deref(),
            Some("2026-09-05 00:10")
        );
        assert_eq!(
            read("5 Sep 2026, 12:10 pm").as_deref(),
            Some("2026-09-05 12:10")
        );
        assert_eq!(
            read("15 Jul 2026, 09:52:30").as_deref(),
            Some("2026-07-15 09:52:30")
        );
        assert_eq!(
            read("2026-07-15 09:52").as_deref(),
            Some("2026-07-15 09:52")
        );
        assert_eq!(
            read("2026-07-15 09:52:07").as_deref(),
            Some("2026-07-15 09:52:07")
        );
        assert_eq!(
            parse_hevy_time("15 Jul 2026, 09:52").map(|(_, local)| local),
            Some(local_ms(2026, 7, 15, 9, 52) / 1_000)
        );
        for text in [
            "3 mars 2025, 07:30",
            "31 Feb 2025, 10:00",
            "29 Feb 2025, 10:00",
            "05/01/2026 10:00",
            "15 Jul 2026 09:52",
            "15 Jul 26, 09:52",
            "15 Jul 2026, 24:00",
            "15 Jul 2026, 13:00 PM",
            "15 Jul 2026, 0:30 AM",
            "15 Jul 2026, 09:60",
            "",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
        assert!(read("29 Feb 2024, 10:00").is_some(), "a leap day");
    }

    #[test]
    fn hevy_workouts_last_until_their_end_time() {
        let planned = plan(HEVY_KG_KM, &empty(), &NO_CHOICE);
        let push = workout(&planned, "Synthetic Push");
        assert_eq!(push.started_ms, local_ms(2025, 3, 3, 7, 30));
        assert_eq!(push.finished_ms, Some(local_ms(2025, 3, 3, 8, 35)));
        let run = workout(&planned, "Synthetic Run");
        assert_eq!(
            run.finished_ms,
            Some(run.started_ms + 60_000),
            "no end: one minute"
        );
        assert!(reasons(&planned, IssueKind::Warning).contains(&(
            24,
            "The end time is missing or not after the start; the workout gets one minute.".into()
        )));

        let bad = plan(HEVY_BAD_ROWS, &empty(), &NO_CHOICE);
        assert_eq!(lines(&bad, IssueKind::Rejected), [3, 4, 5, 6, 7, 8, 9]);
        let rejected = reasons(&bad, IssueKind::Rejected);
        assert_eq!(rejected[0].1, "The start time isn't in a recognized form.");
        assert_eq!(rejected[2].1, "The workout is longer than 24 hours.");
        assert_eq!(bad.preview.new_workouts, 1);
        assert_eq!(workout(&bad, "Synthetic Good").exercises[0].sets.len(), 1);

        let east = [ZoneSpan {
            from_ms: 0,
            offset_seconds: 3_600,
        }];
        let shifted =
            plan_import(HEVY_KG_KM.as_bytes(), &NO_CHOICE, &empty(), &east, NOW).expect("plan");
        assert_eq!(
            workout(&shifted, "Synthetic Push").started_ms,
            local_ms(2025, 3, 3, 6, 30),
            "local times convert through the zone"
        );
    }

    // T014: rows, exercises and sets (research R5; SC-007).

    #[test]
    fn hevy_rows_build_workouts_as_the_file_states() {
        let planned = plan(HEVY_KG_KM, &empty(), &NO_CHOICE);
        assert_eq!(planned.preview.new_workouts, 4);
        let push = workout(&planned, "Synthetic Push");
        assert_eq!(
            push.note.as_deref(),
            Some("Felt good, \"strong\" day\nslept 8h")
        );
        let bench = &push.exercises[0];
        assert_eq!(bench.name, "Bench Press (Barbell)");
        assert_eq!(bench.note.as_deref(), Some("Pause, \"tempo\" reps"));
        let kinds: Vec<_> = bench.sets.iter().map(|set| set.kind).collect();
        assert_eq!(
            kinds,
            [
                SetKind::Warmup,
                SetKind::Working,
                SetKind::Working,
                SetKind::Drop
            ]
        );
        let values: Vec<_> = bench
            .sets
            .iter()
            .map(|set| (set.weight_kg, set.reps, set.effort, set.completed))
            .collect();
        assert_eq!(
            values,
            [
                (40.0, 10, None, true),
                (80.0, 5, Some(Effort::Rpe(8.0)), true),
                (80.0, 5, Some(Effort::Rpe(8.5)), true),
                (60.0, 10, None, true),
            ]
        );
        assert_eq!(push.exercises[1].sets[0].seconds, Some(60));

        let pull = workout(&planned, "Synthetic Pull");
        let shape: Vec<_> = pull
            .exercises
            .iter()
            .map(|row| {
                (
                    row.name.as_str(),
                    row.sets
                        .iter()
                        .map(|set| (set.weight_kg, set.reps, set.kind))
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        let working = SetKind::Working;
        assert_eq!(
            shape,
            [
                (
                    "Lat Pulldown (Cable)",
                    vec![(50.0, 12, working), (55.0, 10, working)]
                ),
                (
                    "Synthetic Curl (Dumbbell)",
                    vec![(12.0, 12, working), (12.0, 10, working)]
                ),
                ("Face Pull", vec![(20.0, 15, working), (20.0, 15, working)]),
                (
                    "Hammer Curl (Dumbbell)",
                    vec![(14.0, 10, working), (14.0, 8, SetKind::Failure)]
                ),
                (
                    "Deadlift (Barbell)",
                    vec![(100.0, 5, working), (100.0, 3, SetKind::Failure)]
                ),
                ("Deadlift (Barbell)", vec![(60.0, 8, working)]),
                ("Mystery Lift", vec![(20.0, 12, working)]),
            ],
            "supersets gathered by exercise, and a set_index restart starts a new exercise"
        );
        assert_eq!(pull.exercises[5].note.as_deref(), Some("Back-off"));
        let warnings = reasons(&planned, IssueKind::Warning);
        assert!(warnings.contains(&(
            12,
            "Supersets aren't kept: their exercises are imported one after another.".into()
        )));
        assert_eq!(
            warnings
                .iter()
                .filter(|(_, reason)| reason.starts_with("Supersets"))
                .count(),
            1,
            "one supersets warning per file"
        );
        assert!(warnings.contains(&(
            23,
            "An unknown set type was imported as a working set.".into()
        )));

        let run = workout(&planned, "Synthetic Run");
        let set = &run.exercises[0].sets[0];
        assert_eq!((set.distance_m, set.seconds), (Some(5_000.0), Some(1_800)));
        assert_eq!(set.distance_unit, Some(DistanceUnit::Km));
        let untitled = workout(&planned, "Hevy workout");
        assert_eq!(untitled.exercises[0].sets[0].reps, 20);
    }

    #[test]
    fn hevy_notes_are_cut_and_repeated_sets_kept_once() {
        let long = "n".repeat(1_001);
        let text = format!(
            "{HEVY_HEADER}\n\
             Synthetic,\"1 Mar 2025, 10:00\",\"1 Mar 2025, 10:30\",,Push Up,,{long},0,normal,,10,,,\n\
             Synthetic,\"1 Mar 2025, 10:00\",\"1 Mar 2025, 10:30\",,Push Up,,{long},1,normal,,12,,,\n\
             Synthetic,\"1 Mar 2025, 10:00\",\"1 Mar 2025, 10:30\",,Push Up,,{long},1,normal,,12,,,\n"
        );
        let planned = plan(&text, &empty(), &NO_CHOICE);
        let push_up = &planned.workouts[0].exercises[0];
        assert_eq!(push_up.note.as_deref().map(str::len), Some(1_000));
        assert_eq!(push_up.sets.len(), 2);
        assert_eq!(lines(&planned, IssueKind::Repeat), [4]);
        assert!(reasons(&planned, IssueKind::Warning).contains(&(
            2,
            "An exercise note was longer than 1,000 characters and was shortened.".into()
        )));
    }

    /// SC-008: mutated fixtures and random bytes never panic, stay within the limits, and
    /// every plan is a valid archive. Bounded and seeded; run with
    /// `cargo test --locked -p rook-core import_fuzz -- --ignored`.
    #[test]
    #[ignore = "bounded fuzzing, run on demand"]
    fn import_fuzz() {
        let mut state: u64 = 0x5eed_0012_c5f0_0001;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let seeds = [
            NO_UNIT,
            NEWER,
            METRIC,
            PER_ROW,
            BAD_ROWS,
            HEVY_KG_KM,
            HEVY_LBS_KM,
            HEVY_NEWER,
            HEVY_BAD_ROWS,
            HEVY_SHARED,
        ];
        let pieces: [&[u8]; 14] = [
            b",",
            b";",
            b"\"",
            b"\n",
            b"\r",
            b"\r\n",
            b"W",
            b"-",
            b"9.5",
            b"\xef\xbb\xbf",
            "é".as_bytes(),
            b"Rest Timer",
            b"dropset",
            b"\"5 Jan 2026, 7:05 PM\"",
        ];
        let (mut refused, mut planned) = (0, 0);
        for round in 0..5_000 {
            let mut bytes: Vec<u8> = if round % 10 == 9 {
                (0..next() % 2_000).map(|_| next() as u8).collect()
            } else {
                seeds[round % seeds.len()].as_bytes().to_vec()
            };
            for _ in 0..1 + next() % 8 {
                if bytes.is_empty() {
                    break;
                }
                let at = (next() as usize) % bytes.len();
                match next() % 4 {
                    0 => bytes[at] = next() as u8,
                    1 => {
                        let piece = pieces[(next() as usize) % pieces.len()];
                        bytes.splice(at..at, piece.iter().copied());
                    }
                    2 => {
                        let end = (at + (next() as usize) % 40).min(bytes.len());
                        bytes.drain(at..end);
                    }
                    _ => {
                        let end = (at + (next() as usize) % 200).min(bytes.len());
                        let copy = bytes[at..end].to_vec();
                        bytes.splice(at..at, copy);
                    }
                }
            }
            let choices = if round % 2 == 0 {
                kilograms()
            } else {
                ImportChoices::default()
            };
            match plan_import(&bytes, &choices, &empty(), &UTC, NOW) {
                Ok(plan) => {
                    planned += 1;
                    assert!(plan.preview.issues.len() <= MAX_LISTED_ISSUES);
                    applied(empty(), &plan);
                }
                Err(ImportError::Refused(_)) => refused += 1,
                Err(other) => panic!("round {round}: {other:?}"),
            }
        }
        println!("import_fuzz: {planned} planned, {refused} refused");
        assert!(planned > 1_000 && refused > 100);
    }

    // T030: matching choices.

    #[test]
    fn choices_override_automatic_matches_and_fit_is_checked() {
        let mut archive = empty();
        let mut archived = Exercise::user("Mystery-Lift").expect("exercise");
        archived.archived = true;
        let active = Exercise::user("mystery lift").expect("exercise");
        archive.exercises.extend([archived.clone(), active.clone()]);
        let automatic = plan(NO_UNIT, &archive, &kilograms());
        let mystery = automatic
            .preview
            .matches
            .iter()
            .find(|found| found.name == "Mystery Lift")
            .expect("match");
        assert_eq!(
            mystery.exercise_id.as_deref(),
            Some(active.id.as_str()),
            "hyphens fold, and an active exercise wins over an archived one"
        );

        let choose = |name: &str, choice: TargetChoice| ImportChoices {
            unit: Some(CsvUnit::Kilograms),
            targets: vec![ImportTarget {
                name: name.into(),
                choice,
            }],
        };
        let existing = choose(
            "MYSTERY  lift",
            TargetChoice::Existing("rook:barbell-curl".into()),
        );
        let chosen = plan(NO_UNIT, &archive, &existing);
        let rows: Vec<&str> = chosen
            .workouts
            .iter()
            .flat_map(|workout| &workout.exercises)
            .filter(|row| row.name == "Mystery Lift")
            .map(|row| row.exercise_id.as_str())
            .collect();
        assert_eq!(
            rows,
            vec!["rook:barbell-curl"],
            "a choice covers every row of the name"
        );

        let created = plan(NO_UNIT, &archive, &choose("Plank", TargetChoice::Create));
        let plank = created
            .preview
            .matches
            .iter()
            .find(|found| found.name == "Plank")
            .expect("plank");
        assert!(plank.created && plank.exercise_id.is_none());
        assert_eq!(plank.measure, MeasureType::Duration);

        let unfit = choose(
            "Running",
            TargetChoice::Existing("rook:barbell-curl".into()),
        );
        let unfitting = plan(NO_UNIT, &archive, &unfit);
        assert!(unfitting.preview.matches.iter().any(|found| !found.fits));
        assert_eq!(
            unfitting.preview.new_workouts, 1,
            "the run waits for a fitting exercise"
        );
        assert!(matches!(
            unfitting.commit(&unfit, &unfitting.preview.fingerprint),
            Err(ImportError::Invalid(_))
        ));
        let missing = choose("Plank", TargetChoice::Existing(crate::new_id()));
        assert!(matches!(
            plan_import(NO_UNIT.as_bytes(), &missing, &archive, &UTC, NOW),
            Err(ImportError::Invalid(_))
        ));
    }

    #[test]
    fn assisted_loads_never_land_as_added_load() {
        let text =
            format!("{HEADER}\n2025-01-01 10:00:00,W,30m,Pull Up (Assisted),1,25,8,0,0,,,\n");
        let created = plan(&text, &empty(), &kilograms());
        assert_eq!(
            created.exercises[0].measure,
            MeasureType::WeightReps,
            "not aliased yet"
        );
        let onto_bodyweight = ImportChoices {
            unit: Some(CsvUnit::Kilograms),
            targets: vec![ImportTarget {
                name: "Pull Up (Assisted)".into(),
                choice: TargetChoice::Existing("rook:pull-up".into()),
            }],
        };
        let mapped = plan(&text, &empty(), &onto_bodyweight);
        assert!(!mapped.preview.matches[0].fits);
        assert!(mapped.workouts.is_empty());
    }

    #[test]
    fn strong_pattern_names_match_library_movements() {
        let text = format!(
            "{HEADER}\n\
             2025-01-01 10:00:00,W,30m,Bench Press (Barbell),1,80,5,0,0,,,\n\
             2025-01-01 10:00:00,W,30m,Lat Pulldown (Cable),1,50,10,0,0,,,\n\
             2025-01-01 10:00:00,W,30m,Pull Up,1,0,8,0,0,,,\n"
        );
        let plan = plan(&text, &empty(), &kilograms());
        let ids: Vec<Option<&str>> = plan
            .preview
            .matches
            .iter()
            .map(|found| found.exercise_id.as_deref())
            .collect();
        assert_eq!(
            ids,
            vec![
                Some("rook:barbell-bench-press"),
                Some("rook:lat-pulldown"),
                Some("rook:pull-up"),
            ]
        );
        assert!(plan.exercises.is_empty());
        let bench = &plan.workouts[0].exercises[0];
        assert_eq!(bench.name, "Bench Press (Barbell)", "the name as performed");
    }
}
