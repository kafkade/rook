use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use rook_core as core;
use rook_db::{DataError, Database};
use thiserror::Error;
use zeroize::Zeroizing;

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
    /// The record changed or was removed since an edit began (ADR 0015).
    #[error("{message}")]
    Conflict { message: String },
    /// No usable library; nothing was changed (spec 008). Swift words the message.
    #[error("{message}")]
    Library {
        refusal: LibraryRefusal,
        message: String,
    },
    /// An unencrypted CSV export had no completed set to include (spec 011).
    #[error("{message}")]
    NothingToExport { message: String },
    /// A Strong file that can't be imported at all; nothing changed (spec 012).
    #[error("{message}")]
    ImportRefused { message: String },
    /// An import with no new workout; nothing changed (spec 012).
    #[error("{message}")]
    NothingToImport { message: String },
}

impl From<DataError> for RookError {
    fn from(error: DataError) -> Self {
        let message = error.to_string();
        match error {
            DataError::Crypto | DataError::Backup(_) => Self::Backup { message },
            DataError::Sql(_) | DataError::Io(_) | DataError::Removal(_) => {
                Self::Storage { message }
            }
            DataError::ExistingStore(_) => Self::ExistingStore { message },
            DataError::Conflict(_) => Self::Conflict { message },
            DataError::NothingToExport(_) => Self::NothingToExport { message },
            DataError::ImportRefused(_) => Self::ImportRefused { message },
            DataError::NothingToImport(_) => Self::NothingToImport { message },
            DataError::Library(rook_db::LibraryRefusal::InvalidKey) => Self::Operation { message },
            DataError::Library(refusal) => Self::Library {
                refusal: refusal.into(),
                message,
            },
            _ => Self::Operation { message },
        }
    }
}

/// Why there is no usable library (specs/008-kafkade-core-store, contracts/ffi.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum LibraryRefusal {
    UnsafeDatabaseCode,
    NotFound,
    NotEncrypted,
    ProbablyWrongKey,
    ProbablyDamaged,
    WrongKeyOrDamaged,
    NeedsRepair,
    Busy,
    CantWrite,
    OutOfSpace,
    AlreadyExists,
    EarlierBuild,
    NewerBuild,
    NotRook,
    Unfinished,
    CreatedNotOpened,
    Failed,
}

impl From<rook_db::LibraryRefusal> for LibraryRefusal {
    fn from(refusal: rook_db::LibraryRefusal) -> Self {
        use rook_db::LibraryRefusal as Db;
        match refusal {
            Db::UnsafeDatabaseCode => Self::UnsafeDatabaseCode,
            Db::NotFound => Self::NotFound,
            Db::NotEncrypted => Self::NotEncrypted,
            Db::ProbablyWrongKey => Self::ProbablyWrongKey,
            Db::ProbablyDamaged => Self::ProbablyDamaged,
            Db::WrongKeyOrDamaged => Self::WrongKeyOrDamaged,
            Db::NeedsRepair => Self::NeedsRepair,
            Db::Busy => Self::Busy,
            Db::CantWrite => Self::CantWrite,
            Db::OutOfSpace => Self::OutOfSpace,
            Db::AlreadyExists => Self::AlreadyExists,
            Db::EarlierBuild => Self::EarlierBuild,
            Db::NewerBuild => Self::NewerBuild,
            Db::NotRook => Self::NotRook,
            Db::Unfinished => Self::Unfinished,
            Db::CreatedNotOpened => Self::CreatedNotOpened,
            Db::InvalidKey | Db::Failed => Self::Failed,
        }
    }
}

/// A new random device key from kafkade-core, for Swift to keep in the Keychain.
#[uniffi::export]
pub fn new_device_key() -> Result<Vec<u8>, RookError> {
    let key = rook_db::new_device_key().map_err(DataError::from)?;
    Ok(key.to_vec())
}

/// A new library's id from kafkade-core, 16 random bytes, for Swift to name its folder and Keychain
/// item (spec 009).
/// How often backup reminders come (spec 015, data-model.md "Cadence").
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum BackupCadence {
    Weekly,
    Fortnightly,
    Monthly,
}

impl From<BackupCadence> for core::reminders::BackupCadence {
    fn from(value: BackupCadence) -> Self {
        match value {
            BackupCadence::Weekly => Self::Weekly,
            BackupCadence::Fortnightly => Self::Fortnightly,
            BackupCadence::Monthly => Self::Monthly,
        }
    }
}

/// The earliest instant a backup reminder may be due, or none when no workout is waiting
/// (spec 015, research R3). Pure; the app picks the time of day.
#[uniffi::export]
pub fn backup_reminder_due(
    anchor_ms: i64,
    cadence: BackupCadence,
    waiting: u32,
    now_ms: i64,
) -> Option<i64> {
    core::reminders::backup_reminder_due(anchor_ms, cadence.into(), waiting, now_ms)
}

#[uniffi::export]
pub fn new_library_id() -> Result<Vec<u8>, RookError> {
    Ok(rook_db::new_library_id().map_err(DataError::from)?.to_vec())
}

/// The names in a library's folder, sorted by kafkade-store (specs 010, 013).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct LibraryFolderContents {
    pub library_files: Vec<String>,
    pub leftovers: Vec<String>,
    /// Whether kafkade-store's lease file is there. It is never unexpected.
    pub lease: bool,
    pub unexpected: Vec<String>,
}

/// Lists the folder of the library at `database_path` and sorts its names into the library's files,
/// kafkade-store's leftovers, the lease's file and everything else. Opens no file and changes
/// nothing.
#[uniffi::export]
pub fn library_folder_contents(database_path: String) -> Result<LibraryFolderContents, RookError> {
    let contents = rook_db::library_folder_contents(Path::new(&database_path))?;
    Ok(LibraryFolderContents {
        library_files: contents.library_files,
        leftovers: contents.leftovers,
        lease: contents.lease,
        unexpected: contents.unexpected,
    })
}

/// The exclusive lease on a library no engine has open, for Swift to hold while it removes an
/// obsolete library (spec 013, research R3). Released by `release` or when dropped.
#[derive(uniffi::Object)]
pub struct LibraryLease {
    lease: Mutex<Option<rook_db::LibraryLease>>,
}

#[uniffi::export]
impl LibraryLease {
    /// Waits up to three seconds for other holders: `Busy` past that, `NotFound` for a missing
    /// folder.
    #[uniffi::constructor]
    pub fn exclusive(database_path: String) -> Result<Arc<Self>, RookError> {
        let lease =
            rook_db::LibraryLease::exclusive(Path::new(&database_path)).map_err(DataError::from)?;
        Ok(Arc::new(Self {
            lease: Mutex::new(Some(lease)),
        }))
    }

    /// Releases the lease now rather than when Swift drops the object.
    pub fn release(&self) {
        if let Ok(mut lease) = self.lease.lock() {
            lease.take();
        }
    }

    /// Removes the library this lease holds through kafkade-store, then the folder if nothing else
    /// is in it (spec 016, contracts/interfaces.md). Uses up the lease: `release` afterwards does
    /// nothing, and calling this again fails.
    pub fn remove_library(&self) -> Result<LibraryRemoval, RookError> {
        let lease = self
            .lease
            .lock()
            .ok()
            .and_then(|mut lease| lease.take())
            .ok_or_else(|| RookError::Storage {
                message: "This library's lease is no longer held.".to_owned(),
            })?;
        let removed = lease.remove()?;
        Ok(LibraryRemoval {
            library: removed.library,
            folder_removed: removed.folder_removed,
        })
    }
}

/// What removing an obsolete library did (spec 016, data-model.md `LibraryRemoval`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct LibraryRemoval {
    /// Any of the library's files was there; false means there was no library.
    pub library: bool,
    /// The folder is gone; false means it held other names and was kept.
    pub folder_removed: bool,
}

/// The key bytes Swift passed, checked before any file is touched and copied into memory that is
/// wiped on drop; the bytes passed in are wiped here.
fn device_key(key: Vec<u8>) -> Result<rook_db::DatabaseKey, RookError> {
    let key = Zeroizing::new(key);
    Ok(rook_db::device_key(&key).map_err(DataError::from)?)
}

/// The CSV's units: kilograms and kilometres, or pounds and miles (spec 011, D2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CsvUnit {
    Kilograms,
    Pounds,
}

impl From<CsvUnit> for core::export::CsvUnit {
    fn from(value: CsvUnit) -> Self {
        match value {
            CsvUnit::Kilograms => Self::Kilograms,
            CsvUnit::Pounds => Self::Pounds,
        }
    }
}

/// One span of the device's time zone, so Rust writes local dates (spec 011, R5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ZoneSpan {
    pub from_ms: i64,
    pub offset_seconds: i32,
}

impl From<ZoneSpan> for core::export::ZoneSpan {
    fn from(value: ZoneSpan) -> Self {
        Self {
            from_ms: value.from_ms,
            offset_seconds: value.offset_seconds,
        }
    }
}

/// What the lifter chose for one Strong exercise name (spec 012, contracts/engine-import.md).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum TargetChoice {
    Automatic,
    Existing { exercise_id: String },
    Create,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ImportTarget {
    pub name: String,
    pub choice: TargetChoice,
}

/// The units for a file that doesn't state them, and the exercise choices.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ImportChoices {
    pub unit: Option<CsvUnit>,
    pub targets: Vec<ImportTarget>,
}

impl From<ImportChoices> for core::import::ImportChoices {
    fn from(value: ImportChoices) -> Self {
        Self {
            unit: value.unit.map(Into::into),
            targets: value
                .targets
                .into_iter()
                .map(|target| core::import::ImportTarget {
                    name: target.name,
                    choice: match target.choice {
                        TargetChoice::Automatic => core::import::TargetChoice::Automatic,
                        TargetChoice::Existing { exercise_id } => {
                            core::import::TargetChoice::Existing(exercise_id)
                        }
                        TargetChoice::Create => core::import::TargetChoice::Create,
                    },
                })
                .collect(),
        }
    }
}

/// Which units the file states: none (the lifter chooses), in its header, or on each row.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum FileUnits {
    Unstated,
    Stated {
        weight: Option<WeightUnit>,
        distance: Option<DistanceUnit>,
    },
    PerRow,
}

impl From<core::import::FileUnits> for FileUnits {
    fn from(value: core::import::FileUnits) -> Self {
        match value {
            core::import::FileUnits::Unstated => Self::Unstated,
            core::import::FileUnits::Stated { weight, distance } => Self::Stated {
                weight: weight.map(Into::into),
                distance: distance.map(Into::into),
            },
            core::import::FileUnits::PerRow => Self::PerRow,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum IssueKind {
    Rejected,
    Repeat,
    Warning,
}

/// A problem with the file by line; the reason never quotes the file.
#[derive(Clone, uniffi::Record)]
pub struct ImportIssue {
    pub line: u32,
    pub kind: IssueKind,
    pub reason: String,
}

/// One distinct exercise name and what it becomes.
#[derive(Clone, uniffi::Record)]
pub struct ImportMatch {
    pub name: String,
    pub rows: u32,
    pub exercise_id: Option<String>,
    pub exercise_name: String,
    pub measure: MeasureType,
    pub created: bool,
    pub fits: bool,
}

#[derive(Clone, uniffi::Record)]
pub struct ImportedWorkoutRef {
    pub date_text: String,
    pub name: String,
}

/// What an import would add; nothing is written until `import_workouts` (spec 012, FR-002).
#[derive(Clone, uniffi::Record)]
pub struct ImportPreview {
    /// The app the file came from (spec 014).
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
    pub fingerprint: String,
}

impl From<core::import::ImportPreview> for ImportPreview {
    fn from(value: core::import::ImportPreview) -> Self {
        let refs = |workouts: Vec<core::import::ImportedWorkoutRef>| {
            workouts
                .into_iter()
                .map(|workout| ImportedWorkoutRef {
                    date_text: workout.date_text,
                    name: workout.name,
                })
                .collect()
        };
        Self {
            source: value.source.into(),
            layout_name: value.layout_name,
            units: value.units.into(),
            new_workouts: value.new_workouts,
            new_sets: value.new_sets,
            already_imported: value.already_imported,
            changed: value.changed,
            rejected_workouts: value.rejected_workouts,
            skipped_rows: value.skipped_rows,
            first_ms: value.first_ms,
            last_ms: value.last_ms,
            matches: value
                .matches
                .into_iter()
                .map(|found| ImportMatch {
                    name: found.name,
                    rows: found.rows,
                    exercise_id: found.exercise_id,
                    exercise_name: found.exercise_name,
                    measure: found.measure.into(),
                    created: found.created,
                    fits: found.fits,
                })
                .collect(),
            changed_workouts: refs(value.changed_workouts),
            other_source: value.other_source,
            other_source_workouts: refs(value.other_source_workouts),
            issues: value
                .issues
                .into_iter()
                .map(|issue| ImportIssue {
                    line: issue.line,
                    kind: match issue.kind {
                        core::import::IssueKind::Rejected => IssueKind::Rejected,
                        core::import::IssueKind::Repeat => IssueKind::Repeat,
                        core::import::IssueKind::Warning => IssueKind::Warning,
                    },
                    reason: issue.reason,
                })
                .collect(),
            issue_total: value.issue_total,
            unknown_columns: value.unknown_columns,
            fingerprint: value.fingerprint,
        }
    }
}

/// Where an import came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ImportSource {
    Strong,
    Hevy,
}

impl From<core::ImportSource> for ImportSource {
    fn from(source: core::ImportSource) -> Self {
        match source {
            core::ImportSource::Strong => Self::Strong,
            core::ImportSource::Hevy => Self::Hevy,
        }
    }
}

/// One import in the list of imports (spec 012, FR-013).
#[derive(Clone, uniffi::Record)]
pub struct ImportBatchSummary {
    pub id: String,
    pub source: ImportSource,
    pub imported_ms: i64,
    pub workouts: u32,
    pub exercises: u32,
}

impl From<core::import::ImportBatchSummary> for ImportBatchSummary {
    fn from(batch: core::import::ImportBatchSummary) -> Self {
        Self {
            id: batch.id,
            source: batch.source.into(),
            imported_ms: batch.imported_ms,
            workouts: batch.workouts,
            exercises: batch.exercises,
        }
    }
}

/// What removing an import would delete and keep (research R11).
#[derive(Clone, Copy, uniffi::Record)]
pub struct BatchRemovalPreview {
    pub workouts: u32,
    pub edited: u32,
    pub exercises_removed: u32,
    pub exercises_kept: u32,
}

/// What a confirmed import added, and the library after it.
#[derive(uniffi::Record)]
pub struct ImportResult {
    pub batch_id: String,
    pub workouts: u32,
    pub sets: u32,
    pub exercises_created: u32,
    pub snapshot: Snapshot,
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

mirror_enum!(MeasureType {
    WeightReps,
    BodyweightReps,
    Reps,
    Duration,
    Distance,
    DistanceDuration,
});
mirror_enum!(DistanceUnit { M, Km, Mi, Yd });
mirror_enum!(SetKind {
    Warmup,
    Working,
    Drop,
    Failure
});
mirror_enum!(EffortScale { Off, Rpe, Rir });
mirror_enum!(RecordKind {
    HeaviestWeight,
    EstimatedOneRepMax,
    BestSetVolume,
    MostRepsAtWeight,
    BestSessionVolume,
    MostReps,
    HeaviestAddedLoad,
    LongestTime,
    LongestDistance,
});
mirror_enum!(ChartMetric {
    EstimatedOneRepMax,
    HeaviestWeight,
    BestSetVolume,
    SessionVolume,
    MostReps,
    TotalReps,
    HeaviestAddedLoad,
    LongestTime,
    LongestDistance,
    TimeOfLongestDistance,
});
mirror_enum!(UnreachableReason {
    BelowBar,
    BeyondInventory,
    NoCombination
});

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
    /// The unit new distance sets and targets start in: the last logged unit,
    /// else the library hint, else km or mi by the weight unit setting.
    pub default_distance_unit: DistanceUnit,
}

impl Exercise {
    fn resolve(value: core::Exercise, archive: &core::Archive) -> Self {
        let unit = core::default_distance_unit(
            core::last_distance_unit(&archive.workouts, &value.id)
                .or(core::distance_hint(&value.id)),
            &archive.settings,
        );
        Self {
            default_distance_unit: unit.into(),
            ..value.into()
        }
    }
}

impl From<core::Exercise> for Exercise {
    fn from(value: core::Exercise) -> Self {
        Self {
            default_distance_unit: DistanceUnit::Km,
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
            // Search-only snapshots; the store keeps each exercise's import mark.
            import_batch: None,
        }
    }
}

/// Editable fields of a user exercise; measure stays weight × reps until #20.
#[derive(uniffi::Record)]
pub struct ExerciseInput {
    pub name: String,
    pub measure: MeasureType,
    pub equipment: Option<Equipment>,
    pub primary_muscles: Vec<Muscle>,
    pub secondary_muscles: Vec<Muscle>,
}

impl From<ExerciseInput> for core::ExerciseInput {
    fn from(value: ExerciseInput) -> Self {
        Self {
            name: value.name,
            measure: value.measure.into(),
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

/// A load change: removed, or entered in a unit (negative = assisted, bodyweight only).
#[derive(Clone, Copy, uniffi::Enum)]
pub enum LoadPatch {
    Clear,
    Set { value: f64, unit: WeightUnit },
}

/// A distance in its entered unit; value and unit always change together.
#[derive(Clone, Copy, uniffi::Record)]
pub struct DistancePatch {
    pub value: f64,
    pub unit: DistanceUnit,
}

/// Entered set values; `None` leaves a field unchanged.
#[derive(Clone, Copy, uniffi::Record)]
pub struct SetPatch {
    pub reps: Option<u32>,
    pub seconds: Option<u32>,
    pub load: Option<LoadPatch>,
    pub distance: Option<DistancePatch>,
}

impl From<SetPatch> for core::SetPatch {
    fn from(value: SetPatch) -> Self {
        Self {
            reps: value.reps,
            seconds: value.seconds,
            load: value.load.map(|load| match load {
                LoadPatch::Clear => core::LoadPatch::Clear,
                LoadPatch::Set { value, unit } => core::LoadPatch::Set {
                    value,
                    unit: unit.into(),
                },
            }),
            distance: value.distance.map(|distance| core::DistancePatch {
                value: distance.value,
                unit: distance.unit.into(),
            }),
        }
    }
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
    /// The measure the editor showed targets for.
    pub measure: Option<MeasureType>,
    pub target_seconds: Option<u32>,
    /// Entered distance in `distance_unit`.
    pub target_distance: Option<f64>,
    pub distance_unit: Option<DistanceUnit>,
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
    /// The measure the targets were written for (defaults apply otherwise).
    pub measure: MeasureType,
    pub target_seconds: Option<u32>,
    /// Target distance in `distance_unit`, rounded for display.
    pub target_distance: Option<f64>,
    pub distance_unit: Option<DistanceUnit>,
}

#[derive(uniffi::Record)]
pub struct Routine {
    pub id: String,
    pub name: String,
    /// The folder in `Snapshot.folders`, or none.
    pub folder_id: Option<String>,
    pub exercises: Vec<ExercisePlan>,
}

#[derive(uniffi::Record)]
pub struct RoutineFolder {
    pub id: String,
    pub name: String,
}

#[derive(uniffi::Record)]
pub struct WorkoutSet {
    pub id: String,
    /// Canonical load; negative means assisted (bodyweight reps only).
    pub weight_kg: f64,
    pub reps: u32,
    pub completed: bool,
    pub kind: SetKind,
    /// The unit the load was entered in.
    pub weight_unit: Option<WeightUnit>,
    pub seconds: Option<u32>,
    pub distance_m: Option<f64>,
    pub distance_unit: Option<DistanceUnit>,
    /// For the active workout: the completed set at the same matched position
    /// in the exercise's previous session, in any routine
    /// (`core::PreviousSessions`); generated warm-ups have none (spec 004, D2).
    /// The same lookup prefills a new workout.
    pub previous: Option<PreviousSet>,
    pub effort: Option<Effort>,
    pub note: Option<String>,
    /// Added by the warm-up generator (spec 004); always a warm-up.
    pub generated: bool,
    /// Completed and not a warm-up, so it counts toward volume, records, and
    /// charts (spec 006).
    pub counts: bool,
    /// Record types this set set when performed (spec 005); empty for the
    /// first session of an exercise, warm-ups, incomplete sets, and edit drafts.
    pub records: Vec<RecordKind>,
}

#[derive(uniffi::Record)]
pub struct PreviousSet {
    pub weight_kg: f64,
    pub weight_unit: Option<WeightUnit>,
    pub reps: u32,
    pub seconds: Option<u32>,
    pub distance_m: Option<f64>,
    pub distance_unit: Option<DistanceUnit>,
}

impl From<&core::WorkoutSet> for PreviousSet {
    fn from(set: &core::WorkoutSet) -> Self {
        Self {
            weight_kg: set.weight_kg,
            weight_unit: set.weight_unit.map(Into::into),
            reps: set.reps,
            seconds: set.seconds,
            distance_m: set.distance_m,
            distance_unit: set.distance_unit.map(Into::into),
        }
    }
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
    /// The measure as performed.
    pub measure: MeasureType,
}

#[derive(Clone, Copy, uniffi::Record)]
pub struct Pause {
    pub start_ms: i64,
    pub end_ms: Option<i64>,
}

impl From<core::Pause> for Pause {
    fn from(value: core::Pause) -> Self {
        Self {
            start_ms: value.start_ms,
            end_ms: value.end_ms,
        }
    }
}

impl From<Pause> for core::Pause {
    fn from(value: Pause) -> Self {
        Self {
            start_ms: value.start_ms,
            end_ms: value.end_ms,
        }
    }
}

/// Plates of one weight owned; only pairs are loaded (spec 003).
#[derive(Clone, uniffi::Record)]
pub struct PlateCount {
    pub weight: f64,
    pub count: u32,
}

#[derive(Clone, uniffi::Record)]
pub struct Bar {
    pub id: String,
    pub name: String,
    pub weight: f64,
}

/// One unit's plates and bars; weights are in that unit.
#[derive(Clone, uniffi::Record)]
pub struct PlateInventory {
    pub plates: Vec<PlateCount>,
    pub bars: Vec<Bar>,
    pub default_bar: String,
}

/// The bar remembered for an exercise, per unit, when not the default.
#[derive(Clone, uniffi::Record)]
pub struct BarChoice {
    pub exercise_id: String,
    pub kg: Option<String>,
    pub lb: Option<String>,
}

#[derive(Clone, uniffi::Record)]
pub struct PlateSettings {
    pub kg: PlateInventory,
    pub lb: PlateInventory,
    pub bar_choices: Vec<BarChoice>,
}

#[derive(Clone, uniffi::Record)]
pub struct LoadOption {
    pub total: f64,
    /// One side's plates, heaviest first; empty means the bar alone.
    pub per_side: Vec<f64>,
}

#[derive(Clone, uniffi::Enum)]
pub enum PlateOutcome {
    Reachable {
        per_side: Vec<f64>,
    },
    Unreachable {
        reason: UnreachableReason,
        below: Option<LoadOption>,
        above: Option<LoadOption>,
    },
}

#[derive(Clone, uniffi::Record)]
pub struct PlateLoading {
    pub target: f64,
    pub bar_weight: f64,
    pub outcome: PlateOutcome,
}

/// One current best and what holds it (spec 005); canonical value (kg, reps, seconds, or metres).
#[derive(Clone, uniffi::Record)]
pub struct RecordEntry {
    pub kind: RecordKind,
    pub value: f64,
    pub workout_id: String,
    pub started_ms: i64,
    /// Nil for best session volume.
    pub set_id: Option<String>,
    pub weight_kg: Option<f64>,
    pub reps: Option<u32>,
    pub weight_unit: Option<WeightUnit>,
    pub distance_unit: Option<DistanceUnit>,
}

#[derive(Clone, uniffi::Record)]
pub struct SeriesRecords {
    pub exercise_id: String,
    pub measure: MeasureType,
    pub records: Vec<RecordEntry>,
    /// The rep-record frontier, heaviest weight first.
    pub reps_at_weight: Vec<RecordEntry>,
}

impl From<core::RecordEntry> for RecordEntry {
    fn from(value: core::RecordEntry) -> Self {
        Self {
            kind: value.kind.into(),
            value: value.value,
            workout_id: value.workout_id,
            started_ms: value.started_ms,
            set_id: value.set_id,
            weight_kg: value.weight_kg,
            reps: value.reps,
            weight_unit: value.weight_unit.map(Into::into),
            distance_unit: value.distance_unit.map(Into::into),
        }
    }
}

impl From<core::SeriesRecords> for SeriesRecords {
    fn from(value: core::SeriesRecords) -> Self {
        Self {
            exercise_id: value.exercise_id,
            measure: value.measure.into(),
            records: value.records.into_iter().map(Into::into).collect(),
            reps_at_weight: value.reps_at_weight.into_iter().map(Into::into).collect(),
        }
    }
}

/// One charted value (spec 006), canonical: kg, reps, seconds, or metres.
#[derive(Clone, uniffi::Record)]
pub struct ChartValue {
    pub metric: ChartMetric,
    pub value: f64,
}

/// A finished workout with counted sets of the exercise; it is in `Snapshot.history`.
#[derive(Clone, uniffi::Record)]
pub struct HistorySession {
    pub workout_id: String,
    pub started_ms: i64,
    /// Metrics without a value are left out.
    pub values: Vec<ChartValue>,
}

/// An exercise as performed with one measure, across every routine.
#[derive(Clone, uniffi::Record)]
pub struct ExerciseHistory {
    pub exercise_id: String,
    pub measure: MeasureType,
    /// What this measure charts, in menu order; the first is the default.
    pub metrics: Vec<ChartMetric>,
    /// Oldest first; never empty.
    pub sessions: Vec<HistorySession>,
}

impl From<core::HistorySession> for HistorySession {
    fn from(value: core::HistorySession) -> Self {
        Self {
            workout_id: value.workout_id,
            started_ms: value.started_ms,
            values: value
                .values
                .into_iter()
                .map(|value| ChartValue {
                    metric: value.metric.into(),
                    value: value.value,
                })
                .collect(),
        }
    }
}

impl From<core::ExerciseHistory> for ExerciseHistory {
    fn from(value: core::ExerciseHistory) -> Self {
        Self {
            exercise_id: value.exercise_id,
            measure: value.measure.into(),
            metrics: value.metrics.into_iter().map(Into::into).collect(),
            sessions: value.sessions.into_iter().map(Into::into).collect(),
        }
    }
}

/// One warm-up step: the empty bar (`percent` nil) or a percentage of the target.
#[derive(Clone, Copy, uniffi::Record)]
pub struct WarmupStep {
    pub percent: Option<u8>,
    pub reps: u32,
}

#[derive(Clone, uniffi::Record)]
pub struct WarmupScheme {
    pub steps: Vec<WarmupStep>,
}

/// A row's load as displayed: the entered value, its unit, and the set's kind.
#[derive(Clone, Copy, uniffi::Record)]
pub struct WarmupSource {
    pub weight: f64,
    pub unit: WeightUnit,
    pub kind: SetKind,
}

#[derive(Clone, Copy, uniffi::Record)]
pub struct WarmupTarget {
    pub value: f64,
    pub unit: WeightUnit,
}

impl From<core::WarmupScheme> for WarmupScheme {
    fn from(value: core::WarmupScheme) -> Self {
        Self {
            steps: value
                .steps
                .into_iter()
                .map(|step| WarmupStep {
                    percent: step.percent,
                    reps: step.reps,
                })
                .collect(),
        }
    }
}

impl From<WarmupScheme> for core::WarmupScheme {
    fn from(value: WarmupScheme) -> Self {
        Self {
            steps: value
                .steps
                .into_iter()
                .map(|step| core::WarmupStep {
                    percent: step.percent,
                    reps: step.reps,
                })
                .collect(),
        }
    }
}

impl From<core::PlateCount> for PlateCount {
    fn from(value: core::PlateCount) -> Self {
        Self {
            weight: value.weight,
            count: value.count,
        }
    }
}

impl From<PlateCount> for core::PlateCount {
    fn from(value: PlateCount) -> Self {
        Self {
            weight: value.weight,
            count: value.count,
        }
    }
}

impl From<core::Bar> for Bar {
    fn from(value: core::Bar) -> Self {
        Self {
            id: value.id,
            name: value.name,
            weight: value.weight,
        }
    }
}

impl From<Bar> for core::Bar {
    fn from(value: Bar) -> Self {
        Self {
            id: value.id,
            name: value.name,
            weight: value.weight,
        }
    }
}

impl From<core::PlateInventory> for PlateInventory {
    fn from(value: core::PlateInventory) -> Self {
        Self {
            plates: value.plates.into_iter().map(Into::into).collect(),
            bars: value.bars.into_iter().map(Into::into).collect(),
            default_bar: value.default_bar,
        }
    }
}

impl From<PlateInventory> for core::PlateInventory {
    fn from(value: PlateInventory) -> Self {
        Self {
            plates: value.plates.into_iter().map(Into::into).collect(),
            bars: value.bars.into_iter().map(Into::into).collect(),
            default_bar: value.default_bar,
        }
    }
}

impl From<core::PlateSettings> for PlateSettings {
    fn from(value: core::PlateSettings) -> Self {
        Self {
            kg: value.kg.into(),
            lb: value.lb.into(),
            bar_choices: value
                .bar_choices
                .into_iter()
                .map(|(exercise_id, choice)| BarChoice {
                    exercise_id,
                    kg: choice.kg,
                    lb: choice.lb,
                })
                .collect(),
        }
    }
}

impl From<PlateSettings> for core::PlateSettings {
    fn from(value: PlateSettings) -> Self {
        Self {
            kg: value.kg.into(),
            lb: value.lb.into(),
            bar_choices: value
                .bar_choices
                .into_iter()
                .map(|choice| {
                    let BarChoice {
                        exercise_id,
                        kg,
                        lb,
                    } = choice;
                    (exercise_id, core::BarChoice { kg, lb })
                })
                .collect(),
        }
    }
}

impl From<core::LoadOption> for LoadOption {
    fn from(value: core::LoadOption) -> Self {
        Self {
            total: value.total,
            per_side: value.per_side,
        }
    }
}

impl From<core::PlateLoading> for PlateLoading {
    fn from(value: core::PlateLoading) -> Self {
        Self {
            target: value.target,
            bar_weight: value.bar_weight,
            outcome: match value.outcome {
                core::PlateOutcome::Reachable { per_side } => PlateOutcome::Reachable { per_side },
                core::PlateOutcome::Unreachable {
                    reason,
                    below,
                    above,
                } => PlateOutcome::Unreachable {
                    reason: reason.into(),
                    below: below.map(Into::into),
                    above: above.map(Into::into),
                },
            },
        }
    }
}

#[derive(uniffi::Record)]
pub struct RestDefault {
    pub exercise_id: String,
    pub seconds: u32,
}

/// Preferences to change; `None` keeps the stored value.
#[derive(Clone, Copy, Default, uniffi::Record)]
pub struct PreferencesPatch {
    #[uniffi(default = None)]
    pub unit: Option<WeightUnit>,
    #[uniffi(default = None)]
    pub rest_alerts: Option<bool>,
    #[uniffi(default = None)]
    pub effort_scale: Option<EffortScale>,
    #[uniffi(default = None)]
    pub auto_start_rest: Option<bool>,
    #[uniffi(default = None)]
    pub rest_live_activity: Option<bool>,
    #[uniffi(default = None)]
    pub lock_screen_detail: Option<bool>,
}

impl From<PreferencesPatch> for core::PreferencesPatch {
    fn from(value: PreferencesPatch) -> Self {
        Self {
            unit: value.unit.map(Into::into),
            rest_alerts: value.rest_alerts,
            effort_scale: value.effort_scale.map(Into::into),
            auto_start_rest: value.auto_start_rest,
            rest_live_activity: value.rest_live_activity,
            lock_screen_detail: value.lock_screen_detail,
        }
    }
}

#[derive(uniffi::Record)]
pub struct Workout {
    pub id: String,
    /// `None` for a workout started empty.
    pub routine_id: Option<String>,
    pub routine_name: String,
    pub started_ms: i64,
    pub finished_ms: Option<i64>,
    pub rest_end_ms: Option<i64>,
    /// When the current rest started; absent for rests saved before archive 7.
    pub rest_start_ms: Option<i64>,
    /// The completed set whose exercise rest a manual start uses.
    pub rest_set_id: Option<String>,
    /// The rest a manual start would use, when one is possible.
    pub manual_rest_seconds: Option<u32>,
    pub pauses: Vec<Pause>,
    pub exercises: Vec<WorkoutExercise>,
    pub note: Option<String>,
    pub completed_sets: u32,
    /// Working volume: completed sets other than warm-ups.
    pub volume_kg: f64,
    /// When a saved history edit last changed this finished workout.
    pub edited_ms: Option<i64>,
}

#[derive(uniffi::Record)]
pub struct Snapshot {
    pub unit: WeightUnit,
    pub rest_alerts: bool,
    pub effort_scale: EffortScale,
    pub auto_start_rest: bool,
    pub rest_live_activity: bool,
    /// Lock Screen rest surfaces may name the exercise (ADR 0008).
    pub lock_screen_detail: bool,
    pub rest_defaults: Vec<RestDefault>,
    /// Plate inventories and remembered bars; the defaults when never changed.
    pub plates: PlateSettings,
    /// The warm-up scheme; the default when never changed (spec 004).
    pub warmups: WarmupScheme,
    /// Current records per exercise and performed measure (spec 005).
    pub records: Vec<SeriesRecords>,
    /// Chart values per exercise and performed measure, over finished workouts (spec 006).
    pub histories: Vec<ExerciseHistory>,
    pub exercises: Vec<Exercise>,
    /// Usage for exercises that routines or workouts reference.
    pub usage: Vec<ExerciseUsage>,
    /// Arranged: each folder's routines in turn, then those in no folder.
    pub routines: Vec<Routine>,
    /// Routine folders in order, including empty ones.
    pub folders: Vec<RoutineFolder>,
    pub history: Vec<Workout>,
    pub active: Option<Workout>,
    /// Confirmed imports, newest first (spec 012).
    pub imports: Vec<ImportBatchSummary>,
}

impl Routine {
    fn resolve(value: core::Routine, folder_id: Option<&str>, catalog: &[core::Exercise]) -> Self {
        Self {
            id: value.id,
            name: value.name,
            folder_id: folder_id.map(str::to_owned),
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
                    measure: plan.measure.into(),
                    target_seconds: plan.target_seconds,
                    target_distance: plan
                        .target_distance_m
                        .zip(plan.distance_unit)
                        .map(|(metres, unit)| core::display_distance(metres, unit)),
                    distance_unit: plan.distance_unit.map(Into::into),
                })
                .collect(),
        }
    }
}

impl Workout {
    /// Converts a workout; `history` fills each set's previous values (active
    /// only), and `markers` each set's record types (spec 005).
    fn resolve(
        value: core::Workout,
        history: Option<&[core::Workout]>,
        markers: Option<&HashMap<String, Vec<core::RecordKind>>>,
    ) -> Self {
        let completed_sets = value.completed_sets();
        let ids = || {
            value
                .exercises
                .iter()
                .map(|exercise| exercise.exercise_id.as_str())
        };
        // Only the active workout shows previous values.
        let previous = history.map(|history| {
            (
                core::PreviousSessions::new(history, ids()),
                core::occurrences(ids()),
            )
        });
        let volume_kg = value.volume_kg();
        let manual_rest_seconds = value.manual_rest_seconds();
        Self {
            id: value.id,
            routine_id: value.routine_id,
            routine_name: value.routine_name,
            started_ms: value.started_ms,
            finished_ms: value.finished_ms,
            rest_end_ms: value.rest_end_ms,
            rest_start_ms: value.rest_start_ms,
            rest_set_id: value.rest_set_id,
            manual_rest_seconds,
            pauses: value.pauses.into_iter().map(Into::into).collect(),
            edited_ms: value.edited_ms,
            completed_sets,
            volume_kg,
            note: value.note,
            exercises: value
                .exercises
                .into_iter()
                .enumerate()
                .map(|(row, exercise)| {
                    let previous = |index: usize| {
                        previous.as_ref().and_then(|(sessions, occurrences)| {
                            sessions
                                .set(
                                    &exercise.exercise_id,
                                    exercise.measure,
                                    occurrences[row],
                                    index,
                                )
                                .map(PreviousSet::from)
                        })
                    };
                    let mut matched = 0;
                    WorkoutExercise {
                        sets: exercise
                            .sets
                            .iter()
                            .map(|set| WorkoutSet {
                                id: set.id.clone(),
                                weight_kg: set.weight_kg,
                                reps: set.reps,
                                completed: set.completed,
                                kind: set.kind.into(),
                                weight_unit: set.weight_unit.map(Into::into),
                                seconds: set.seconds,
                                distance_m: set.distance_m,
                                distance_unit: set.distance_unit.map(Into::into),
                                previous: if set.generated {
                                    None
                                } else {
                                    matched += 1;
                                    previous(matched - 1)
                                },
                                effort: set.effort.map(Into::into),
                                note: set.note.clone(),
                                generated: set.generated,
                                counts: set.counts_as_work(),
                                records: markers
                                    .and_then(|markers| markers.get(&set.id))
                                    .map(|kinds| kinds.iter().copied().map(Into::into).collect())
                                    .unwrap_or_default(),
                            })
                            .collect(),
                        id: exercise.id,
                        template_id: exercise.template_id,
                        exercise_id: exercise.exercise_id,
                        name: exercise.name,
                        rest_seconds: exercise.rest_seconds,
                        note: exercise.note,
                        measure: exercise.measure.into(),
                    }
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
    let book = core::RecordBook::build(&archive.workouts);
    let mut history = Vec::new();
    let mut active = None;
    for workout in archive.workouts.iter().cloned() {
        if workout.finished_ms.is_some() {
            history.push(Workout::resolve(workout, None, Some(&book.markers)));
        } else {
            active = Some(Workout::resolve(
                workout,
                Some(&archive.workouts),
                Some(&book.markers),
            ));
        }
    }
    let catalog = core::catalog(&archive.exercises).map_err(DataError::from)?;
    let stored: HashMap<&str, &core::Routine> = archive
        .routines
        .iter()
        .map(|routine| (routine.id.as_str(), routine))
        .collect();
    // Archive validation guarantees that the arrangement lists every routine
    // once and that every plan resolves to a catalog exercise.
    let routines = archive
        .layout
        .placements()
        .filter_map(|(folder_id, id)| {
            let routine = (*stored.get(id)?).clone();
            Some(Routine::resolve(routine, folder_id, &catalog))
        })
        .collect();
    let folders = archive
        .layout
        .folders
        .iter()
        .map(|folder| RoutineFolder {
            id: folder.id.clone(),
            name: folder.name.clone(),
        })
        .collect();
    let mut exercises: Vec<Exercise> = catalog
        .into_iter()
        .map(|exercise| Exercise::resolve(exercise, &archive))
        .collect();
    exercises.sort_by_key(|exercise| exercise.name.to_lowercase());
    Ok(Snapshot {
        unit: archive.settings.unit.into(),
        rest_alerts: archive.settings.rest_alerts,
        effort_scale: archive.settings.effort_scale.into(),
        auto_start_rest: archive.settings.auto_start_rest,
        rest_live_activity: archive.settings.rest_live_activity,
        lock_screen_detail: archive.settings.lock_screen_detail,
        rest_defaults: archive
            .settings
            .rest_defaults
            .iter()
            .map(|(exercise_id, seconds)| RestDefault {
                exercise_id: exercise_id.clone(),
                seconds: *seconds,
            })
            .collect(),
        plates: archive.settings.plates.clone().into(),
        warmups: archive.settings.warmups.clone().into(),
        records: book.series.into_iter().map(Into::into).collect(),
        histories: core::exercise_histories(&archive.workouts)
            .into_iter()
            .map(Into::into)
            .collect(),
        exercises,
        usage,
        routines,
        folders,
        history,
        active,
        imports: core::import::batch_summaries(&archive)
            .into_iter()
            .map(Into::into)
            .collect(),
    })
}

fn invalid(error: core::ValidationError) -> RookError {
    DataError::from(error).into()
}

/// An in-memory edit of a completed workout (ADR 0015). It holds no database
/// handle; operations validate and return the edited workout, and a failed
/// operation leaves it unchanged. Save it with [`RookEngine::save_history_edit`].
#[derive(uniffi::Object)]
pub struct HistoryEdit {
    edit: Mutex<core::HistoryEdit>,
}

impl HistoryEdit {
    fn with_edit<T>(
        &self,
        operation: impl FnOnce(&mut core::HistoryEdit) -> Result<T, core::ValidationError>,
    ) -> Result<T, RookError> {
        let mut edit = self.edit.lock().map_err(|_| RookError::Operation {
            message: "The edit failed. Close the editor and try again.".into(),
        })?;
        operation(&mut edit).map_err(invalid)
    }

    fn changed(
        &self,
        operation: impl FnOnce(&mut core::HistoryEdit) -> Result<(), core::ValidationError>,
    ) -> Result<Workout, RookError> {
        self.with_edit(|edit| {
            operation(edit)?;
            Ok(Workout::resolve(edit.workout().clone(), None, None))
        })
    }
}

#[uniffi::export]
impl HistoryEdit {
    pub fn workout(&self) -> Result<Workout, RookError> {
        self.with_edit(|edit| Ok(Workout::resolve(edit.workout().clone(), None, None)))
    }

    pub fn is_changed(&self) -> Result<bool, RookError> {
        self.with_edit(|edit| Ok(edit.is_changed()))
    }

    pub fn update_set(&self, set_id: String, patch: SetPatch) -> Result<Workout, RookError> {
        self.changed(|edit| edit.update_set(&set_id, patch.into()))
    }

    pub fn set_kind(&self, set_id: String, kind: SetKind) -> Result<Workout, RookError> {
        self.changed(|edit| edit.set_kind(&set_id, kind.into()))
    }

    pub fn set_effort(&self, set_id: String, effort: Option<Effort>) -> Result<Workout, RookError> {
        self.changed(|edit| edit.set_effort(&set_id, effort.map(Into::into)))
    }

    pub fn set_note(&self, set_id: String, note: Option<String>) -> Result<Workout, RookError> {
        self.changed(|edit| edit.set_note(&set_id, note))
    }

    pub fn set_exercise_note(
        &self,
        workout_exercise_id: String,
        note: Option<String>,
    ) -> Result<Workout, RookError> {
        self.changed(|edit| edit.set_exercise_note(&workout_exercise_id, note))
    }

    pub fn set_workout_note(&self, note: Option<String>) -> Result<Workout, RookError> {
        self.changed(|edit| edit.set_workout_note(note))
    }

    /// Replaces start, finish, and paused intervals; every pause must be closed.
    pub fn set_timing(
        &self,
        started_ms: i64,
        finished_ms: i64,
        pauses: Vec<Pause>,
    ) -> Result<Workout, RookError> {
        self.changed(|edit| {
            edit.set_timing(
                started_ms,
                finished_ms,
                pauses.into_iter().map(Into::into).collect(),
            )
        })
    }

    pub fn add_set(&self, workout_exercise_id: String) -> Result<Workout, RookError> {
        self.changed(|edit| edit.add_set(&workout_exercise_id))
    }

    pub fn remove_set(&self, set_id: String) -> Result<Workout, RookError> {
        self.changed(|edit| edit.remove_set(&set_id))
    }

    pub fn add_exercise(&self, exercise_id: String) -> Result<Workout, RookError> {
        self.changed(|edit| edit.add_exercise(&exercise_id).map(|_| ()))
    }

    pub fn remove_exercise(&self, workout_exercise_id: String) -> Result<Workout, RookError> {
        self.changed(|edit| edit.remove_exercise(&workout_exercise_id))
    }

    pub fn move_exercise(
        &self,
        workout_exercise_id: String,
        to_index: u32,
    ) -> Result<Workout, RookError> {
        self.changed(|edit| edit.move_exercise(&workout_exercise_id, to_index as usize))
    }

    pub fn move_set(&self, set_id: String, to_index: u32) -> Result<Workout, RookError> {
        self.changed(|edit| edit.move_set(&set_id, to_index as usize))
    }
}

#[derive(uniffi::Object)]
pub struct RookEngine {
    database: Mutex<Option<Database>>,
    journal_repaired: bool,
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
    /// Creates a new library through kafkade-store; refuses if any library file is already there.
    #[uniffi::constructor]
    pub fn create(path: String, key: Vec<u8>) -> Result<Arc<Self>, RookError> {
        let key = device_key(key)?;
        Ok(Arc::new(Self {
            database: Mutex::new(Some(Database::create(Path::new(&path), &key)?)),
            journal_repaired: false,
        }))
    }

    /// Opens an existing library through kafkade-store's safe opening; never creates one.
    #[uniffi::constructor]
    pub fn open(path: String, key: Vec<u8>) -> Result<Arc<Self>, RookError> {
        let key = device_key(key)?;
        let (database, notice) = Database::open(Path::new(&path), &key)?;
        Ok(Arc::new(Self {
            database: Mutex::new(Some(database)),
            journal_repaired: notice.journal_repaired,
        }))
    }

    /// Finishes a first launch that stopped before its library was selected: creates the library
    /// with the saved key only when none of its files is there, and opens it otherwise (spec 010).
    #[uniffi::constructor]
    pub fn resume(path: String, key: Vec<u8>) -> Result<Arc<Self>, RookError> {
        let key = device_key(key)?;
        let (database, notice) = Database::resume(Path::new(&path), &key)?;
        Ok(Arc::new(Self {
            database: Mutex::new(Some(database)),
            journal_repaired: notice.journal_repaired,
        }))
    }

    /// Whether opening repaired a journal left by an interrupted save, so Swift can say so.
    pub fn journal_repaired(&self) -> bool {
        self.journal_repaired
    }

    #[uniffi::constructor]
    pub fn create_restored_with_id(
        path: String,
        key: Vec<u8>,
        ciphertext: Vec<u8>,
        passphrase: String,
        operation_id: String,
    ) -> Result<Arc<Self>, RookError> {
        let key = device_key(key)?;
        Ok(Arc::new(Self {
            journal_repaired: false,
            database: Mutex::new(Some(Database::create_restored_with_id(
                Path::new(&path),
                &key,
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
                        measure: exercise.measure.map(Into::into),
                        target_seconds: exercise.target_seconds,
                        target_distance: exercise.target_distance,
                        distance_unit: exercise.distance_unit.map(Into::into),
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

    /// Adds an independent copy directly after the original.
    pub fn duplicate_routine(&self, id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.duplicate_routine(&id)?;
            snapshot(database)
        })
    }

    /// Moves a routine to a folder or to none. `to_index` counts positions
    /// after the routine is taken out; without one it goes to the end.
    pub fn move_routine(
        &self,
        id: String,
        folder_id: Option<String>,
        to_index: Option<u32>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            let to_index = to_index.map(|index| index as usize);
            database.move_routine(&id, folder_id.as_deref(), to_index)?;
            snapshot(database)
        })
    }

    /// Adds a folder at the end and moves `routine_id` into it when given.
    pub fn create_routine_folder(
        &self,
        name: String,
        routine_id: Option<String>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.create_routine_folder(&name, routine_id.as_deref())?;
            snapshot(database)
        })
    }

    pub fn rename_routine_folder(&self, id: String, name: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.rename_routine_folder(&id, &name)?;
            snapshot(database)
        })
    }

    /// Moves a folder with its routines so it ends at `to_index` (zero-based).
    pub fn move_routine_folder(&self, id: String, to_index: u32) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.move_routine_folder(&id, to_index as usize)?;
            snapshot(database)
        })
    }

    /// Deletes a folder, and either its routines too or keeps them at the end
    /// of No folder. Workouts are never changed.
    pub fn delete_routine_folder(
        &self,
        id: String,
        delete_routines: bool,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.delete_routine_folder(&id, delete_routines)?;
            snapshot(database)
        })
    }

    pub fn start_workout(&self, routine_id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.start_workout(&routine_id)?;
            snapshot(database)
        })
    }

    /// Starts a workout without a routine; `name` is its title.
    pub fn start_empty_workout(&self, name: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.start_empty_workout(&name)?;
            snapshot(database)
        })
    }

    /// Adds a catalog exercise to the active workout, prefilled from its
    /// previous session.
    pub fn add_workout_exercise(&self, exercise_id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.add_workout_exercise(&exercise_id)?;
            snapshot(database)
        })
    }

    pub fn remove_workout_exercise(
        &self,
        workout_exercise_id: String,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.remove_workout_exercise(&workout_exercise_id)?;
            snapshot(database)
        })
    }

    /// Moves an exercise so it ends at `to_index` (zero-based).
    pub fn move_workout_exercise(
        &self,
        workout_exercise_id: String,
        to_index: u32,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.move_workout_exercise(&workout_exercise_id, to_index as usize)?;
            snapshot(database)
        })
    }

    /// Moves a set within its exercise so it ends at `to_index` (zero-based).
    pub fn move_set(&self, set_id: String, to_index: u32) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.move_set(&set_id, to_index as usize)?;
            snapshot(database)
        })
    }

    /// Saves a finished workout as a new routine; the workout is unchanged.
    pub fn save_workout_as_routine(
        &self,
        workout_id: String,
        name: String,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.save_workout_as_routine(&workout_id, &name)?;
            snapshot(database)
        })
    }

    /// Applies changed fields only; untouched fields are never re-entered.
    pub fn update_set(
        &self,
        set_id: String,
        patch: SetPatch,
        completed: Option<bool>,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.update_set(&set_id, patch.into(), completed)?;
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

    /// Shortens (negative) or extends the running rest.
    pub fn adjust_rest(&self, delta_seconds: i32) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.adjust_rest(delta_seconds)?;
            snapshot(database)
        })
    }

    pub fn start_rest(&self) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.start_rest()?;
            snapshot(database)
        })
    }

    /// Sets a workout row's rest and remembers it for that exercise.
    pub fn set_exercise_rest(
        &self,
        workout_exercise_id: String,
        seconds: u32,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.set_exercise_rest(&workout_exercise_id, seconds)?;
            snapshot(database)
        })
    }

    pub fn pause_workout(&self) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.pause_workout()?;
            snapshot(database)
        })
    }

    pub fn resume_workout(&self) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.resume_workout()?;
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

    /// Starts editing a completed workout; writes nothing.
    pub fn begin_history_edit(&self, workout_id: String) -> Result<Arc<HistoryEdit>, RookError> {
        self.with_database(|database| {
            Ok(Arc::new(HistoryEdit {
                edit: Mutex::new(database.begin_history_edit(&workout_id)?),
            }))
        })
    }

    /// Saves an edit if the stored workout is unchanged since it began;
    /// otherwise fails with `Conflict` and changes nothing.
    pub fn save_history_edit(&self, edit: Arc<HistoryEdit>) -> Result<Snapshot, RookError> {
        let edit = edit.edit.lock().map_err(|_| RookError::Operation {
            message: "The edit failed. Close the editor and try again.".into(),
        })?;
        self.with_database(|database| {
            database.save_history_edit(&edit)?;
            snapshot(database)
        })
    }

    pub fn delete_workout(&self, id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.delete_workout(&id)?;
            snapshot(database)
        })
    }

    /// Changes only the preferences set in `patch`.
    pub fn update_preferences(&self, patch: PreferencesPatch) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.update_preferences(patch.into())?;
            snapshot(database)
        })
    }

    /// Replaces one unit's plates and bars (spec 003).
    pub fn replace_plate_inventory(
        &self,
        unit: WeightUnit,
        inventory: PlateInventory,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.replace_plate_inventory(unit.into(), inventory.into())?;
            snapshot(database)
        })
    }

    /// Remembers the bar an exercise uses in `unit`; the default clears it.
    pub fn choose_exercise_bar(
        &self,
        exercise_id: String,
        unit: WeightUnit,
        bar_id: String,
    ) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.choose_exercise_bar(&exercise_id, unit.into(), &bar_id)?;
            snapshot(database)
        })
    }

    /// Adds or redoes the warm-ups for an active-workout row (spec 004).
    pub fn add_warmups(&self, workout_exercise_id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.add_warmups(&workout_exercise_id)?;
            snapshot(database)
        })
    }

    /// Replaces the warm-up scheme; an invalid scheme changes nothing.
    pub fn replace_warmup_scheme(&self, scheme: WarmupScheme) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.replace_warmup_scheme(scheme.into())?;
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

    /// The archive as unencrypted JSON. Call only after the lifter confirms the warning.
    pub fn export_archive_json(&self) -> Result<Vec<u8>, RookError> {
        self.with_database(|database| Ok(database.export_archive_json()?))
    }

    /// Completed sets as unencrypted Strong-compatible CSV. Call only after the lifter
    /// confirms the warning.
    /// Previews importing a Strong or Hevy CSV; writes nothing (spec 012, FR-002, FR-003; spec 014).
    pub fn preview_import(
        &self,
        file: Vec<u8>,
        choices: ImportChoices,
        zone: Vec<ZoneSpan>,
    ) -> Result<ImportPreview, RookError> {
        let zone: Vec<core::export::ZoneSpan> = zone.into_iter().map(Into::into).collect();
        let choices = choices.into();
        self.with_database(|database| Ok(database.preview_import(&file, &choices, &zone)?.into()))
    }

    /// Imports the previewed file in one transaction if the library hasn't changed since
    /// (spec 012, research R10).
    pub fn import_workouts(
        &self,
        file: Vec<u8>,
        choices: ImportChoices,
        zone: Vec<ZoneSpan>,
        fingerprint: String,
    ) -> Result<ImportResult, RookError> {
        let zone: Vec<core::export::ZoneSpan> = zone.into_iter().map(Into::into).collect();
        let choices = choices.into();
        self.with_database(|database| {
            let summary = database.import_workouts(&file, &choices, &zone, &fingerprint)?;
            Ok(ImportResult {
                batch_id: summary.batch_id,
                workouts: summary.workouts,
                sets: summary.sets,
                exercises_created: summary.exercises_created,
                snapshot: snapshot(database)?,
            })
        })
    }

    /// Finished workouts that arrived after `since_ms`, or every finished workout with none
    /// (spec 015, research R2).
    pub fn workouts_since(&self, since_ms: Option<i64>) -> Result<u32, RookError> {
        self.with_database(|database| {
            Ok(core::reminders::workouts_since(
                &database.archive()?,
                since_ms,
            ))
        })
    }

    /// Every import, newest first.
    pub fn import_batches(&self) -> Result<Vec<ImportBatchSummary>, RookError> {
        self.with_database(|database| {
            Ok(database
                .import_batches()?
                .into_iter()
                .map(Into::into)
                .collect())
        })
    }

    /// What removing an import would delete and keep; writes nothing.
    pub fn preview_batch_removal(
        &self,
        batch_id: String,
    ) -> Result<BatchRemovalPreview, RookError> {
        self.with_database(|database| {
            let preview = database.preview_batch_removal(&batch_id)?;
            Ok(BatchRemovalPreview {
                workouts: preview.workouts,
                edited: preview.edited,
                exercises_removed: preview.exercises_removed,
                exercises_kept: preview.exercises_kept,
            })
        })
    }

    /// Removes an import in one transaction (spec 012, FR-013, FR-014).
    pub fn remove_import_batch(&self, batch_id: String) -> Result<Snapshot, RookError> {
        self.with_database(|database| {
            database.remove_import_batch(&batch_id)?;
            snapshot(database)
        })
    }

    pub fn export_strong_csv(
        &self,
        unit: CsvUnit,
        zone: Vec<ZoneSpan>,
    ) -> Result<Vec<u8>, RookError> {
        let zone: Vec<core::export::ZoneSpan> = zone.into_iter().map(Into::into).collect();
        self.with_database(|database| {
            Ok(database.export_strong_csv(unit.into(), &zone)?.into_bytes())
        })
    }
}

#[uniffi::export]
pub fn validate_backup(ciphertext: Vec<u8>, passphrase: String) -> Result<(), RookError> {
    rook_db::decrypt_backup(&ciphertext, passphrase)?;
    Ok(())
}

/// Workout time excluding pauses, up to `now_ms` or the finish; the one
/// duration rule the active clock and history share.
#[uniffi::export]
pub fn active_ms(
    started_ms: i64,
    finished_ms: Option<i64>,
    pauses: Vec<Pause>,
    now_ms: i64,
) -> i64 {
    let pauses: Vec<core::Pause> = pauses.into_iter().map(Into::into).collect();
    core::active_ms(started_ms, finished_ms, &pauses, now_ms)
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
    // Search runs on core types; keep each exercise's resolved distance unit.
    let units: HashMap<String, DistanceUnit> = exercises
        .iter()
        .map(|exercise| (exercise.id.clone(), exercise.default_distance_unit))
        .collect();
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
    Ok(results
        .into_iter()
        .cloned()
        .map(|exercise| {
            let unit = units.get(&exercise.id).copied();
            let mut exercise = Exercise::from(exercise);
            if let Some(unit) = unit {
                exercise.default_distance_unit = unit;
            }
            exercise
        })
        .collect())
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

/// A load in its entered unit, rounded to two decimals (signed for assistance).
#[uniffi::export]
pub fn display_load(weight_kg: f64, unit: WeightUnit) -> f64 {
    core::display_load(weight_kg, unit.into())
}

/// A distance in its entered unit, rounded to two decimals.
#[uniffi::export]
pub fn display_distance(metres: f64, unit: DistanceUnit) -> f64 {
    core::display_distance(metres, unit.into())
}

/// Parses `s`, `m:ss`, or `h:mm:ss`.
#[uniffi::export]
pub fn parse_duration(text: String) -> Result<u32, RookError> {
    core::parse_duration(&text).map_err(|error| RookError::Operation {
        message: error.to_string(),
    })
}

#[uniffi::export]
pub fn format_duration(seconds: u32) -> String {
    core::format_duration(seconds)
}

/// Plates per side for `target` on a `bar_weight` bar, in the plates' unit.
/// Pure and bounded; no storage access (spec 003).
#[uniffi::export]
pub fn plate_loading(
    target: f64,
    bar_weight: f64,
    plates: Vec<PlateCount>,
) -> Result<PlateLoading, RookError> {
    let plates: Vec<core::PlateCount> = plates.into_iter().map(Into::into).collect();
    core::plate_loading(target, bar_weight, &plates)
        .map(Into::into)
        .map_err(invalid)
}

/// Whether a row with this performed measure and equipment offers plates (D1).
#[uniffi::export]
pub fn offers_plate_calculator(measure: MeasureType, equipment: Option<Equipment>) -> bool {
    core::offers_plate_calculator(measure.into(), equipment.map(Into::into))
}

/// The bar an exercise uses in `unit`: its remembered bar, otherwise the default.
#[uniffi::export]
pub fn plate_bar(
    plates: PlateSettings,
    exercise_id: String,
    unit: WeightUnit,
) -> Result<Bar, RookError> {
    let plates = core::PlateSettings::from(plates);
    let unit = core::WeightUnit::from(unit);
    plates.inventory(unit).validate().map_err(invalid)?;
    plates
        .bar_for(&exercise_id, unit)
        .cloned()
        .map(Into::into)
        .ok_or_else(|| invalid(core::ValidationError("Add a bar first.".into())))
}

#[uniffi::export]
pub fn default_plate_settings() -> PlateSettings {
    core::PlateSettings::default().into()
}

/// The target warm-ups would lead to for these displayed loads (spec 004, R3);
/// nil when no set other than a warm-up has a weight.
#[uniffi::export]
pub fn warmup_target(sets: Vec<WarmupSource>) -> Option<WarmupTarget> {
    let sources = sets
        .into_iter()
        .filter(|set| set.weight.is_finite())
        .map(|set| {
            let unit = core::WeightUnit::from(set.unit);
            core::WarmupSource {
                weight_kg: unit.to_kg(set.weight),
                unit: Some(unit),
                kind: set.kind.into(),
            }
        });
    // Every source carries its unit, so the fallback unit is never used.
    core::warmup_target(sources, core::WeightUnit::Kg).map(|target| WarmupTarget {
        value: target.value,
        unit: target.unit.into(),
    })
}

/// Epley estimated 1RM for 1–12 reps and a positive weight, else nil (spec 005).
#[uniffi::export]
pub fn estimated_one_rep_max(weight_kg: f64, reps: u32) -> Option<f64> {
    core::estimated_one_rep_max(weight_kg, reps)
}

#[uniffi::export]
pub fn default_warmup_scheme() -> WarmupScheme {
    core::WarmupScheme::default().into()
}

#[uniffi::export]
pub fn canonical_weight(weight: f64, unit: WeightUnit) -> Result<f64, RookError> {
    let kg = core::WeightUnit::from(unit).to_kg(weight);
    core::validate_values(kg, 1).map_err(|error| RookError::Operation {
        message: error.to_string(),
    })?;
    Ok(kg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_lease_removes_its_library_once() {
        let directory = tempfile::tempdir().expect("directory");
        let folder = directory.path().join("library");
        std::fs::create_dir(&folder).expect("folder");
        let path = folder.join("rook.sqlite").to_string_lossy().into_owned();
        RookEngine::create(path.clone(), vec![7; 32])
            .expect("engine")
            .close()
            .expect("closed");
        let lease = LibraryLease::exclusive(path.clone()).expect("lease");
        assert_eq!(
            lease.remove_library().expect("removed"),
            LibraryRemoval {
                library: true,
                folder_removed: true
            }
        );
        assert!(!folder.exists());
        assert!(
            matches!(lease.remove_library(), Err(RookError::Storage { .. })),
            "the lease is used up"
        );
    }

    #[test]
    fn a_held_library_lease_keeps_the_engine_out_until_released() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("rook.sqlite");
        let path = path.to_string_lossy().into_owned();
        let engine = RookEngine::create(path.clone(), vec![7; 32]).expect("engine");
        engine.close().expect("closed");
        let contents = library_folder_contents(path.clone()).expect("listed");
        assert!(contents.lease && contents.unexpected.is_empty());
        let lease = LibraryLease::exclusive(path.clone()).expect("lease");
        // One process holds a library's lease once: the engine waits out the lease's three seconds.
        assert!(matches!(
            RookEngine::open(path.clone(), vec![7; 32]),
            Err(RookError::Library {
                refusal: LibraryRefusal::Busy,
                ..
            })
        ));
        lease.release();
        assert!(
            matches!(lease.remove_library(), Err(RookError::Storage { .. })),
            "a released lease removes nothing"
        );
        RookEngine::open(path.clone(), vec![7; 32]).expect("free once released");
        let missing = directory.path().join("missing").join("rook.sqlite");
        assert!(matches!(
            LibraryLease::exclusive(missing.to_string_lossy().into_owned()),
            Err(RookError::Library {
                refusal: LibraryRefusal::NotFound,
                ..
            })
        ));
    }

    #[test]
    fn exports_cross_the_boundary_with_typed_errors() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("synthetic.sqlite");
        let engine =
            RookEngine::create(path.to_string_lossy().into_owned(), vec![7; 32]).expect("engine");
        let utc = vec![ZoneSpan {
            from_ms: 0,
            offset_seconds: 0,
        }];
        assert!(matches!(
            engine.export_strong_csv(CsvUnit::Kilograms, utc),
            Err(RookError::NothingToExport { .. })
        ));
        assert!(matches!(
            engine.export_strong_csv(CsvUnit::Pounds, Vec::new()),
            Err(RookError::Operation { .. })
        ));
        let json = String::from_utf8(engine.export_archive_json().expect("json")).expect("utf-8");
        assert!(json.starts_with(&format!("{{\n  \"version\": {},", core::ARCHIVE_VERSION)));
        assert!(json.contains("\"workouts\": []"));
    }

    /// Spec 015: the reminder rules cross the boundary.
    #[test]
    fn backup_reminder_rules_cross_the_boundary() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("reminders.sqlite");
        let engine =
            RookEngine::create(path.to_string_lossy().into_owned(), vec![9; 32]).expect("engine");
        assert_eq!(engine.workouts_since(None).expect("count"), 0);
        assert_eq!(engine.workouts_since(Some(0)).expect("count"), 0);
        assert_eq!(backup_reminder_due(0, BackupCadence::Monthly, 0, 1), None);
        assert_eq!(
            backup_reminder_due(0, BackupCadence::Weekly, 1, 1),
            Some(7 * 86_400_000)
        );
    }

    /// Spec 014, T016: a Hevy file crosses the boundary with its source and stated units.
    #[test]
    fn hevy_imports_cross_the_boundary_with_their_source_and_units() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("hevy.sqlite");
        let engine =
            RookEngine::create(path.to_string_lossy().into_owned(), vec![9; 32]).expect("engine");
        let utc = vec![ZoneSpan {
            from_ms: 0,
            offset_seconds: 0,
        }];
        let file = include_bytes!("../../rook-core/tests/fixtures/hevy/kg-km.csv").to_vec();
        let choices = ImportChoices {
            unit: None,
            targets: Vec::new(),
        };
        let preview = engine
            .preview_import(file.clone(), choices.clone(), utc.clone())
            .expect("preview");
        assert_eq!(preview.source, ImportSource::Hevy);
        assert_eq!(preview.layout_name, "Hevy");
        assert!(matches!(
            preview.units,
            FileUnits::Stated {
                weight: Some(WeightUnit::Kg),
                distance: Some(DistanceUnit::Km),
            }
        ));
        assert_eq!(
            (preview.other_source, preview.other_source_workouts.len()),
            (0, 0)
        );
        let result = engine
            .import_workouts(file, choices, utc, preview.fingerprint)
            .expect("import");
        assert_eq!(result.workouts, 4);
        let batches = engine.import_batches().expect("batches");
        assert_eq!(batches[0].source, ImportSource::Hevy);
    }

    #[test]
    fn strong_imports_cross_the_boundary_with_typed_errors() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("import.sqlite");
        let engine =
            RookEngine::create(path.to_string_lossy().into_owned(), vec![9; 32]).expect("engine");
        let utc = vec![ZoneSpan {
            from_ms: 0,
            offset_seconds: 0,
        }];
        let file = include_bytes!("../../rook-core/tests/fixtures/strong/no-unit.csv").to_vec();
        let choices = ImportChoices {
            unit: Some(CsvUnit::Kilograms),
            targets: Vec::new(),
        };
        let preview = engine
            .preview_import(file.clone(), choices.clone(), utc.clone())
            .expect("preview");
        assert!(matches!(preview.units, FileUnits::Unstated));
        assert_eq!((preview.new_workouts, preview.new_sets), (2, 8));
        let result = engine
            .import_workouts(
                file.clone(),
                choices.clone(),
                utc.clone(),
                preview.fingerprint,
            )
            .expect("import");
        assert_eq!(result.workouts, 2);
        assert_eq!(result.snapshot.history.len(), 2);
        let again = engine
            .preview_import(file.clone(), choices.clone(), utc.clone())
            .expect("preview");
        assert!(matches!(
            engine.import_workouts(file, choices.clone(), utc.clone(), again.fingerprint),
            Err(RookError::NothingToImport { .. })
        ));
        assert!(matches!(
            engine.preview_import(Vec::new(), choices, utc),
            Err(RookError::ImportRefused { .. })
        ));
        let batches = engine.import_batches().expect("batches");
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].source, ImportSource::Strong);
        let removal = engine
            .preview_batch_removal(batches[0].id.clone())
            .expect("removal");
        assert_eq!((removal.workouts, removal.exercises_removed), (2, 1));
        let snapshot = engine
            .remove_import_batch(batches[0].id.clone())
            .expect("remove");
        assert!(snapshot.history.is_empty());
        assert!(matches!(
            engine.preview_batch_removal(batches[0].id.clone()),
            Err(RookError::Operation { .. })
        ));
    }

    fn plan(exercise_id: &str, name: &str, sets: u32) -> ExerciseDraft {
        ExerciseDraft {
            id: None,
            exercise_id: Some(exercise_id.into()),
            name: name.into(),
            sets,
            reps: 5,
            weight_kg: 60.0,
            rest_seconds: 90,
            measure: Some(MeasureType::WeightReps),
            target_seconds: None,
            target_distance: None,
            distance_unit: None,
        }
    }

    #[test]
    fn routines_are_listed_in_arranged_order_with_their_folders() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("synthetic.sqlite");
        let engine =
            RookEngine::create(path.to_string_lossy().into_owned(), vec![7; 32]).expect("engine");
        let mut ids = Vec::new();
        for name in ["C", "B", "A"] {
            let bench = plan("rook:barbell-bench-press", "Bench", 1);
            let snapshot = engine
                .save_routine(None, name.into(), vec![bench])
                .expect("routine");
            ids.push(snapshot.routines.last().expect("last").id.clone());
        }
        engine
            .create_routine_folder("Empty".into(), None)
            .expect("empty folder");
        let snapshot = engine
            .create_routine_folder("Block".into(), Some(ids[2].clone()))
            .expect("folder");
        let names: Vec<_> = snapshot.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Empty", "Block"]);
        let block = snapshot.folders[1].id.as_str();
        let listed: Vec<_> = snapshot
            .routines
            .iter()
            .map(|routine| (routine.name.as_str(), routine.folder_id.as_deref()))
            .collect();
        assert_eq!(listed, [("A", Some(block)), ("C", None), ("B", None)]);
    }

    #[test]
    fn previous_values_and_prefill_follow_the_exercise_across_routines() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("synthetic.sqlite");
        let engine =
            RookEngine::create(path.to_string_lossy().into_owned(), vec![7; 32]).expect("engine");
        let bench = "rook:barbell-bench-press";
        engine
            .save_routine(None, "Synthetic A".into(), vec![plan(bench, "Bench", 1)])
            .expect("routine A");
        let snapshot = engine
            .save_routine(
                None,
                "Synthetic B".into(),
                vec![
                    plan("rook:seated-cable-row", "Row", 1),
                    plan(bench, "Bench", 2),
                ],
            )
            .expect("routine B");
        let (first, second) = (
            snapshot.routines[0].id.clone(),
            snapshot.routines[1].id.clone(),
        );

        let active = engine
            .start_workout(first)
            .expect("start A")
            .active
            .expect("active A");
        let set = active.exercises[0].sets[0].id.clone();
        let entered = SetPatch {
            reps: Some(7),
            seconds: None,
            load: Some(LoadPatch::Set {
                value: 100.0,
                unit: WeightUnit::Lb,
            }),
            distance: None,
        };
        engine.update_set(set, entered, Some(true)).expect("log");
        engine.finish_workout().expect("finish A");

        let active = engine
            .start_workout(second)
            .expect("start B")
            .active
            .expect("active B");
        assert!(
            active.exercises[0].sets[0].previous.is_none(),
            "the row was never performed"
        );
        let sets = &active.exercises[1].sets;
        let previous = sets[0].previous.as_ref().expect("previous from routine A");
        assert_eq!(previous.reps, 7);
        assert!(
            matches!(previous.weight_unit, Some(WeightUnit::Lb)),
            "entered unit kept"
        );
        assert_eq!(display_load(previous.weight_kg, WeightUnit::Lb), 100.0);
        assert_eq!(
            (sets[0].reps, sets[0].weight_kg),
            (7, previous.weight_kg),
            "prefilled"
        );
        assert!(matches!(sets[0].weight_unit, Some(WeightUnit::Lb)));
        assert!(
            sets.iter().all(|set| !set.completed),
            "prefill never completes a set"
        );
        assert!(sets[1].previous.is_none(), "no second set last time");
        assert_eq!(sets[1].reps, 5, "the plan fills positions without history");

        let edit = SetPatch {
            reps: Some(9),
            seconds: None,
            load: None,
            distance: None,
        };
        let active = engine
            .update_set(sets[0].id.clone(), edit, None)
            .expect("edit")
            .active
            .expect("active");
        let set = &active.exercises[1].sets[0];
        assert_eq!(set.reps, 9, "prefilled values stay editable");
        assert!(!set.completed);
        assert_eq!(set.previous.as_ref().map(|previous| previous.reps), Some(7));
        engine.close().expect("close");
    }
    #[test]
    fn generated_warm_ups_have_no_previous_and_working_sets_match_working_sets() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("synthetic.sqlite");
        let engine =
            RookEngine::create(path.to_string_lossy().into_owned(), vec![7; 32]).expect("engine");
        let squat = "rook:barbell-back-squat";
        let routine = engine
            .save_routine(
                None,
                "Synthetic".into(),
                vec![plan(squat, "Barbell back squat", 2)],
            )
            .expect("routine")
            .routines[0]
            .id
            .clone();
        let active = engine
            .start_workout(routine.clone())
            .expect("start")
            .active
            .expect("active");
        let row = active.exercises[0].id.clone();
        for set in &active.exercises[0].sets {
            let patch = SetPatch {
                reps: Some(5),
                seconds: None,
                load: Some(LoadPatch::Set {
                    value: 140.0,
                    unit: WeightUnit::Kg,
                }),
                distance: None,
            };
            engine
                .update_set(set.id.clone(), patch, None)
                .expect("weight");
        }
        let target = warmup_target(vec![WarmupSource {
            weight: 140.0,
            unit: WeightUnit::Kg,
            kind: SetKind::Working,
        }])
        .expect("target");
        assert_eq!(target.value, 140.0);
        let active = engine
            .add_warmups(row)
            .expect("warm-ups")
            .active
            .expect("active");
        assert_eq!(active.exercises[0].sets.len(), 6);
        for set in &active.exercises[0].sets {
            engine
                .set_completed(set.id.clone(), true)
                .expect("complete");
        }
        engine.skip_rest().expect("skip");
        engine.finish_workout().expect("finish");

        let active = engine
            .start_workout(routine)
            .expect("next")
            .active
            .expect("active");
        let row = active.exercises[0].id.clone();
        let sets = &active.exercises[0].sets;
        assert_eq!(sets.len(), 2, "generated warm-ups aren't carried forward");
        assert!(sets.iter().all(|set| !set.generated
            && matches!(set.kind, SetKind::Working)
            && set.weight_kg == 140.0));
        let active = engine
            .add_warmups(row)
            .expect("warm-ups again")
            .active
            .expect("active");
        let sets = &active.exercises[0].sets;
        assert!(
            sets[..4]
                .iter()
                .all(|set| set.generated && set.previous.is_none())
        );
        let previous: Vec<f64> = sets[4..]
            .iter()
            .map(|set| set.previous.as_ref().expect("previous").weight_kg)
            .collect();
        assert_eq!(previous, [140.0, 140.0], "working sets match working sets");
        engine.close().expect("close");
    }
}
