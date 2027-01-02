mod library;
#[cfg(test)]
mod shared_checks;

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use age::secrecy::SecretString;
use kafkade_store::{KeyCheckState, Lease, Repair};
use rook_core::export::{CsvUnit, ExportError, ZoneSpan, strong_csv};
use rook_core::import::{
    ImportBatchSummary, ImportChoices, ImportError, ImportPreview, ImportSummary, batch_summaries,
    plan_batch_removal, plan_import,
};
use rook_core::{
    ARCHIVE_VERSION, Archive, Effort, Exercise, ExerciseDraft, ExerciseInput, HistoryEdit,
    ImportBatch, MAX_EXERCISE_NOTE_CHARS, MAX_SET_NOTE_CHARS, MAX_SETS, MAX_WORKOUT_NOTE_CHARS,
    MergePreview, PlateInventory, PreferencesPatch, Routine, RoutineLayout, SetKind, SetPatch,
    Settings, ValidationError, WarmupScheme, WeightUnit, Workout, WorkoutSet, apply_patch, catalog,
    clean_note, copy_values, create_user_exercise, edit_user_exercise, fill_entered_units,
    merge_exercises, merge_preview, migrate_v1, reset_targets_for, set_user_exercise_archived, v1,
    validate_id,
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use thiserror::Error;
use zeroize::Zeroizing;

pub use kafkade_crypt::DatabaseKey;
pub use library::{
    LibraryFolderContents, LibraryLease, LibraryRefusal, LibraryRemoval, OpenNotice, device_key,
    library_folder_contents, new_device_key, new_library_id,
};

pub const MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;

/// What removing an import would delete and keep (spec 012, research R11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchRemovalPreview {
    pub workouts: u32,
    pub edited: u32,
    pub exercises_removed: u32,
    pub exercises_kept: u32,
}
/// Wall-clock milliseconds since the Unix epoch, negative for pre-epoch clocks.
fn now_ms() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX),
        Err(error) => i64::try_from(error.duration().as_millis()).map_or(i64::MIN, |ms| -ms),
    }
}

#[derive(Debug, Error)]
pub enum DataError {
    #[error("{0}")]
    Invalid(#[from] ValidationError),
    #[error("Storage could not complete the operation: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("The stored record or backup format is invalid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("The backup file could not be read or written: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    State(String),
    #[error("Backup encryption or decryption failed. Check the passphrase and file integrity.")]
    Crypto,
    #[error("{0}")]
    Backup(String),
    #[error("{0}")]
    ExistingStore(String),
    /// The stored record changed or was removed since an edit began.
    #[error("{0}")]
    Conflict(String),
    /// No usable library: creating or opening was refused, changing nothing (spec 008).
    #[error("{}", .0.describe())]
    Library(LibraryRefusal),
    /// An unencrypted export had nothing to include (spec 011, FR-014).
    #[error("{0}")]
    NothingToExport(String),
    /// A Strong file that can't be imported at all; nothing changed (spec 012, FR-015, FR-016).
    #[error("{0}")]
    ImportRefused(String),
    /// An import with no new workout; nothing changed (spec 012).
    #[error("{0}")]
    NothingToImport(String),
    /// Removing an obsolete library stopped or couldn't start; what's left never opens, and removing
    /// again finishes (spec 016). The message names the kind of name, never a path.
    #[error("{0}")]
    Removal(String),
}

impl From<ImportError> for DataError {
    fn from(error: ImportError) -> Self {
        let message = error.to_string();
        match error {
            ImportError::Refused(_) => Self::ImportRefused(message),
            ImportError::NothingToImport => Self::NothingToImport(message),
            ImportError::Changed => Self::Conflict(message),
            ImportError::Invalid(_) => Self::State(message),
        }
    }
}

impl From<ExportError> for DataError {
    fn from(error: ExportError) -> Self {
        match error {
            ExportError::NothingToExport => Self::NothingToExport(error.to_string()),
            ExportError::InvalidZone(message) => Self::State(message.into()),
        }
    }
}

impl From<LibraryRefusal> for DataError {
    fn from(refusal: LibraryRefusal) -> Self {
        Self::Library(refusal)
    }
}

/// An open library. It holds the library's lease shared while open, released after the
/// connection closes (spec 013, research R2).
pub struct Database {
    connection: Connection,
    // Boxed so `close`'s error, which hands the database back, stays small: kafkade-store's lease
    // grew in 0.4.1 (spec 016).
    lease: Box<Lease>,
}

impl Database {
    /// Creates a new library at `path` through kafkade-store, which migrates it to rook's last step
    /// under a temporary name before it appears (spec 010). Refuses, changing nothing, if any
    /// library file is already there.
    pub fn create(path: &Path, key: &DatabaseKey) -> Result<Self, DataError> {
        let exclusive = library::exclusive_lease(path)?;
        let connection = Self::create_held(path, key)?;
        Self::share(connection, Box::new(exclusive), path)
    }

    /// Opens an existing library through kafkade-store's safe opening. Opening never creates: every
    /// refusal leaves the files as they were. It inspects first, so a readable library rook won't
    /// accept is refused before anything is touched (spec 010). A journal is repaired only when the
    /// key check matches the key (spec 008, D2), and a missing or mismatched key check is replaced
    /// only after rook's migration set accepts the library.
    pub fn open(path: &Path, key: &DatabaseKey) -> Result<(Self, OpenNotice), DataError> {
        let exclusive = library::exclusive_lease(path)?;
        let (connection, notice) = Self::open_held(path, key)?;
        Ok((Self::share(connection, Box::new(exclusive), path)?, notice))
    }

    /// Finishes a first launch that stopped before its library was selected (spec 010, D1): creates
    /// the library, reusing the key saved for it, only when none of its files is there, and opens it
    /// otherwise. A creation's leftovers don't count; creating removes them.
    pub fn resume(path: &Path, key: &DatabaseKey) -> Result<(Self, OpenNotice), DataError> {
        let exclusive = library::exclusive_lease(path)?;
        let app = library::app_id()?;
        let inspection = kafkade_store::inspect(path, key, &app, library::PROVIDER)
            .map_err(LibraryRefusal::from)?;
        let (connection, notice) = if inspection.present.any_library_file() {
            Self::open_held(path, key)?
        } else {
            (Self::create_held(path, key)?, OpenNotice::default())
        };
        Ok((Self::share(connection, Box::new(exclusive), path)?, notice))
    }

    /// Trades the exclusive lease the decision was made under for the shared lease an open library
    /// holds. The lease has no downgrade, so another process could take it in between; rook is one
    /// process (research R2).
    fn share(
        connection: Connection,
        exclusive: Box<Lease>,
        path: &Path,
    ) -> Result<Self, DataError> {
        drop(exclusive);
        let lease = Box::new(library::shared_lease(path)?);
        Ok(Self { connection, lease })
    }

    /// `create`, under the exclusive lease the caller holds.
    fn create_held(path: &Path, key: &DatabaseKey) -> Result<Connection, DataError> {
        let app = library::app_id()?;
        let mut library = kafkade_store::create(
            path,
            key,
            &app,
            library::PROVIDER,
            &library::MIGRATIONS,
            library::MIGRATIONS.last_step(),
        )
        .map_err(LibraryRefusal::from)?;
        Self::prepare(&mut library)?;
        Ok(library.into_connection())
    }

    /// `open`, under the exclusive lease the caller holds.
    fn open_held(path: &Path, key: &DatabaseKey) -> Result<(Connection, OpenNotice), DataError> {
        let app = library::app_id()?;
        let inspection = kafkade_store::inspect(path, key, &app, library::PROVIDER)
            .map_err(LibraryRefusal::from)?;
        if let kafkade_store::Database::Readable(header) = inspection.database {
            let standing = header
                .standing(&library::MIGRATIONS)
                .map_err(LibraryRefusal::from)?;
            library::accept(standing)?;
        }
        let opened = kafkade_store::open(
            path,
            key,
            &app,
            library::PROVIDER,
            Repair::AllowIfKeyCheckMatches,
        )
        .map_err(LibraryRefusal::from)?;
        // Classified again from the header opening read after any rollback, before anything else is
        // written: inspecting can't read a header behind a hot journal (vault format L29, L30).
        // kafkade-store creates a library only once it is migrated, so one with no rook migrations
        // was never finished (spec 010, D2).
        let standing = opened
            .header
            .standing(&library::MIGRATIONS)
            .map_err(LibraryRefusal::from)?;
        library::accept(standing)?;
        let mut notice = OpenNotice {
            journal_repaired: opened.repaired,
            key_check_repaired: false,
        };
        let repair_key_check = opened.key_check == KeyCheckState::NeedsRepair;
        let mut library = opened.library;
        Self::prepare(&mut library)?;
        // Replaced only once rook's schema is in place, so a library that fails to prepare keeps
        // its key check. A failed repair leaves the hint missing until the next open.
        if repair_key_check {
            notice.key_check_repaired = library.repair_key_check(key, &app).is_ok();
        }
        Ok((library.into_connection(), notice))
    }

    /// rook's connection settings, then its migrations, before any temporary table exists.
    fn prepare(connection: &mut Connection) -> Result<(), DataError> {
        // The shared interruption checks stop rook's own connection at its SQLite steps (spec 009).
        #[cfg(test)]
        if shared_checks::TICKS.load(std::sync::atomic::Ordering::Relaxed) {
            connection.progress_handler(
                1,
                Some(|| {
                    kafkade_testkit::interrupt::tick();
                    false
                }),
            )?;
        }
        connection.busy_timeout(Duration::from_secs(3))?;
        // Temporary storage is kafkade-store's: it keeps it in memory, and apps must not change it.
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = DELETE;
             PRAGMA synchronous = FULL;",
        )?;
        library::MIGRATIONS
            .migrate(connection)
            .map_err(LibraryRefusal::from)?;
        read_receipt(connection)?;
        Ok(())
    }

    pub fn restore_receipt(&self) -> Result<Option<String>, DataError> {
        read_receipt(&self.connection)
    }

    /// Closes the connection, then releases the lease.
    pub fn close(self) -> Result<(), (Self, DataError)> {
        let Self { connection, lease } = self;
        connection
            .close()
            .map_err(|(connection, error)| (Self { connection, lease }, DataError::Sql(error)))
    }

    pub fn archive(&self) -> Result<Archive, DataError> {
        read_archive(&self.connection)
    }

    /// Writes one user exercise after `change` derives it from the stored state
    /// read inside the same write transaction.
    fn write_exercise(
        &mut self,
        change: impl FnOnce(&Archive) -> Result<Exercise, ValidationError>,
    ) -> Result<String, DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        let exercise = change(&state)?;
        state.exercises.retain(|item| item.id != exercise.id);
        state.exercises.push(exercise.clone());
        // A changed measure resets routine targets written for the old one.
        let before = state.routines.clone();
        reset_targets_for(&mut state, &exercise.id, exercise.measure);
        state.validate()?;
        transaction.execute(
            "INSERT INTO exercises (id, body) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
            params![exercise.id, serde_json::to_string(&exercise)?],
        )?;
        for routine in state
            .routines
            .iter()
            .filter(|routine| !before.contains(routine))
        {
            transaction.execute(
                "UPDATE routines SET body = ?2 WHERE id = ?1",
                params![routine.id, serde_json::to_string(routine)?],
            )?;
        }
        transaction.commit()?;
        Ok(exercise.id)
    }

    pub fn create_exercise(&mut self, input: ExerciseInput) -> Result<String, DataError> {
        self.write_exercise(|state| create_user_exercise(&state.exercises, input))
    }

    pub fn update_exercise(&mut self, id: &str, input: ExerciseInput) -> Result<(), DataError> {
        self.write_exercise(|state| edit_user_exercise(&state.exercises, id, input))
            .map(|_| ())
    }

    pub fn set_exercise_archived(&mut self, id: &str, archived: bool) -> Result<(), DataError> {
        self.write_exercise(|state| set_user_exercise_archived(&state.exercises, id, archived))
            .map(|_| ())
    }

    pub fn merge_preview(
        &self,
        sources: &[String],
        target: &str,
    ) -> Result<MergePreview, DataError> {
        Ok(merge_preview(&self.archive()?, sources, target)?)
    }

    /// Merges in one transaction after re-checking the preview fingerprint
    /// against the state read inside it.
    pub fn merge_exercises(
        &mut self,
        sources: &[String],
        target: &str,
        fingerprint: &str,
    ) -> Result<(), DataError> {
        self.merge_exercises_observed(sources, target, fingerprint, || Ok(()))
    }

    fn merge_exercises_observed(
        &mut self,
        sources: &[String],
        target: &str,
        fingerprint: &str,
        before_commit: impl FnOnce() -> Result<(), DataError>,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let merged = merge_exercises(&read_archive(&transaction)?, sources, target, fingerprint)?;
        for source in sources {
            transaction.execute("DELETE FROM exercises WHERE id = ?1", [source])?;
        }
        write_records(&transaction, &merged)?;
        write_settings(&transaction, &merged.settings)?;
        before_commit()?;
        transaction.commit()?;
        Ok(())
    }

    pub fn save_routine(
        &mut self,
        id: Option<String>,
        name: String,
        exercises: Vec<ExerciseDraft>,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        let is_new = id.is_none();
        if let Some(id) = &id {
            let previous = state
                .routines
                .iter()
                .find(|routine| &routine.id == id)
                .ok_or_else(|| DataError::State("The routine no longer exists.".into()))?;
            for exercise in &exercises {
                if let Some(exercise_id) = &exercise.id
                    && !previous
                        .exercises
                        .iter()
                        .any(|item| &item.id == exercise_id)
                {
                    return Err(DataError::State(
                        "An exercise identifier does not belong to this routine.".into(),
                    ));
                }
            }
        } else if exercises.iter().any(|exercise| exercise.id.is_some()) {
            return Err(DataError::State(
                "New routines must use new exercise identifiers.".into(),
            ));
        }
        // An archived user exercise or retired library entry stays only on a
        // slot that already used it; it is never newly chosen.
        let full_catalog = catalog(&state.exercises)?;
        for exercise in &exercises {
            if let Some(exercise_id) = &exercise.exercise_id
                && full_catalog
                    .iter()
                    .any(|item| &item.id == exercise_id && item.archived)
            {
                let kept = exercise.id.as_ref().is_some_and(|slot| {
                    state
                        .routines
                        .iter()
                        .flat_map(|routine| &routine.exercises)
                        .any(|plan| &plan.id == slot && &plan.exercise_id == exercise_id)
                });
                if !kept {
                    return Err(DataError::State(
                        "Restore the archived exercise before adding it to a routine.".into(),
                    ));
                }
            }
        }
        let (routine, created) =
            Routine::from_draft(id, name, exercises, &full_catalog, &state.settings)?;
        for exercise in &created {
            transaction.execute(
                "INSERT INTO exercises (id, body) VALUES (?1, ?2)",
                params![exercise.id, serde_json::to_string(exercise)?],
            )?;
        }
        transaction.execute(
            "INSERT INTO routines (id, body) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
            params![routine.id, serde_json::to_string(&routine)?],
        )?;
        if is_new {
            state.layout.append(&routine.id);
            write_layout(&transaction, &state.layout)?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn delete_routine(&mut self, id: &str) -> Result<(), DataError> {
        validate_id(id)?;
        self.arrange(|state| {
            state.layout.remove(id)?;
            state.routines.retain(|routine| routine.id != id);
            Ok(())
        })
    }

    /// Copies a routine to directly below it and returns the copy's ID. The
    /// copy may keep an archived exercise, which `save_routine` would refuse
    /// as newly chosen (spec 007).
    pub fn duplicate_routine(&mut self, id: &str) -> Result<String, DataError> {
        self.arrange(|state| {
            let copy = state
                .routines
                .iter()
                .find(|routine| routine.id == id)
                .ok_or_else(|| DataError::State("The routine no longer exists.".into()))?
                .duplicate(&state.routines);
            let copy_id = copy.id.clone();
            state.layout.insert_after(id, &copy_id)?;
            state.routines.push(copy);
            Ok(copy_id)
        })
    }

    /// Moves a routine to a folder, or to none. `to_index` counts positions
    /// after the routine is taken out; without one it goes to the end.
    pub fn move_routine(
        &mut self,
        id: &str,
        folder_id: Option<&str>,
        to_index: Option<usize>,
    ) -> Result<(), DataError> {
        self.arrange(|state| Ok(state.layout.move_routine(id, folder_id, to_index)?))
    }

    /// Adds a folder at the end, moves `routine_id` into it when given, and
    /// returns the folder's ID.
    pub fn create_routine_folder(
        &mut self,
        name: &str,
        routine_id: Option<&str>,
    ) -> Result<String, DataError> {
        self.arrange(|state| Ok(state.layout.create_folder(name, routine_id)?))
    }

    pub fn rename_routine_folder(&mut self, id: &str, name: &str) -> Result<(), DataError> {
        self.arrange(|state| Ok(state.layout.rename_folder(id, name)?))
    }

    pub fn move_routine_folder(&mut self, id: &str, to_index: usize) -> Result<(), DataError> {
        self.arrange(|state| Ok(state.layout.move_folder(id, to_index)?))
    }

    /// Deletes a folder, and either its routines too or keeps them at the end
    /// of No folder. Workouts are never changed (FR-006).
    pub fn delete_routine_folder(
        &mut self,
        id: &str,
        delete_routines: bool,
    ) -> Result<(), DataError> {
        self.delete_routine_folder_observed(id, delete_routines, |_| {})
    }

    fn delete_routine_folder_observed(
        &mut self,
        id: &str,
        delete_routines: bool,
        boundary: impl FnMut(bool),
    ) -> Result<(), DataError> {
        self.arrange_observed(
            |state| {
                let deleted = state.layout.delete_folder(id, delete_routines)?;
                state
                    .routines
                    .retain(|routine| !deleted.contains(&routine.id));
                Ok(())
            },
            boundary,
        )
    }

    fn arrange<T>(
        &mut self,
        change: impl FnOnce(&mut Archive) -> Result<T, DataError>,
    ) -> Result<T, DataError> {
        self.arrange_observed(change, |_| {})
    }

    /// Runs one change to the arrangement in an immediate transaction. `change`
    /// may also add or remove routines, whose rows follow; it must not edit
    /// existing ones. A failed or empty change writes nothing (FR-014).
    fn arrange_observed<T>(
        &mut self,
        change: impl FnOnce(&mut Archive) -> Result<T, DataError>,
        mut boundary: impl FnMut(bool),
    ) -> Result<T, DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        let layout = state.layout.clone();
        let mut removed: HashSet<String> = state
            .routines
            .iter()
            .map(|routine| routine.id.clone())
            .collect();
        let result = change(&mut state)?;
        state.layout.validate(&state.routines)?;
        for routine in &state.routines {
            if !removed.remove(&routine.id) {
                transaction.execute(
                    "INSERT INTO routines (id, body) VALUES (?1, ?2)",
                    params![routine.id, serde_json::to_string(routine)?],
                )?;
            }
        }
        for id in &removed {
            transaction.execute("DELETE FROM routines WHERE id = ?1", [id])?;
        }
        if state.layout != layout {
            write_layout(&transaction, &state.layout)?;
        }
        boundary(false);
        transaction.commit()?;
        boundary(true);
        Ok(result)
    }

    pub fn start_workout(&mut self, routine_id: &str) -> Result<(), DataError> {
        let state = self.archive()?;
        Self::require_no_active(&state)?;
        let routine = state
            .routines
            .iter()
            .find(|routine| routine.id == routine_id)
            .ok_or_else(|| DataError::State("The routine no longer exists.".into()))?;
        let workout = Workout::from_routine(
            routine,
            &catalog(&state.exercises)?,
            &state.workouts,
            &state.settings,
            now_ms(),
        )?;
        self.store_workout(&workout)
    }

    fn require_no_active(state: &Archive) -> Result<(), DataError> {
        if state
            .workouts
            .iter()
            .any(|workout| workout.finished_ms.is_none())
        {
            return Err(DataError::State(
                "Resume or discard the current workout before starting another.".into(),
            ));
        }
        Ok(())
    }

    /// Starts a workout without a routine; `name` is its title.
    pub fn start_empty_workout(&mut self, name: &str) -> Result<(), DataError> {
        Self::require_no_active(&self.archive()?)?;
        self.store_workout(&Workout::empty(name, now_ms())?)
    }

    /// Adds a catalog exercise to the active workout and returns the row ID.
    pub fn add_workout_exercise(&mut self, exercise_id: &str) -> Result<String, DataError> {
        let state = self.archive()?;
        let mut workout = Self::active_in(&state)?;
        let exercise = catalog(&state.exercises)?
            .into_iter()
            .find(|exercise| exercise.id == exercise_id)
            .ok_or_else(|| DataError::State("The exercise no longer exists.".into()))?;
        let id = workout.add_exercise(&exercise, &state.workouts, &state.settings)?;
        self.store_workout(&workout)?;
        Ok(id)
    }

    pub fn remove_workout_exercise(&mut self, workout_exercise_id: &str) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.remove_exercise(workout_exercise_id)?;
        self.store_workout(&workout)
    }

    pub fn move_workout_exercise(
        &mut self,
        workout_exercise_id: &str,
        to_index: usize,
    ) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.move_exercise(workout_exercise_id, to_index)?;
        self.store_workout(&workout)
    }

    pub fn move_set(&mut self, set_id: &str, to_index: usize) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.move_set(set_id, to_index)?;
        self.store_workout(&workout)
    }

    /// Saves a finished workout's performed work as a new routine and returns
    /// its ID. The workout record is unchanged.
    pub fn save_workout_as_routine(
        &mut self,
        workout_id: &str,
        name: &str,
    ) -> Result<String, DataError> {
        validate_id(workout_id)?;
        self.arrange(|state| {
            let workout = state
                .workouts
                .iter()
                .find(|workout| workout.id == workout_id && workout.finished_ms.is_some())
                .ok_or_else(|| {
                    DataError::State("The completed workout no longer exists.".into())
                })?;
            let routine =
                Routine::from_workout(workout, name, &catalog(&state.exercises)?, &state.settings)?;
            let id = routine.id.clone();
            state.layout.append(&id);
            state.routines.push(routine);
            Ok(id)
        })
    }

    fn active_in(state: &Archive) -> Result<Workout, DataError> {
        state
            .workouts
            .iter()
            .find(|workout| workout.finished_ms.is_none())
            .cloned()
            .ok_or_else(|| DataError::State("No active workout. Start a workout first.".into()))
    }

    fn active(&self) -> Result<Workout, DataError> {
        Self::active_in(&self.archive()?)
    }

    fn store_workout(&mut self, workout: &Workout) -> Result<(), DataError> {
        workout.validate()?;
        self.connection.execute(
            "INSERT INTO workouts (id, started_ms, finished_ms, body) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET finished_ms = excluded.finished_ms, body = excluded.body",
            params![
                workout.id,
                workout.started_ms,
                workout.finished_ms,
                serde_json::to_string(workout)?
            ],
        )?;
        Ok(())
    }

    /// Applies entered values (validated for the set's performed measure) and
    /// optionally completion, which starts rest.
    pub fn update_set(
        &mut self,
        set_id: &str,
        patch: SetPatch,
        completed: Option<bool>,
    ) -> Result<(), DataError> {
        let state = self.archive()?;
        let mut workout = Self::active_in(&state)?;
        let mut change = None;
        for exercise in &mut workout.exercises {
            if let Some(set) = exercise.sets.iter_mut().find(|set| set.id == set_id) {
                apply_patch(exercise.measure, set, patch)?;
                let before = set.completed;
                if let Some(value) = completed {
                    set.completed = value;
                }
                change = Some((!before && set.completed, before && !set.completed));
                break;
            }
        }
        let (newly_completed, undone) =
            change.ok_or_else(|| DataError::State("The set no longer exists.".into()))?;
        workout.record_completion(
            set_id,
            newly_completed,
            undone,
            state.settings.auto_start_rest,
            now_ms(),
        );
        self.store_workout(&workout)
    }

    pub fn add_set(&mut self, exercise_id: &str) -> Result<(), DataError> {
        let mut workout = self.active()?;
        let exercise = workout
            .exercises
            .iter_mut()
            .find(|exercise| exercise.id == exercise_id)
            .ok_or_else(|| DataError::State("The exercise no longer exists.".into()))?;
        if exercise.sets.len() >= MAX_SETS as usize {
            return Err(DataError::State(
                "This exercise already has 100 sets.".into(),
            ));
        }
        let previous = exercise
            .sets
            .last()
            .ok_or_else(|| DataError::State("The exercise has no valid sets.".into()))?;
        let mut set = WorkoutSet::new(previous.weight_kg, previous.reps, previous.kind);
        copy_values(previous, &mut set);
        exercise.sets.push(set);
        self.store_workout(&workout)
    }

    fn edit_active_set(
        &mut self,
        set_id: &str,
        change: impl FnOnce(&mut WorkoutSet),
    ) -> Result<(), DataError> {
        let mut workout = self.active()?;
        let set = workout
            .exercises
            .iter_mut()
            .flat_map(|exercise| exercise.sets.iter_mut())
            .find(|set| set.id == set_id)
            .ok_or_else(|| DataError::State("The set no longer exists.".into()))?;
        change(set);
        self.store_workout(&workout)
    }

    /// Changing a set's kind makes a generated warm-up an ordinary set (spec 004, FR-009).
    pub fn set_set_kind(&mut self, set_id: &str, kind: SetKind) -> Result<(), DataError> {
        self.edit_active_set(set_id, |set| {
            if set.kind != kind {
                set.generated = false;
            }
            set.kind = kind;
        })
    }

    pub fn set_set_effort(
        &mut self,
        set_id: &str,
        effort: Option<Effort>,
    ) -> Result<(), DataError> {
        if let Some(effort) = &effort {
            effort.validate()?;
        }
        self.edit_active_set(set_id, |set| set.effort = effort)
    }

    pub fn set_set_note(&mut self, set_id: &str, note: Option<String>) -> Result<(), DataError> {
        let note = clean_note(note, MAX_SET_NOTE_CHARS)?;
        self.edit_active_set(set_id, |set| set.note = note)
    }

    pub fn set_exercise_note(
        &mut self,
        workout_exercise_id: &str,
        note: Option<String>,
    ) -> Result<(), DataError> {
        let note = clean_note(note, MAX_EXERCISE_NOTE_CHARS)?;
        let mut workout = self.active()?;
        let exercise = workout
            .exercises
            .iter_mut()
            .find(|exercise| exercise.id == workout_exercise_id)
            .ok_or_else(|| DataError::State("The exercise no longer exists.".into()))?;
        exercise.note = note;
        self.store_workout(&workout)
    }

    pub fn set_workout_note(&mut self, note: Option<String>) -> Result<(), DataError> {
        let note = clean_note(note, MAX_WORKOUT_NOTE_CHARS)?;
        let mut workout = self.active()?;
        workout.note = note;
        self.store_workout(&workout)
    }

    pub fn set_completed(&mut self, set_id: &str, completed: bool) -> Result<(), DataError> {
        self.update_set(set_id, SetPatch::default(), Some(completed))
    }

    pub fn remove_set(&mut self, set_id: &str) -> Result<(), DataError> {
        let mut workout = self.active()?;
        let exercise = workout
            .exercises
            .iter_mut()
            .find(|exercise| exercise.sets.iter().any(|set| set.id == set_id))
            .ok_or_else(|| DataError::State("The set no longer exists.".into()))?;
        if exercise.sets.len() == 1 {
            return Err(DataError::State(
                "Keep at least one set per exercise.".into(),
            ));
        }
        exercise.sets.retain(|set| set.id != set_id);
        workout.forget_removed_rest_set();
        self.store_workout(&workout)
    }

    /// Shortens or extends the running rest by `delta_seconds`.
    pub fn adjust_rest(&mut self, delta_seconds: i32) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.adjust_rest(delta_seconds, now_ms())?;
        self.store_workout(&workout)
    }

    pub fn skip_rest(&mut self) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.skip_rest();
        self.store_workout(&workout)
    }

    /// Starts the last completed set's rest by hand.
    pub fn start_rest(&mut self) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.start_rest(now_ms())?;
        self.store_workout(&workout)
    }

    /// Sets a row's rest for this workout and remembers it for the exercise.
    pub fn set_exercise_rest(
        &mut self,
        workout_exercise_id: &str,
        seconds: u32,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        let mut workout = Self::active_in(&state)?;
        let exercise_id = workout.set_row_rest(workout_exercise_id, seconds)?;
        state.settings.rest_defaults.insert(exercise_id, seconds);
        workout.validate()?;
        write_settings(&transaction, &state.settings)?;
        write_workout(&transaction, &workout)?;
        transaction.commit()?;
        Ok(())
    }

    /// Stops the workout clock and ends any rest.
    pub fn pause_workout(&mut self) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.pause(now_ms())?;
        self.store_workout(&workout)
    }

    pub fn resume_workout(&mut self) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.resume(now_ms())?;
        self.store_workout(&workout)
    }

    pub fn finish_workout(&mut self) -> Result<(), DataError> {
        let mut workout = self.active()?;
        if workout.exercises.is_empty() {
            return Err(DataError::State(
                "Add an exercise and complete a set before finishing.".into(),
            ));
        }
        if workout.completed_sets() == 0 {
            return Err(DataError::State(
                "Complete at least one set before saving a workout.".into(),
            ));
        }
        workout.finish_at(now_ms());
        self.store_workout(&workout)
    }

    pub fn discard_workout(&mut self) -> Result<(), DataError> {
        let workout = self.active()?;
        self.connection
            .execute("DELETE FROM workouts WHERE id = ?1", [workout.id])?;
        Ok(())
    }

    pub fn delete_workout(&mut self, id: &str) -> Result<(), DataError> {
        validate_id(id)?;
        let count = self.connection.execute(
            "DELETE FROM workouts WHERE id = ?1 AND finished_ms IS NOT NULL",
            [id],
        )?;
        if count == 0 {
            return Err(DataError::State(
                "The completed workout no longer exists.".into(),
            ));
        }
        Ok(())
    }

    /// Starts editing the finished workout `id`; writes nothing (ADR 0015).
    pub fn begin_history_edit(&self, id: &str) -> Result<HistoryEdit, DataError> {
        validate_id(id)?;
        Ok(HistoryEdit::begin(&self.archive()?, id)?)
    }

    /// Replaces the edited workout in one transaction if the stored workout
    /// still equals the edit's base, and marks it edited now.
    pub fn save_history_edit(&mut self, edit: &HistoryEdit) -> Result<(), DataError> {
        self.save_history_edit_observed(edit, now_ms(), |_| {})
    }

    fn save_history_edit_observed(
        &mut self,
        edit: &HistoryEdit,
        now: i64,
        mut boundary: impl FnMut(bool),
    ) -> Result<(), DataError> {
        let base = edit.base();
        let mut workout = edit.workout().clone();
        if workout.finished_ms.is_some_and(|finished| finished > now) {
            return Err(DataError::State(
                "The finish time can't be in the future.".into(),
            ));
        }
        workout.edited_ms = Some(now);
        workout.validate()?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let stored: Option<String> = transaction
            .query_row(
                "SELECT body FROM workouts WHERE id = ?1 AND finished_ms IS NOT NULL",
                [&base.id],
                |row| row.get(0),
            )
            .optional()?;
        let unchanged = match stored {
            Some(body) => serde_json::from_str::<Workout>(&body)? == *base,
            None => false,
        };
        if !unchanged {
            return Err(DataError::Conflict(
                "This workout changed or was removed since you started editing. Your changes weren't saved."
                    .into(),
            ));
        }
        let catalog = catalog(&read_bodies::<Exercise>(
            &transaction,
            "SELECT body FROM exercises",
        )?)?;
        if workout.exercises.iter().any(|row| {
            !catalog
                .iter()
                .any(|exercise| exercise.id == row.exercise_id)
        }) {
            return Err(DataError::Conflict(
                "An exercise in this workout no longer exists. Your changes weren't saved.".into(),
            ));
        }
        transaction.execute(
            "UPDATE workouts SET started_ms = ?2, finished_ms = ?3, body = ?4 WHERE id = ?1",
            params![
                workout.id,
                workout.started_ms,
                workout.finished_ms,
                serde_json::to_string(&workout)?
            ],
        )?;
        boundary(false);
        transaction.commit()?;
        boundary(true);
        Ok(())
    }

    /// Changes only the preferences set in `patch`, keeping the others and
    /// remembered rests as stored.
    pub fn update_preferences(&mut self, patch: PreferencesPatch) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut settings = read_archive(&transaction)?.settings;
        settings.apply(patch);
        write_settings(&transaction, &settings)?;
        transaction.commit()?;
        Ok(())
    }

    /// Replaces one unit's plate inventory (spec 003); exercises whose
    /// remembered bar is gone fall back to the new default bar.
    pub fn replace_plate_inventory(
        &mut self,
        unit: WeightUnit,
        inventory: PlateInventory,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        state.settings.plates.replace_inventory(unit, inventory)?;
        state.validate()?;
        write_settings(&transaction, &state.settings)?;
        transaction.commit()?;
        Ok(())
    }

    /// Adds or redoes the warm-ups for an active-workout row (spec 004) and
    /// returns how many were added; a failure changes nothing.
    pub fn add_warmups(&mut self, workout_exercise_id: &str) -> Result<u32, DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = read_archive(&transaction)?;
        let mut workout = Self::active_in(&state)?;
        let exercise_id = workout
            .exercises
            .iter()
            .find(|row| row.id == workout_exercise_id)
            .map(|row| row.exercise_id.clone())
            .ok_or_else(|| DataError::State("The exercise no longer exists.".into()))?;
        let exercise = catalog(&state.exercises)?
            .into_iter()
            .find(|exercise| exercise.id == exercise_id)
            .ok_or_else(|| DataError::State("The exercise no longer exists.".into()))?;
        let added = workout.add_warmups(workout_exercise_id, &exercise, &state.settings)?;
        workout.validate()?;
        write_workout(&transaction, &workout)?;
        transaction.commit()?;
        Ok(added)
    }

    /// Replaces the warm-up scheme (spec 004); an invalid scheme changes nothing.
    pub fn replace_warmup_scheme(&mut self, scheme: WarmupScheme) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        scheme.validate()?;
        state.settings.warmups = scheme;
        state.validate()?;
        write_settings(&transaction, &state.settings)?;
        transaction.commit()?;
        Ok(())
    }

    /// Remembers the bar an exercise uses in `unit` (spec 003, D2).
    pub fn choose_exercise_bar(
        &mut self,
        exercise_id: &str,
        unit: WeightUnit,
        bar_id: &str,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        state
            .settings
            .plates
            .choose_bar(exercise_id, unit, bar_id)?;
        state.validate()?;
        write_settings(&transaction, &state.settings)?;
        transaction.commit()?;
        Ok(())
    }

    pub fn export_backup(&self, passphrase: String) -> Result<Vec<u8>, DataError> {
        validate_passphrase(&passphrase)?;
        let plaintext = Zeroizing::new(serde_json::to_vec(&self.archive()?)?);
        if plaintext.len() > MAX_BACKUP_BYTES {
            return Err(DataError::State(
                "The backup exceeds the prototype's 64 MiB limit.".into(),
            ));
        }
        let encryptor = age::Encryptor::with_user_passphrase(SecretString::from(passphrase));
        let mut ciphertext = Vec::new();
        let mut writer = encryptor
            .wrap_output(&mut ciphertext)
            .map_err(|_| DataError::Crypto)?;
        writer.write_all(&plaintext)?;
        writer.finish().map_err(|_| DataError::Crypto)?;
        Ok(ciphertext)
    }

    /// The archive as pretty-printed JSON for an unencrypted export (spec 011, R6),
    /// with the backup's size limit. The caller has shown the warning.
    pub fn export_archive_json(&self) -> Result<Vec<u8>, DataError> {
        let json = serde_json::to_vec_pretty(&self.archive()?)?;
        if json.len() > MAX_BACKUP_BYTES {
            return Err(DataError::State(
                "The export exceeds the prototype's 64 MiB limit.".into(),
            ));
        }
        Ok(json)
    }

    /// Completed sets as Strong-compatible CSV for an unencrypted export (spec 011).
    pub fn export_strong_csv(&self, unit: CsvUnit, zone: &[ZoneSpan]) -> Result<String, DataError> {
        Ok(strong_csv(&self.archive()?, unit, zone)?)
    }

    /// Plans importing a Strong or Hevy CSV and returns what it would add; writes nothing
    /// (spec 012, research R10; spec 014).
    pub fn preview_import(
        &self,
        file: &[u8],
        choices: &ImportChoices,
        zone: &[ZoneSpan],
    ) -> Result<ImportPreview, DataError> {
        Ok(plan_import(file, choices, &self.archive()?, zone, now_ms())?.preview)
    }

    /// Rebuilds the import inside one write transaction and commits it only if it matches the
    /// preview the lifter confirmed (FR-003, FR-014).
    pub fn import_workouts(
        &mut self,
        file: &[u8],
        choices: &ImportChoices,
        zone: &[ZoneSpan],
        fingerprint: &str,
    ) -> Result<ImportSummary, DataError> {
        self.import_workouts_observed(file, choices, zone, fingerprint, || Ok(()))
    }

    fn import_workouts_observed(
        &mut self,
        file: &[u8],
        choices: &ImportChoices,
        zone: &[ZoneSpan],
        fingerprint: &str,
        before_commit: impl FnOnce() -> Result<(), DataError>,
    ) -> Result<ImportSummary, DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        let plan = plan_import(file, choices, &state, zone, now_ms())?;
        let summary = plan.commit(choices, fingerprint)?;
        state.exercises.extend(plan.exercises.iter().cloned());
        state.workouts.extend(plan.workouts.iter().cloned());
        state.imports.extend(plan.batch.iter().cloned());
        state.validate()?;
        for exercise in &plan.exercises {
            transaction.execute(
                "INSERT INTO exercises (id, body) VALUES (?1, ?2)",
                params![exercise.id, serde_json::to_string(exercise)?],
            )?;
        }
        for workout in &plan.workouts {
            write_workout(&transaction, workout)?;
        }
        if let Some(batch) = &plan.batch {
            write_batch(&transaction, batch)?;
        }
        before_commit()?;
        transaction.commit()?;
        Ok(summary)
    }

    /// Every import, newest first (spec 012, FR-013).
    pub fn import_batches(&self) -> Result<Vec<ImportBatchSummary>, DataError> {
        Ok(batch_summaries(&self.archive()?))
    }

    /// What removing import `id` would delete and keep; writes nothing (research R11).
    pub fn preview_batch_removal(&self, id: &str) -> Result<BatchRemovalPreview, DataError> {
        let removal = plan_batch_removal(&self.archive()?, id)?;
        Ok(BatchRemovalPreview {
            workouts: u32::try_from(removal.workouts.len()).unwrap_or(u32::MAX),
            edited: removal.edited,
            exercises_removed: u32::try_from(removal.remove_exercises.len()).unwrap_or(u32::MAX),
            exercises_kept: u32::try_from(removal.keep_exercises.len()).unwrap_or(u32::MAX),
        })
    }

    /// Removes import `id` in one transaction (FR-013, FR-014; D2 = A).
    pub fn remove_import_batch(&mut self, id: &str) -> Result<(), DataError> {
        self.remove_import_batch_observed(id, || Ok(()))
    }

    fn remove_import_batch_observed(
        &mut self,
        id: &str,
        before_commit: impl FnOnce() -> Result<(), DataError>,
    ) -> Result<(), DataError> {
        validate_id(id)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = read_archive(&transaction)?;
        let removal = plan_batch_removal(&state, id)?;
        removal.apply(&mut state, id);
        state.validate()?;
        for workout in &removal.workouts {
            transaction.execute("DELETE FROM workouts WHERE id = ?1", [workout])?;
        }
        for exercise in &removal.remove_exercises {
            transaction.execute("DELETE FROM exercises WHERE id = ?1", [exercise])?;
        }
        for exercise in state
            .exercises
            .iter()
            .filter(|exercise| removal.keep_exercises.contains(&exercise.id))
        {
            transaction.execute(
                "UPDATE exercises SET body = ?2 WHERE id = ?1",
                params![exercise.id, serde_json::to_string(exercise)?],
            )?;
        }
        transaction.execute("DELETE FROM imports WHERE id = ?1", [id])?;
        before_commit()?;
        transaction.commit()?;
        Ok(())
    }

    pub fn create_restored(
        path: &Path,
        key: &DatabaseKey,
        ciphertext: Vec<u8>,
        passphrase: String,
    ) -> Result<Self, DataError> {
        Self::create_restored_inner(path, key, ciphertext, passphrase, None)
    }

    pub fn create_restored_with_id(
        path: &Path,
        key: &DatabaseKey,
        ciphertext: Vec<u8>,
        passphrase: String,
        operation_id: String,
    ) -> Result<Self, DataError> {
        validate_id(&operation_id)?;
        Self::create_restored_inner(path, key, ciphertext, passphrase, Some(&operation_id))
    }

    /// Decrypts first, so a wrong passphrase or a bad backup leaves no library behind; then creates
    /// a new library and writes the archive and receipt in one transaction.
    fn create_restored_inner(
        path: &Path,
        key: &DatabaseKey,
        ciphertext: Vec<u8>,
        passphrase: String,
        receipt: Option<&str>,
    ) -> Result<Self, DataError> {
        let archive = decrypt_backup(&ciphertext, passphrase)?;
        let exclusive = library::exclusive_lease(path)?;
        let connection = Self::create_held(path, key)?;
        let mut database = Self {
            connection,
            lease: Box::new(exclusive),
        };
        database.replace_archive(&archive, receipt)?;
        let Self { connection, lease } = database;
        Self::share(connection, lease, path)
    }

    fn replace_archive(
        &mut self,
        archive: &Archive,
        receipt: Option<&str>,
    ) -> Result<(), DataError> {
        self.replace_archive_observed(archive, receipt, |_| {})
    }

    fn replace_archive_observed(
        &mut self,
        archive: &Archive,
        receipt: Option<&str>,
        mut boundary: impl FnMut(bool),
    ) -> Result<(), DataError> {
        archive.validate()?;
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM exercises", [])?;
        transaction.execute("DELETE FROM routines", [])?;
        transaction.execute("DELETE FROM workouts", [])?;
        transaction.execute("DELETE FROM imports", [])?;
        write_settings(&transaction, &archive.settings)?;
        write_records(&transaction, archive)?;
        write_layout(&transaction, &archive.layout)?;
        transaction.execute(
            "UPDATE restore_metadata SET operation_id = ?1 WHERE id = 1",
            [receipt],
        )?;
        boundary(false);
        transaction.commit()?;
        boundary(true);
        Ok(())
    }
}

fn read_receipt(connection: &Connection) -> Result<Option<String>, DataError> {
    let receipt: Option<String> = connection.query_row(
        "SELECT operation_id FROM restore_metadata WHERE id = 1",
        [],
        |row| row.get(0),
    )?;
    if let Some(id) = &receipt {
        validate_id(id)?;
    }
    Ok(receipt)
}

fn read_archive(connection: &Connection) -> Result<Archive, DataError> {
    let mut archive = read_records(connection)?;
    let layout: String =
        connection.query_row("SELECT body FROM routine_layout WHERE id = 1", [], |row| {
            row.get(0)
        })?;
    archive.layout = serde_json::from_str(&layout)?;
    archive.validate()?;
    Ok(archive)
}

/// Every stored record, unvalidated and with an empty arrangement.
fn read_records(connection: &Connection) -> Result<Archive, DataError> {
    let settings_json: String =
        connection.query_row("SELECT body FROM settings WHERE id = 1", [], |row| {
            row.get(0)
        })?;
    Ok(Archive {
        version: ARCHIVE_VERSION,
        settings: serde_json::from_str(&settings_json)?,
        exercises: read_bodies(connection, "SELECT body FROM exercises ORDER BY id")?,
        routines: read_bodies(connection, "SELECT body FROM routines ORDER BY id")?,
        workouts: read_bodies(
            connection,
            "SELECT body FROM workouts ORDER BY started_ms DESC, id",
        )?,
        layout: RoutineLayout::default(),
        imports: read_bodies(connection, "SELECT body FROM imports ORDER BY id")?,
    })
}

fn read_bodies<T: serde::de::DeserializeOwned>(
    connection: &Connection,
    sql: &str,
) -> Result<Vec<T>, DataError> {
    let mut statement = connection.prepare(sql)?;
    statement
        .query_map([], |row| row.get::<_, String>(0))?
        .map(|row| Ok(serde_json::from_str(&row?)?))
        .collect()
}

fn write_settings(transaction: &Transaction<'_>, settings: &Settings) -> Result<(), DataError> {
    transaction.execute(
        "UPDATE settings SET body = ?1 WHERE id = 1",
        [serde_json::to_string(settings)?],
    )?;
    Ok(())
}

fn write_layout(transaction: &Transaction<'_>, layout: &RoutineLayout) -> Result<(), DataError> {
    transaction.execute(
        "INSERT INTO routine_layout (id, body) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET body = excluded.body",
        [serde_json::to_string(layout)?],
    )?;
    Ok(())
}

fn write_workout(transaction: &Transaction<'_>, workout: &Workout) -> Result<(), DataError> {
    transaction.execute(
        "INSERT INTO workouts (id, started_ms, finished_ms, body) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET finished_ms = excluded.finished_ms, body = excluded.body",
        params![
            workout.id,
            workout.started_ms,
            workout.finished_ms,
            serde_json::to_string(workout)?
        ],
    )?;
    Ok(())
}

/// Upserts every exercise, routine, workout, and import batch of a validated archive. The
/// arrangement is separate, because migrations before schema 12 have no table for it.
fn write_records(transaction: &Transaction<'_>, archive: &Archive) -> Result<(), DataError> {
    for batch in &archive.imports {
        write_batch(transaction, batch)?;
    }
    for exercise in &archive.exercises {
        transaction.execute(
            "INSERT INTO exercises (id, body) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
            params![exercise.id, serde_json::to_string(exercise)?],
        )?;
    }
    for routine in &archive.routines {
        transaction.execute(
            "INSERT INTO routines (id, body) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
            params![routine.id, serde_json::to_string(routine)?],
        )?;
    }
    for workout in &archive.workouts {
        transaction.execute(
            "INSERT INTO workouts (id, started_ms, finished_ms, body) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET finished_ms = excluded.finished_ms, body = excluded.body",
            params![
                workout.id,
                workout.started_ms,
                workout.finished_ms,
                serde_json::to_string(workout)?
            ],
        )?;
    }
    Ok(())
}

fn write_batch(transaction: &Transaction<'_>, batch: &ImportBatch) -> Result<(), DataError> {
    transaction.execute(
        "INSERT INTO imports (id, body) VALUES (?1, ?2)
         ON CONFLICT(id) DO UPDATE SET body = excluded.body",
        params![batch.id, serde_json::to_string(batch)?],
    )?;
    Ok(())
}

/// Reads any supported archive version and returns the current version.
pub fn parse_archive(plaintext: &[u8]) -> Result<Archive, DataError> {
    #[derive(serde::Deserialize)]
    struct Version {
        version: u32,
    }
    let invalid = || DataError::Backup("The backup record format is invalid.".into());
    let version: Version = serde_json::from_slice(plaintext).map_err(|_| invalid())?;
    let archive = match version.version {
        1 => {
            let old: v1::Archive = serde_json::from_slice(plaintext).map_err(|_| invalid())?;
            migrate_v1(old)
                .map_err(|_| DataError::Backup("The backup contains invalid records.".into()))?
        }
        // Versions 3–5 add bundled references, optional set fields, measures,
        // and entered units; older versions read with weight × reps sets entered
        // in the archive's unit setting (ADR 0005). Version 6 adds workouts
        // without a routine, version 7 pauses, rest starts, and rest
        // preferences, version 8 history edit marks (ADR 0015), version 9
        // plate inventories (spec 003), and version 10 warm-up schemes and
        // generated sets (spec 004); version 5–10 records read unchanged.
        // Version 11 adds the arrangement (ADR 0016); older ones get the
        // starting one, so reading a backup twice gives equal archives.
        2..=4 => {
            let mut archive: Archive = serde_json::from_slice(plaintext).map_err(|_| invalid())?;
            archive.version = ARCHIVE_VERSION;
            archive.layout = RoutineLayout::starting(&archive.routines);
            fill_entered_units(&mut archive);
            archive
        }
        5..=10 => {
            let mut archive: Archive = serde_json::from_slice(plaintext).map_err(|_| invalid())?;
            archive.version = ARCHIVE_VERSION;
            archive.layout = RoutineLayout::starting(&archive.routines);
            archive
        }
        // Version 12 adds imports (spec 012); a version 11 archive has none.
        11 => {
            let mut archive: Archive = serde_json::from_slice(plaintext).map_err(|_| invalid())?;
            archive.version = ARCHIVE_VERSION;
            archive.imports.clear();
            archive
        }
        // Version 13 adds the Hevy import source (spec 014); version 12 reads unchanged.
        12 => {
            let mut archive: Archive = serde_json::from_slice(plaintext).map_err(|_| invalid())?;
            archive.version = ARCHIVE_VERSION;
            archive
        }
        ARCHIVE_VERSION => serde_json::from_slice(plaintext).map_err(|_| invalid())?,
        _ => {
            return Err(DataError::Backup(
                "This backup was created by a newer rook version.".into(),
            ));
        }
    };
    archive
        .validate()
        .map_err(|_| DataError::Backup("The backup contains invalid records.".into()))?;
    Ok(archive)
}

fn validate_passphrase(passphrase: &str) -> Result<(), DataError> {
    if passphrase.chars().count() < 12 {
        return Err(DataError::Backup(
            "Use at least 12 characters for the backup passphrase; several random words are better."
                .into(),
        ));
    }
    Ok(())
}

pub fn decrypt_backup(ciphertext: &[u8], passphrase: String) -> Result<Archive, DataError> {
    if ciphertext.len() > MAX_BACKUP_BYTES + 1024 * 1024 {
        return Err(DataError::Backup(
            "The backup exceeds the prototype's size limit.".into(),
        ));
    }
    let decryptor = age::Decryptor::new_buffered(ciphertext).map_err(|_| DataError::Crypto)?;
    if !decryptor.is_scrypt() {
        return Err(DataError::Backup(
            "Choose a passphrase-encrypted rook backup.".into(),
        ));
    }
    let mut identity = age::scrypt::Identity::new(SecretString::from(passphrase));
    identity.set_max_work_factor(20);
    let mut reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(|_| DataError::Crypto)?
        .take((MAX_BACKUP_BYTES + 1) as u64);
    let mut plaintext = Zeroizing::new(Vec::new());
    reader
        .read_to_end(&mut plaintext)
        .map_err(|_| DataError::Crypto)?;
    if plaintext.len() > MAX_BACKUP_BYTES {
        return Err(DataError::Backup(
            "The decrypted backup exceeds the prototype's size limit.".into(),
        ));
    }
    parse_archive(&plaintext)
}

#[cfg(test)]
mod import_tests {
    use super::*;
    use rook_core::import::{ImportChoices, ImportTarget, TargetChoice};
    use rook_core::{RecordBook, exercise_histories};
    use tempfile::TempDir;

    const NO_UNIT: &[u8] = include_bytes!("../../rook-core/tests/fixtures/strong/no-unit.csv");
    const UTC: [ZoneSpan; 1] = [ZoneSpan {
        from_ms: 0,
        offset_seconds: 0,
    }];
    const PHRASE: &str = "synthetic import fixture passphrase";

    fn kilograms() -> ImportChoices {
        ImportChoices {
            unit: Some(CsvUnit::Kilograms),
            targets: Vec::new(),
        }
    }

    /// A library with a routine, a finished workout, and a user exercise.
    fn library(directory: &TempDir, name: &str) -> Database {
        let mut database = Database::create(
            &directory.path().join(name),
            &DatabaseKey::from_bytes(&[29; 32]),
        )
        .expect("synthetic database");
        database
            .save_routine(
                None,
                "Synthetic day".into(),
                vec![ExerciseDraft {
                    id: None,
                    exercise_id: None,
                    name: "Synthetic press".into(),
                    sets: 1,
                    reps: 8,
                    weight_kg: 42.5,
                    rest_seconds: 90,
                    measure: Some(rook_core::MeasureType::WeightReps),
                    target_seconds: None,
                    target_distance: None,
                    distance_unit: None,
                }],
            )
            .expect("routine");
        let routine = database.archive().expect("archive").routines[0].id.clone();
        database.start_workout(&routine).expect("start");
        let set = database.archive().expect("archive").workouts[0].exercises[0].sets[0]
            .id
            .clone();
        database
            .update_set(&set, SetPatch::default(), Some(true))
            .expect("complete");
        database.finish_workout().expect("finish");
        database
    }

    fn sorted(mut archive: Archive) -> Archive {
        archive.sort_canonical();
        archive
    }

    const HEVY: &[u8] = include_bytes!("../../rook-core/tests/fixtures/hevy/kg-km.csv");

    fn stated() -> ImportChoices {
        ImportChoices::default()
    }

    fn import_file(database: &mut Database, file: &[u8]) -> rook_core::import::ImportSummary {
        let preview = database
            .preview_import(file, &stated(), &UTC)
            .expect("preview");
        database
            .import_workouts(file, &stated(), &UTC, &preview.fingerprint)
            .expect("import")
    }

    /// Spec 014, T015: a Hevy file previews without writing, imports only its workouts under a
    /// Hevy batch, and an interruption at the commit boundary changes nothing (SC-003).
    #[test]
    fn hevy_files_preview_without_writing_and_import_only_their_workouts() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        let before = sorted(database.archive().expect("archive"));
        let preview = database
            .preview_import(HEVY, &stated(), &UTC)
            .expect("preview");
        assert_eq!(preview.source, rook_core::ImportSource::Hevy);
        assert_eq!(sorted(database.archive().expect("archive")), before);

        let failed =
            database.import_workouts_observed(HEVY, &stated(), &UTC, &preview.fingerprint, || {
                Err(DataError::State("interrupted".into()))
            });
        assert!(failed.is_err());
        assert_eq!(
            sorted(database.archive().expect("archive")),
            before,
            "SC-003"
        );

        let summary = import_file(&mut database, HEVY);
        assert_eq!(summary.workouts, 4);
        let after = sorted(database.archive().expect("archive"));
        after.validate().expect("valid");
        for workout in &before.workouts {
            assert!(after.workouts.contains(workout), "FR-005");
        }
        assert_eq!(after.workouts.len(), before.workouts.len() + 4);
        assert_eq!(after.imports.len(), 1);
        assert_eq!(after.imports[0].source, rook_core::ImportSource::Hevy);
        assert_eq!(
            database.import_batches().expect("batches")[0].source,
            rook_core::ImportSource::Hevy
        );
    }

    const STRONG_SHARED: &[u8] =
        include_bytes!("../../rook-core/tests/fixtures/strong/shared-with-hevy.csv");

    /// Spec 014, T029: a restored backup keeps its Hevy import, so importing the file again
    /// adds nothing.
    #[test]
    fn hevy_imports_survive_backup_and_restore_and_stay_imported() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        import_file(&mut database, HEVY);
        let backup = database.export_backup(PHRASE.into()).expect("backup");
        let restored = Database::create_restored(
            &directory.path().join("restored.sqlite"),
            &DatabaseKey::from_bytes(&[29; 32]),
            backup,
            PHRASE.into(),
        )
        .expect("restore");
        let preview = restored
            .preview_import(HEVY, &stated(), &UTC)
            .expect("preview");
        assert_eq!((preview.new_workouts, preview.already_imported), (0, 4));
    }

    /// Spec 014, T033: removing a Hevy import restores the library before it (SC-005), an
    /// interrupted removal changes nothing (SC-003), and removing one app's import leaves the
    /// other's alone (FR-011).
    #[test]
    fn removing_a_hevy_import_restores_the_library_and_leaves_strongs() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        let before = sorted(database.archive().expect("archive"));
        let hevy = import_file(&mut database, HEVY).batch_id;
        let with_hevy = sorted(database.archive().expect("archive"));
        assert!(
            database
                .remove_import_batch_observed(&hevy, || Err(DataError::State("interrupted".into())))
                .is_err()
        );
        assert_eq!(
            sorted(database.archive().expect("archive")),
            with_hevy,
            "SC-003"
        );
        database.remove_import_batch(&hevy).expect("remove");
        assert_eq!(
            sorted(database.archive().expect("archive")),
            before,
            "SC-005"
        );

        let preview = database
            .preview_import(STRONG_SHARED, &kilograms(), &UTC)
            .expect("preview");
        let strong = database
            .import_workouts(STRONG_SHARED, &kilograms(), &UTC, &preview.fingerprint)
            .expect("import")
            .batch_id;
        let with_strong = sorted(database.archive().expect("archive"));
        let hevy = import_file(&mut database, HEVY).batch_id;
        database.remove_import_batch(&hevy).expect("remove");
        assert_eq!(
            sorted(database.archive().expect("archive")),
            with_strong,
            "removing Hevy's import leaves Strong's"
        );
        let hevy = import_file(&mut database, HEVY).batch_id;
        database.remove_import_batch(&strong).expect("remove");
        let left = database.archive().expect("archive");
        assert_eq!(left.imports.len(), 1);
        assert_eq!(left.imports[0].id, hevy);
        assert_eq!(left.imports[0].source, rook_core::ImportSource::Hevy);
        assert_eq!(
            left.workouts
                .iter()
                .filter(|workout| workout.import_batch.as_deref() == Some(hevy.as_str()))
                .count(),
            4
        );
    }

    fn import(database: &mut Database) -> rook_core::import::ImportSummary {
        let preview = database
            .preview_import(NO_UNIT, &kilograms(), &UTC)
            .expect("preview");
        database
            .import_workouts(NO_UNIT, &kilograms(), &UTC, &preview.fingerprint)
            .expect("import")
    }

    #[test]
    fn preview_writes_nothing_and_import_only_adds() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        let before = sorted(database.archive().expect("archive"));
        let preview = database
            .preview_import(NO_UNIT, &kilograms(), &UTC)
            .expect("preview");
        assert_eq!(
            sorted(database.archive().expect("archive")),
            before,
            "FR-003"
        );
        assert_eq!((preview.new_workouts, preview.new_sets), (2, 8));

        let summary = database
            .import_workouts(NO_UNIT, &kilograms(), &UTC, &preview.fingerprint)
            .expect("import");
        assert_eq!(
            (summary.workouts, summary.sets, summary.exercises_created),
            (2, 8, 1)
        );
        let after = sorted(database.archive().expect("archive"));
        for exercise in &before.exercises {
            assert!(after.exercises.contains(exercise), "FR-005");
        }
        for workout in &before.workouts {
            assert!(after.workouts.contains(workout), "FR-005");
        }
        assert_eq!(
            (after.routines, after.settings, after.layout),
            (before.routines, before.settings, before.layout)
        );
        assert_eq!(after.imports.len(), 1);
        let batch = &after.imports[0];
        assert_eq!(batch.id, summary.batch_id);
        assert_eq!(batch.workouts.len(), 2);
        let marked: Vec<_> = after
            .workouts
            .iter()
            .filter(|workout| workout.import_batch.as_deref() == Some(batch.id.as_str()))
            .collect();
        assert_eq!(marked.len(), 2);
        assert_eq!(
            after
                .exercises
                .iter()
                .filter(|exercise| exercise.import_batch.as_deref() == Some(batch.id.as_str()))
                .count(),
            1
        );
        let histories = exercise_histories(&after.workouts);
        let running = histories
            .iter()
            .find(|history| history.exercise_id == "rook:running")
            .expect("FR-018: progress includes imported sets");
        assert_eq!(running.sessions.len(), 1);
        let records = RecordBook::build(&after.workouts);
        let lift = marked
            .iter()
            .flat_map(|workout| &workout.exercises)
            .find(|row| row.name == "Mystery Lift")
            .expect("imported lift");
        assert!(
            records.series.iter().any(|series| {
                series.exercise_id == lift.exercise_id
                    && series
                        .records
                        .iter()
                        .any(|record| record.set_id.as_deref() == Some(lift.sets[0].id.as_str()))
            }),
            "FR-018: imported sets hold records"
        );
    }

    #[test]
    fn a_changed_library_a_repeat_or_a_failure_changes_nothing() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        let preview = database
            .preview_import(NO_UNIT, &kilograms(), &UTC)
            .expect("preview");
        database
            .create_exercise(ExerciseInput {
                name: "Synthetic other".into(),
                measure: rook_core::MeasureType::WeightReps,
                equipment: None,
                primary_muscles: Vec::new(),
                secondary_muscles: Vec::new(),
            })
            .expect("exercise");
        let before = sorted(database.archive().expect("archive"));
        assert!(matches!(
            database.import_workouts(NO_UNIT, &kilograms(), &UTC, &preview.fingerprint),
            Err(DataError::Conflict(_))
        ));
        assert_eq!(sorted(database.archive().expect("archive")), before);

        let failed = database.import_workouts_observed(
            NO_UNIT,
            &kilograms(),
            &UTC,
            &database
                .preview_import(NO_UNIT, &kilograms(), &UTC)
                .expect("preview")
                .fingerprint,
            || Err(DataError::State("interrupted".into())),
        );
        assert!(failed.is_err());
        assert_eq!(
            sorted(database.archive().expect("archive")),
            before,
            "FR-014"
        );

        database
            .connection
            .execute_batch(
                "CREATE TEMP TRIGGER full BEFORE INSERT ON imports BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
            )
            .expect("trigger");
        let preview = database
            .preview_import(NO_UNIT, &kilograms(), &UTC)
            .expect("preview");
        assert!(matches!(
            database.import_workouts(NO_UNIT, &kilograms(), &UTC, &preview.fingerprint),
            Err(DataError::Sql(_))
        ));
        assert_eq!(
            sorted(database.archive().expect("archive")),
            before,
            "FR-019"
        );
        database
            .connection
            .execute_batch("DROP TRIGGER full;")
            .expect("drop");

        import(&mut database);
        let imported = sorted(database.archive().expect("archive"));
        let again = database
            .preview_import(NO_UNIT, &kilograms(), &UTC)
            .expect("preview");
        assert_eq!((again.new_workouts, again.already_imported), (0, 2));
        assert!(matches!(
            database.import_workouts(NO_UNIT, &kilograms(), &UTC, &again.fingerprint),
            Err(DataError::NothingToImport(_))
        ));
        assert_eq!(
            sorted(database.archive().expect("archive")),
            imported,
            "SC-004"
        );
    }

    #[test]
    fn imports_survive_backup_and_restore_and_stay_imported() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        import(&mut database);
        let backup = database.export_backup(PHRASE.into()).expect("backup");
        let restored = Database::create_restored(
            &directory.path().join("restored.sqlite"),
            &DatabaseKey::from_bytes(&[31; 32]),
            backup,
            PHRASE.into(),
        )
        .expect("restore");
        assert_eq!(
            sorted(restored.archive().expect("archive")),
            sorted(database.archive().expect("archive")),
            "FR-020"
        );
        let again = restored
            .preview_import(NO_UNIT, &kilograms(), &UTC)
            .expect("preview");
        assert_eq!(again.new_workouts, 0, "FR-011 after restore");
        let json = String::from_utf8(database.export_archive_json().expect("json")).expect("utf-8");
        assert!(json.contains("\"imports\"") && json.contains("\"import_batch\""));
    }

    #[test]
    fn removing_a_batch_restores_the_library_before_it() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        let before = sorted(database.archive().expect("archive"));
        let first = import(&mut database).batch_id;
        let newer: &[u8] = include_bytes!("../../rook-core/tests/fixtures/strong/newer.csv");
        let preview = database
            .preview_import(newer, &kilograms(), &UTC)
            .expect("preview");
        let second = database
            .import_workouts(newer, &kilograms(), &UTC, &preview.fingerprint)
            .expect("second import")
            .batch_id;
        let batches = database.import_batches().expect("batches");
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].id, second, "newest first");
        assert_eq!((batches[1].workouts, batches[1].exercises), (2, 1));

        // Edit one imported workout, and use the created exercise in a routine.
        let archive = database.archive().expect("archive");
        let pushed = archive
            .workouts
            .iter()
            .find(|workout| workout.routine_name == "Synthetic Push")
            .expect("push")
            .clone();
        let mut edit = database.begin_history_edit(&pushed.id).expect("edit");
        edit.set_workout_note(Some("Edited after import".into()))
            .expect("note");
        database.save_history_edit(&edit).expect("save");
        let created = archive
            .exercises
            .iter()
            .find(|exercise| exercise.import_batch.as_deref() == Some(first.as_str()))
            .expect("created")
            .clone();

        let removal = database.preview_batch_removal(&first).expect("preview");
        assert_eq!(
            (
                removal.workouts,
                removal.edited,
                removal.exercises_removed,
                removal.exercises_kept
            ),
            (2, 1, 0, 1),
            "the second import's workouts use the created exercise"
        );
        let failed = database
            .remove_import_batch_observed(&first, || Err(DataError::State("interrupted".into())));
        assert!(failed.is_err());
        assert_eq!(
            database.import_batches().expect("batches").len(),
            2,
            "FR-014"
        );

        database.remove_import_batch(&first).expect("remove");
        let after = sorted(database.archive().expect("archive"));
        assert_eq!(after.imports.len(), 1);
        assert!(
            after
                .workouts
                .iter()
                .all(|workout| workout.import_batch.as_deref() != Some(first.as_str()))
        );
        let kept = after
            .exercises
            .iter()
            .find(|exercise| exercise.id == created.id)
            .expect("kept: the later import uses it");
        assert_eq!(
            kept.import_batch, None,
            "a kept exercise is the lifter's now"
        );
        assert!(
            after
                .workouts
                .iter()
                .any(|workout| workout.routine_name == "Synthetic Pull"),
            "the later import stays"
        );

        database
            .remove_import_batch(&second)
            .expect("remove second");
        let mut cleared = sorted(database.archive().expect("archive"));
        cleared
            .exercises
            .retain(|exercise| exercise.id != created.id);
        assert_eq!(
            cleared, before,
            "SC-005: back to the library before both imports, apart from the kept exercise"
        );
        assert!(
            rook_core::RecordBook::build(&cleared.workouts)
                .series
                .iter()
                .all(|series| series.exercise_id != created.id)
        );
        assert!(matches!(
            database.preview_batch_removal(&first),
            Err(DataError::State(_))
        ));
    }

    #[test]
    fn removal_keeps_exercises_routines_settings_or_an_active_workout_use() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        let batch = import(&mut database).batch_id;
        let created = database
            .archive()
            .expect("archive")
            .exercises
            .into_iter()
            .find(|exercise| exercise.import_batch.as_deref() == Some(batch.as_str()))
            .expect("created");
        database
            .save_routine(
                None,
                "Synthetic uses it".into(),
                vec![ExerciseDraft {
                    id: None,
                    exercise_id: Some(created.id.clone()),
                    name: created.name.clone(),
                    sets: 1,
                    reps: 5,
                    weight_kg: 20.0,
                    rest_seconds: 90,
                    measure: Some(created.measure),
                    target_seconds: None,
                    target_distance: None,
                    distance_unit: None,
                }],
            )
            .expect("routine");
        let removal = database.preview_batch_removal(&batch).expect("preview");
        assert_eq!((removal.exercises_removed, removal.exercises_kept), (0, 1));
        database.remove_import_batch(&batch).expect("remove");
        let archive = database.archive().expect("archive");
        assert!(archive.imports.is_empty());
        assert!(
            archive
                .exercises
                .iter()
                .any(|exercise| exercise.id == created.id)
        );
        assert!(
            archive
                .workouts
                .iter()
                .all(|workout| workout.import_batch.is_none())
        );

        let directory = TempDir::new().expect("directory");
        let mut plain = library(&directory, "plain.sqlite");
        let batch = import(&mut plain).batch_id;
        let removal = plain.preview_batch_removal(&batch).expect("preview");
        assert_eq!(
            (
                removal.workouts,
                removal.edited,
                removal.exercises_removed,
                removal.exercises_kept
            ),
            (2, 0, 1, 0)
        );
        plain.remove_import_batch(&batch).expect("remove");
        let archive = plain.archive().expect("archive");
        assert!(
            archive
                .exercises
                .iter()
                .all(|exercise| exercise.import_batch.is_none())
        );
        assert_eq!(archive.workouts.len(), 1, "the lifter's own workout stays");
    }

    #[test]
    fn choices_and_units_are_required_at_commit() {
        let directory = TempDir::new().expect("directory");
        let mut database = library(&directory, "rook.sqlite");
        let none = ImportChoices::default();
        let preview = database
            .preview_import(NO_UNIT, &none, &UTC)
            .expect("preview");
        assert!(matches!(
            database.import_workouts(NO_UNIT, &none, &UTC, &preview.fingerprint),
            Err(DataError::State(_))
        ));
        let wrong = ImportChoices {
            unit: Some(CsvUnit::Kilograms),
            targets: vec![ImportTarget {
                name: "Running".into(),
                choice: TargetChoice::Existing("rook:barbell-back-squat".into()),
            }],
        };
        let preview = database
            .preview_import(NO_UNIT, &wrong, &UTC)
            .expect("preview");
        assert!(preview.matches.iter().any(|found| !found.fits));
        assert!(matches!(
            database.import_workouts(NO_UNIT, &wrong, &UTC, &preview.fingerprint),
            Err(DataError::State(_))
        ));
        assert!(matches!(
            database.preview_import(b"not, a, strong, file\n", &kilograms(), &UTC),
            Err(DataError::ImportRefused(_))
        ));
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use tempfile::TempDir;

    const UTC: [ZoneSpan; 1] = [ZoneSpan {
        from_ms: 0,
        offset_seconds: 0,
    }];

    /// A library with one finished workout of one completed set, and one active workout.
    fn library(directory: &TempDir) -> Database {
        let mut database = Database::create(
            &directory.path().join("rook.sqlite"),
            &DatabaseKey::from_bytes(&[23; 32]),
        )
        .expect("synthetic database");
        database
            .save_routine(
                None,
                "Synthetic day".into(),
                vec![ExerciseDraft {
                    id: None,
                    exercise_id: None,
                    name: "Synthetic press".into(),
                    sets: 2,
                    reps: 8,
                    weight_kg: 42.5,
                    rest_seconds: 90,
                    measure: Some(rook_core::MeasureType::WeightReps),
                    target_seconds: None,
                    target_distance: None,
                    distance_unit: None,
                }],
            )
            .expect("routine");
        let routine = database.archive().expect("archive").routines[0].id.clone();
        database.start_workout(&routine).expect("start");
        let set = database.archive().expect("archive").workouts[0].exercises[0].sets[0]
            .id
            .clone();
        database
            .update_set(&set, SetPatch::default(), Some(true))
            .expect("complete");
        database.finish_workout().expect("finish");
        database.start_workout(&routine).expect("active");
        database
    }

    #[test]
    fn json_export_is_the_backups_archive() {
        let directory = TempDir::new().expect("directory");
        let database = library(&directory);
        let json = database.export_archive_json().expect("json");
        let text = String::from_utf8(json.clone()).expect("utf-8");
        assert!(
            text.contains(&format!("\n  \"version\": {ARCHIVE_VERSION},")),
            "pretty-printed, version stated"
        );
        let exported: Archive = serde_json::from_slice(&json).expect("parses");
        let backup = database
            .export_backup("synthetic export phrase".into())
            .expect("backup");
        let restored = decrypt_backup(&backup, "synthetic export phrase".into()).expect("decrypt");
        assert_eq!(exported, restored, "the same records as a backup made now");
        assert_eq!(exported.workouts.len(), 2, "includes the active workout");
        for secret in ["key", "passphrase", "secret"] {
            assert!(
                !text.to_lowercase().contains(secret),
                "no {secret} in the export"
            );
        }
    }

    #[test]
    fn csv_export_reads_the_library() {
        let directory = TempDir::new().expect("directory");
        let database = library(&directory);
        let csv = database
            .export_strong_csv(CsvUnit::Kilograms, &UTC)
            .expect("csv");
        assert_eq!(csv.lines().count(), 2, "header and the one completed set");
        assert!(csv.contains(",Synthetic day,1m,Synthetic press,1,42.5,8,0,0,,,\n"));
        assert!(matches!(
            database.export_strong_csv(CsvUnit::Kilograms, &[]),
            Err(DataError::State(_))
        ));
    }

    #[test]
    fn csv_export_with_nothing_finished() {
        let directory = TempDir::new().expect("directory");
        let database = Database::create(
            &directory.path().join("rook.sqlite"),
            &DatabaseKey::from_bytes(&[29; 32]),
        )
        .expect("synthetic database");
        assert!(matches!(
            database.export_strong_csv(CsvUnit::Pounds, &UTC),
            Err(DataError::NothingToExport(_))
        ));
        assert!(
            database.export_archive_json().is_ok(),
            "JSON is always available"
        );
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use kafkade_testkit::child::{self, Child};
    use rook_core::{ExerciseInput, new_id};
    use tempfile::TempDir;

    const KEY: [u8; 32] = [71; 32];

    fn key() -> DatabaseKey {
        DatabaseKey::from_bytes(&KEY)
    }

    fn reopen(path: &Path) -> Result<Database, DataError> {
        Database::open(path, &key()).map(|(database, _)| database)
    }

    const PHRASE: &str = "synthetic recovery fixture passphrase";
    const RECEIPT: &str = "079eb305-d7d6-4f46-b21d-9b1322b7281c";

    fn fixture(path: &Path, label: &str) -> Database {
        let mut database = Database::create(path, &key()).expect("synthetic database");
        database
            .save_routine(
                None,
                label.into(),
                vec![ExerciseDraft {
                    id: None,
                    exercise_id: None,
                    name: "Synthetic press".into(),
                    sets: 2,
                    reps: 8,
                    weight_kg: 42.5,
                    rest_seconds: 90,
                    measure: Some(rook_core::MeasureType::WeightReps),
                    target_seconds: None,
                    target_distance: None,
                    distance_unit: None,
                }],
            )
            .expect("routine");
        let id = database.archive().expect("archive").routines[0].id.clone();
        database.start_workout(&id).expect("workout");
        database
    }

    #[test]
    fn temporary_storage_stays_in_memory_without_rook_setting_it() {
        // kafkade-store owns `temp_store` since v0.2.2: SQLCipher doesn't encrypt temporary
        // tables, sorts or statement journals, so they stay in memory (2), and rook sets nothing.
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("rook.sqlite");
        let temporary = |database: &Database| -> i64 {
            database
                .connection
                .query_row("PRAGMA temp_store", [], |row| row.get(0))
                .expect("temp_store")
        };
        let created = fixture(&path, "Synthetic routine");
        assert_eq!(temporary(&created), 2, "after create");
        drop(created);
        assert_eq!(
            temporary(&reopen(&path).expect("reopened")),
            2,
            "after open"
        );
        assert!(
            !include_str!("lib.rs").contains(concat!("PRAGMA temp_store", " =")),
            "rook leaves temp_store to kafkade-store"
        );
    }

    #[test]
    fn existing_only_open_never_initializes_missing_or_empty_storage() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("missing.sqlite");
        assert!(matches!(
            reopen(&path),
            Err(DataError::Library(LibraryRefusal::NotFound))
        ));
        assert!(!path.exists());
        std::fs::write(&path, []).expect("empty fixture");
        assert!(matches!(
            reopen(&path),
            Err(DataError::Library(LibraryRefusal::NotEncrypted))
        ));
        assert_eq!(std::fs::metadata(path).expect("metadata").len(), 0);
    }

    /// A synthetic version 1 archive: a routine with two plans, plus history
    /// from a deleted routine whose exercise was renamed between workouts.
    fn legacy_archive() -> v1::Archive {
        let set = |weight_kg: f64, completed: bool| v1::WorkoutSet {
            id: new_id(),
            weight_kg,
            reps: 8,
            completed,
        };
        let press = new_id();
        let row = new_id();
        let curl = new_id();
        let routine = new_id();
        let exercise = |template: &str, name: &str, sets| v1::WorkoutExercise {
            id: new_id(),
            template_id: template.to_owned(),
            name: name.into(),
            rest_seconds: 90,
            sets,
        };
        let workout = |routine_id: &str, started_ms, finished_ms, exercises| v1::Workout {
            id: new_id(),
            routine_id: routine_id.to_owned(),
            routine_name: "Synthetic legacy".into(),
            started_ms,
            finished_ms,
            rest_end_ms: None,
            exercises,
        };
        let deleted = new_id();
        v1::Archive {
            version: 1,
            settings: Settings {
                unit: rook_core::WeightUnit::Lb,
                rest_alerts: true,
                ..Settings::default()
            },
            routines: vec![v1::Routine {
                id: routine.clone(),
                name: "Synthetic legacy".into(),
                exercises: [(&press, "Synthetic press"), (&row, "Synthetic row")]
                    .into_iter()
                    .map(|(id, name)| v1::ExercisePlan {
                        id: id.clone(),
                        name: name.into(),
                        sets: 2,
                        reps: 8,
                        weight_kg: 40.0,
                        rest_seconds: 90,
                    })
                    .collect(),
            }],
            workouts: vec![
                workout(
                    &deleted,
                    1_000,
                    Some(2_000),
                    vec![exercise(&curl, "Old curl", vec![set(10.0, true)])],
                ),
                workout(
                    &routine,
                    3_000,
                    Some(4_000),
                    vec![exercise(
                        &press,
                        "Synthetic press",
                        vec![set(42.5, true), set(42.5, false)],
                    )],
                ),
                workout(
                    &deleted,
                    5_000,
                    None,
                    vec![exercise(&curl, "Synthetic curl", vec![set(12.5, false)])],
                ),
            ],
        }
    }

    #[test]
    fn version_one_backups_restore_deterministically_and_current_version_round_trips() {
        let directory = TempDir::new().expect("fixture");
        let legacy = legacy_archive();
        let encryptor = age::Encryptor::with_user_passphrase(SecretString::from(PHRASE.to_owned()));
        let mut backup = Vec::new();
        let mut writer = encryptor.wrap_output(&mut backup).expect("age writer");
        writer
            .write_all(&serde_json::to_vec(&legacy).expect("v1 json"))
            .expect("write");
        writer.finish().expect("finish");

        let expected = migrate_v1(legacy).expect("migration");
        let store = Database::create_restored(
            &directory.path().join("store.sqlite"),
            &key(),
            backup.clone(),
            PHRASE.into(),
        )
        .expect("v1 restore");
        assert_eq!(store.archive().expect("archive"), expected);
        assert_eq!(
            decrypt_backup(&backup, PHRASE.into()).expect("decrypt"),
            expected
        );

        let exported = store.export_backup(PHRASE.into()).expect("export");
        let decrypted = decrypt_backup(&exported, PHRASE.into()).expect("decrypt");
        assert_eq!(decrypted.version, ARCHIVE_VERSION);
        assert_eq!(decrypted, expected);
        let replacement = Database::create_restored(
            &directory.path().join("replacement.sqlite"),
            &DatabaseKey::from_bytes(&[99; 32]),
            exported,
            PHRASE.into(),
        )
        .expect("current restore");
        assert_eq!(replacement.archive().expect("archive"), expected);
    }

    fn library_draft(exercise_id: Option<&str>, name: &str) -> ExerciseDraft {
        ExerciseDraft {
            id: None,
            exercise_id: exercise_id.map(str::to_owned),
            name: name.into(),
            sets: 2,
            reps: 5,
            weight_kg: 60.0,
            rest_seconds: 120,
            measure: Some(rook_core::MeasureType::WeightReps),
            target_seconds: None,
            target_distance: None,
            distance_unit: None,
        }
    }

    #[test]
    fn library_references_persist_without_storing_bundled_records_and_round_trip() {
        let directory = TempDir::new().expect("fixture");
        let mut store =
            Database::create(&directory.path().join("store.sqlite"), &key()).expect("store");
        store
            .save_routine(
                None,
                "Synthetic library".into(),
                vec![
                    library_draft(Some("rook:barbell-bench-press"), "Barbell bench press"),
                    library_draft(None, "front SQUAT"),
                    library_draft(None, "Synthetic sled"),
                ],
            )
            .expect("routine");
        let archive = store.archive().expect("archive");
        assert_eq!(archive.exercises.len(), 1, "only user exercises are stored");
        assert_eq!(archive.exercises[0].name, "Synthetic sled");
        let ids: Vec<_> = archive.routines[0]
            .exercises
            .iter()
            .map(|plan| plan.exercise_id.as_str())
            .collect();
        assert_eq!(ids[..2], ["rook:barbell-bench-press", "rook:front-squat"]);
        store
            .start_workout(&archive.routines[0].id)
            .expect("workout");
        let workout = store.archive().expect("archive").workouts.remove(0);
        assert_eq!(
            (
                workout.exercises[0].exercise_id.as_str(),
                workout.exercises[0].name.as_str()
            ),
            ("rook:barbell-bench-press", "Barbell bench press")
        );
        let unknown = store.save_routine(
            None,
            "Synthetic unknown".into(),
            vec![library_draft(Some("rook:not-a-movement"), "Not a movement")],
        );
        assert!(unknown.is_err());

        let exported = store.export_backup(PHRASE.into()).expect("export");
        let replacement = Database::create_restored(
            &directory.path().join("replacement.sqlite"),
            &DatabaseKey::from_bytes(&[99; 32]),
            exported,
            PHRASE.into(),
        )
        .expect("restore");
        assert_eq!(
            replacement.archive().expect("archive"),
            store.archive().expect("archive")
        );
    }

    fn exercise_input(name: &str) -> ExerciseInput {
        ExerciseInput {
            name: name.into(),
            measure: rook_core::MeasureType::WeightReps,
            equipment: None,
            primary_muscles: Vec::new(),
            secondary_muscles: Vec::new(),
        }
    }

    #[test]
    fn user_exercises_are_created_edited_archived_and_library_entries_stay_read_only() {
        let directory = TempDir::new().expect("fixture");
        let mut store = fixture(&directory.path().join("store.sqlite"), "Synthetic");
        let press = store.archive().expect("archive").exercises[0].clone();
        let id = store
            .create_exercise(ExerciseInput {
                equipment: Some(rook_core::Equipment::Other),
                primary_muscles: vec![rook_core::Muscle::Quads],
                ..exercise_input("Synthetic sled")
            })
            .expect("create");
        assert!(
            store
                .create_exercise(exercise_input("synthetic SLED"))
                .is_err()
        );
        store
            .update_exercise(&press.id, exercise_input("Synthetic press renamed"))
            .expect("rename");
        let archive = store.archive().expect("archive");
        let renamed = archive
            .exercises
            .iter()
            .find(|e| e.id == press.id)
            .expect("press");
        assert_eq!(renamed.name, "Synthetic press renamed");
        assert_eq!(
            archive.workouts[0].exercises[0].name, "Synthetic press",
            "logged names stay as performed"
        );
        store.set_exercise_archived(&id, true).expect("archive");
        assert!(
            store
                .archive()
                .expect("archive")
                .exercises
                .iter()
                .any(|e| e.id == id && e.archived)
        );
        store.set_exercise_archived(&id, false).expect("restore");
        assert!(
            store
                .update_exercise("rook:barbell-bench-press", exercise_input("Mine"))
                .is_err()
        );
        assert!(
            store
                .set_exercise_archived("rook:barbell-bench-press", true)
                .is_err()
        );
    }

    #[test]
    fn archived_exercises_stay_on_existing_slots_but_cannot_be_newly_chosen() {
        let directory = TempDir::new().expect("fixture");
        let mut store = fixture(&directory.path().join("store.sqlite"), "Synthetic");
        let archive = store.archive().expect("archive");
        let routine = archive.routines[0].clone();
        let plan = routine.exercises[0].clone();
        store
            .set_exercise_archived(&plan.exercise_id, true)
            .expect("archive");
        let keep = ExerciseDraft {
            id: Some(plan.id.clone()),
            exercise_id: Some(plan.exercise_id.clone()),
            name: "Synthetic press".into(),
            sets: 2,
            reps: 8,
            weight_kg: 42.5,
            rest_seconds: 90,
            measure: Some(rook_core::MeasureType::WeightReps),
            target_seconds: None,
            target_distance: None,
            distance_unit: None,
        };
        store
            .save_routine(
                Some(routine.id.clone()),
                routine.name.clone(),
                vec![keep.clone()],
            )
            .expect("existing archived slot is kept");
        let new_slot = ExerciseDraft { id: None, ..keep };
        assert!(
            store
                .save_routine(None, "Synthetic other".into(), vec![new_slot])
                .is_err()
        );
    }

    #[test]
    fn merge_is_transactional_and_a_pre_merge_backup_restores_exactly() {
        let directory = TempDir::new().expect("fixture");
        let mut store = fixture(&directory.path().join("store.sqlite"), "Synthetic");
        let before = store.archive().expect("archive");
        let source = vec![before.exercises[0].id.clone()];
        let target = "rook:barbell-bench-press";
        let backup = store
            .export_backup(PHRASE.into())
            .expect("pre-merge backup");
        let preview = store.merge_preview(&source, target).expect("preview");
        assert!(preview.sources.in_active_workout);

        let failed = store.merge_exercises_observed(&source, target, &preview.fingerprint, || {
            Err(DataError::State("synthetic interruption".into()))
        });
        assert!(failed.is_err());
        assert_eq!(store.archive().expect("archive"), before, "rolled back");
        assert_eq!(store.restore_receipt().expect("receipt"), None);

        assert!(
            store
                .merge_exercises(&source, target, "0000000000000000")
                .is_err()
        );
        store
            .merge_exercises(&source, target, &preview.fingerprint)
            .expect("merge");
        let merged = store.archive().expect("archive");
        assert!(merged.exercises.is_empty());
        assert_eq!(merged.routines[0].exercises[0].exercise_id, target);
        assert_eq!(merged.workouts[0].exercises[0].exercise_id, target);
        assert_eq!(merged.workouts[0].exercises[0].name, "Synthetic press");
        assert_eq!(store.restore_receipt().expect("receipt"), None);

        let undone = Database::create_restored(
            &directory.path().join("undone.sqlite"),
            &key(),
            backup,
            PHRASE.into(),
        )
        .expect("undo by restoring into a new library");
        assert_eq!(undone.archive().expect("archive"), before);
    }

    #[test]
    fn set_kinds_effort_and_notes_persist_validate_and_round_trip() {
        let directory = TempDir::new().expect("fixture");
        let mut store = fixture(&directory.path().join("store.sqlite"), "Synthetic");
        let workout = store.archive().expect("archive").workouts.remove(0);
        let exercise = workout.exercises[0].id.clone();
        let first = workout.exercises[0].sets[0].id.clone();
        store.set_set_kind(&first, SetKind::Warmup).expect("kind");
        store
            .set_set_effort(&first, Some(Effort::Rpe(7.5)))
            .expect("effort");
        assert!(
            store
                .set_set_effort(&first, Some(Effort::Rpe(7.2)))
                .is_err()
        );
        store
            .set_set_note(&first, Some("  synthetic grip  ".into()))
            .expect("note");
        assert!(
            store
                .set_set_note(&first, Some("x".repeat(MAX_SET_NOTE_CHARS + 1)))
                .is_err()
        );
        store
            .set_exercise_note(&exercise, Some("Synthetic cue".into()))
            .expect("exercise note");
        assert!(
            store
                .set_exercise_note(&exercise, Some("x".repeat(MAX_EXERCISE_NOTE_CHARS + 1)))
                .is_err()
        );
        store
            .set_workout_note(Some("Synthetic session".into()))
            .expect("workout note");
        assert!(
            store
                .set_workout_note(Some("x".repeat(MAX_WORKOUT_NOTE_CHARS + 1)))
                .is_err()
        );
        store.add_set(&exercise).expect("add");

        let saved = store.archive().expect("archive").workouts.remove(0);
        let sets = &saved.exercises[0].sets;
        assert_eq!(
            (sets[0].kind, sets[0].effort, sets[0].note.as_deref()),
            (
                SetKind::Warmup,
                Some(Effort::Rpe(7.5)),
                Some("synthetic grip")
            )
        );
        assert_eq!(sets.last().expect("added").kind, sets[sets.len() - 2].kind);
        assert_eq!(saved.exercises[0].note.as_deref(), Some("Synthetic cue"));
        assert_eq!(saved.note.as_deref(), Some("Synthetic session"));

        store
            .set_set_note(&first, Some("   ".into()))
            .expect("clear");
        store.set_set_effort(&first, None).expect("clear effort");
        let cleared = store.archive().expect("archive").workouts.remove(0);
        assert_eq!(
            (
                cleared.exercises[0].sets[0].note.clone(),
                cleared.exercises[0].sets[0].effort
            ),
            (None, None)
        );

        let exported = store.export_backup(PHRASE.into()).expect("export");
        let restored = Database::create_restored(
            &directory.path().join("restored.sqlite"),
            &DatabaseKey::from_bytes(&[99; 32]),
            exported,
            PHRASE.into(),
        )
        .expect("restore");
        assert_eq!(
            restored.archive().expect("archive"),
            store.archive().expect("archive")
        );
    }

    #[test]
    fn version_three_backups_read_existing_sets_as_working() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema4.sqlite");
        let store = fixture(&path, "Synthetic schema four");
        let expected = store.archive().expect("archive");
        let raw: String = store
            .connection
            .query_row("SELECT body FROM workouts", [], |row| row.get(0))
            .expect("body");
        assert!(
            !raw.contains("kind") && !raw.contains("note"),
            "defaults are not written"
        );
        store.close().map_err(|(_, e)| e).expect("close");
        let upgraded = reopen(&path).expect("upgrade");
        let archive = upgraded.archive().expect("archive");
        assert_eq!(archive, expected);
        assert!(
            archive.workouts[0].exercises[0]
                .sets
                .iter()
                .all(|set| set.kind == SetKind::Working
                    && set.effort.is_none()
                    && set.note.is_none())
        );
        let mut json = serde_json::to_value(&expected).expect("json");
        json["version"] = 3.into();
        assert_eq!(
            parse_archive(&serde_json::to_vec(&json).expect("v3")).expect("v3 parse"),
            expected
        );
    }

    fn draft_for(exercise_id: &str, name: &str, measure: rook_core::MeasureType) -> ExerciseDraft {
        ExerciseDraft {
            id: None,
            exercise_id: Some(exercise_id.into()),
            name: name.into(),
            sets: 2,
            reps: 0,
            weight_kg: 0.0,
            rest_seconds: 60,
            measure: Some(measure),
            target_seconds: None,
            target_distance: None,
            distance_unit: None,
        }
    }

    #[test]
    fn measures_log_tailored_values_and_round_trip_exactly_through_backups() {
        use rook_core::{DistancePatch, DistanceUnit, LoadPatch, MeasureType, WeightUnit};
        let directory = TempDir::new().expect("fixture");
        let mut store =
            Database::create(&directory.path().join("store.sqlite"), &key()).expect("store");
        store
            .save_routine(
                None,
                "Synthetic mixed".into(),
                vec![
                    ExerciseDraft {
                        target_seconds: Some(45),
                        ..draft_for("rook:plank", "Plank", MeasureType::Duration)
                    },
                    ExerciseDraft {
                        reps: 8,
                        ..draft_for("rook:pull-up", "Pull-up", MeasureType::BodyweightReps)
                    },
                    ExerciseDraft {
                        target_seconds: Some(1_500),
                        target_distance: Some(3.1),
                        distance_unit: Some(DistanceUnit::Mi),
                        ..draft_for("rook:running", "Running", MeasureType::DistanceDuration)
                    },
                    // Typed for the wrong measure: replaced by the exercise's defaults.
                    ExerciseDraft {
                        reps: 5,
                        weight_kg: 40.0,
                        ..draft_for(
                            "rook:farmers-carry",
                            "Farmer's carry",
                            MeasureType::WeightReps,
                        )
                    },
                ],
            )
            .expect("routine");
        let routine = store.archive().expect("archive").routines.remove(0);
        let carry = &routine.exercises[3];
        assert_eq!(
            (carry.measure, carry.reps, carry.distance_unit),
            (MeasureType::Distance, 0, Some(DistanceUnit::M))
        );
        assert!(
            store
                .save_routine(
                    None,
                    "Synthetic invalid".into(),
                    vec![ExerciseDraft {
                        reps: 5,
                        ..draft_for("rook:plank", "Plank", MeasureType::Duration)
                    }],
                )
                .is_err(),
            "reps are not a duration target"
        );

        store.start_workout(&routine.id).expect("start");
        let workout = store.archive().expect("archive").workouts.remove(0);
        let (plank, pull, run) = (
            &workout.exercises[0],
            &workout.exercises[1],
            &workout.exercises[2],
        );
        assert_eq!(
            (plank.measure, plank.sets[0].seconds),
            (MeasureType::Duration, Some(45))
        );
        assert_eq!(run.sets[0].distance_unit, Some(DistanceUnit::Mi));
        assert_eq!(
            rook_core::display_distance(run.sets[0].distance_m.expect("m"), DistanceUnit::Mi),
            3.1
        );
        let patch = |load, reps| SetPatch {
            load,
            reps,
            ..SetPatch::default()
        };
        assert!(
            store
                .update_set(&plank.sets[0].id, patch(None, Some(5)), None)
                .is_err(),
            "duration rejects reps"
        );
        store
            .update_set(
                &pull.sets[0].id,
                patch(
                    Some(LoadPatch::Set {
                        value: -20.0,
                        unit: WeightUnit::Lb,
                    }),
                    Some(6),
                ),
                Some(true),
            )
            .expect("assisted");
        store
            .update_set(
                &run.sets[1].id,
                SetPatch {
                    distance: Some(DistancePatch {
                        value: 5.0,
                        unit: DistanceUnit::Km,
                    }),
                    seconds: Some(1_490),
                    ..SetPatch::default()
                },
                Some(true),
            )
            .expect("run");
        store.add_set(&run.id).expect("add");
        let logged = store.archive().expect("archive").workouts.remove(0);
        let pull_set = &logged.exercises[1].sets[0];
        assert_eq!(
            (
                rook_core::display_load(pull_set.weight_kg, WeightUnit::Lb),
                pull_set.weight_unit
            ),
            (-20.0, Some(WeightUnit::Lb))
        );
        let added = logged.exercises[2].sets.last().expect("added");
        assert_eq!(
            (added.distance_m, added.distance_unit, added.seconds),
            (Some(5_000.0), Some(DistanceUnit::Km), Some(1_490))
        );
        assert_eq!(logged.volume_kg(), 0.0, "no weight × reps work");

        let exported = store.export_backup(PHRASE.into()).expect("export");
        let restored = Database::create_restored(
            &directory.path().join("restored.sqlite"),
            &DatabaseKey::from_bytes(&[99; 32]),
            exported,
            PHRASE.into(),
        )
        .expect("restore");
        assert_eq!(
            restored.archive().expect("archive"),
            store.archive().expect("archive")
        );
    }

    #[test]
    fn changing_an_exercise_measure_resets_its_routine_targets_and_keeps_history() {
        use rook_core::MeasureType;
        let directory = TempDir::new().expect("fixture");
        let mut store = fixture(&directory.path().join("store.sqlite"), "Synthetic");
        let id = store.archive().expect("archive").workouts[0].exercises[0].sets[0]
            .id
            .clone();
        store.set_completed(&id, true).expect("complete");
        store.finish_workout().expect("finish");
        let before = store.archive().expect("archive");
        let exercise = before.exercises[0].clone();
        store
            .update_exercise(
                &exercise.id,
                ExerciseInput {
                    measure: MeasureType::Duration,
                    ..exercise_input(&exercise.name)
                },
            )
            .expect("measure change");
        let after = store.archive().expect("archive");
        let plan = &after.routines[0].exercises[0];
        assert_eq!(
            (
                plan.measure,
                plan.reps,
                plan.weight_kg,
                plan.target_seconds,
                plan.sets,
                plan.rest_seconds
            ),
            (MeasureType::Duration, 0, 0.0, Some(60), 2, 90)
        );
        assert_eq!(
            after.workouts, before.workouts,
            "history keeps its performed measure"
        );
        store
            .start_workout(&after.routines[0].id)
            .expect("start with new measure");
        let active = store.archive().expect("archive").workouts.remove(0);
        assert_eq!(
            (
                active.exercises[0].measure,
                active.exercises[0].sets[0].seconds,
                active.exercises[0].sets[0].reps
            ),
            (MeasureType::Duration, Some(60), 0),
            "weight × reps history does not prefill a duration set"
        );
    }

    /// 0.02 lb in kg; the default serde_json parser reads it one ULP off.
    const ROUNDING_SENSITIVE_KG: f64 = 0.009_071_847_400_000_001;

    /// A library in lb whose sets hold a value only exact float parsing keeps.
    fn lb_store(path: &Path) -> Database {
        let mut store = fixture(path, "Synthetic lb");
        let id = store.archive().expect("archive").workouts[0].exercises[0].sets[0]
            .id
            .clone();
        store.set_completed(&id, true).expect("complete");
        let bodies: Vec<(String, String)> = {
            let mut statement = store
                .connection
                .prepare("SELECT id, body FROM workouts")
                .expect("select");
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .expect("rows")
                .map(|row| row.expect("row"))
                .collect()
        };
        for (id, body) in bodies {
            let mut json: serde_json::Value = serde_json::from_str(&body).expect("json");
            for exercise in json["exercises"].as_array_mut().expect("exercises") {
                for set in exercise["sets"].as_array_mut().expect("sets") {
                    set["weight_unit"] = serde_json::json!("Lb");
                    set["weight_kg"] = serde_json::json!(ROUNDING_SENSITIVE_KG);
                }
            }
            store
                .connection
                .execute(
                    "UPDATE workouts SET body = ?2 WHERE id = ?1",
                    params![id, json.to_string()],
                )
                .expect("lb values");
        }
        store
            .connection
            .execute(
                "UPDATE settings SET body = '{\"unit\":\"Lb\",\"rest_alerts\":false}' WHERE id = 1",
                [],
            )
            .expect("lb setting");
        store
    }

    #[test]
    fn stored_values_survive_being_reread_and_rewritten_bit_for_bit() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("lb.sqlite");
        let mut store = lb_store(&path);
        let id = store.archive().expect("archive").workouts[0].exercises[0].sets[1]
            .id
            .clone();
        // Rewrites the workout from its parsed record.
        store.set_completed(&id, true).expect("complete");
        store.close().map_err(|(_, e)| e).expect("close");
        let archive = reopen(&path).expect("reopen").archive().expect("archive");
        assert!(
            archive
                .workouts
                .iter()
                .flat_map(|workout| &workout.exercises)
                .flat_map(|exercise| &exercise.sets)
                .all(|set| set.weight_kg.to_bits() == ROUNDING_SENSITIVE_KG.to_bits()),
            "serde_json float_roundtrip keeps stored values"
        );
    }

    #[test]
    fn version_four_backups_take_entered_units_from_their_own_settings() {
        let directory = TempDir::new().expect("fixture");
        let expected = lb_store(&directory.path().join("lb.sqlite"))
            .archive()
            .expect("archive");
        let mut json = serde_json::to_value(&expected).expect("json");
        json["version"] = 4.into();
        for workout in json["workouts"].as_array_mut().expect("workouts") {
            for exercise in workout["exercises"].as_array_mut().expect("exercises") {
                for set in exercise["sets"].as_array_mut().expect("sets") {
                    set.as_object_mut().expect("set").remove("weight_unit");
                }
            }
        }
        let parsed = parse_archive(&serde_json::to_vec(&json).expect("v4")).expect("v4 parse");
        assert_eq!(parsed, expected, "lb backup keeps lb on any device");
        for version in [5, ARCHIVE_VERSION] {
            let mut current = json.clone();
            current["version"] = version.into();
            assert!(
                parse_archive(&serde_json::to_vec(&current).expect("current")).is_err(),
                "version {version} archives must carry entered units"
            );
        }
    }

    #[test]
    fn version_five_archives_read_unchanged() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema6.sqlite");
        let mut store = fixture(&path, "Synthetic schema six");
        let id = store.archive().expect("archive").workouts[0].exercises[0].sets[0]
            .id
            .clone();
        store.set_completed(&id, true).expect("complete");
        store.finish_workout().expect("finish");
        let expected = store.archive().expect("archive");
        let bodies: Vec<String> = read_bodies(&store.connection, "SELECT body FROM workouts")
            .map(|workouts: Vec<serde_json::Value>| {
                workouts.iter().map(ToString::to_string).collect()
            })
            .expect("bodies");
        store.close().map_err(|(_, e)| e).expect("close");
        let upgraded = reopen(&path).expect("upgrade");
        assert_eq!(upgraded.archive().expect("archive"), expected);
        let after: Vec<String> = read_bodies(&upgraded.connection, "SELECT body FROM workouts")
            .map(|workouts: Vec<serde_json::Value>| {
                workouts.iter().map(ToString::to_string).collect()
            })
            .expect("bodies");
        assert_eq!(after, bodies, "reopening rewrites no records");
        assert!(expected.workouts[0].routine_id.is_some());
        let mut json = serde_json::to_value(&expected).expect("json");
        json["version"] = 5.into();
        assert_eq!(
            parse_archive(&serde_json::to_vec(&json).expect("v5")).expect("v5 parse"),
            expected
        );
    }

    #[test]
    fn version_six_archives_keep_legacy_rest_deadlines() {
        {
            let directory = TempDir::new().expect("fixture");
            let path = directory.path().join("schema7.sqlite");
            let mut store = fixture(&path, "Synthetic schema seven");
            let id = store.archive().expect("archive").workouts[0].exercises[0].sets[0]
                .id
                .clone();
            store.set_completed(&id, true).expect("complete");
            // A rest saved before archive 7: a deadline without a start or trigger.
            let mut legacy = store.active().expect("active");
            legacy.rest_start_ms = None;
            legacy.rest_set_id = None;
            store.store_workout(&legacy).expect("legacy rest");
            let expected = store.archive().expect("archive");
            assert!(expected.workouts[0].rest_end_ms.is_some());
            store.close().map_err(|(_, e)| e).expect("close");
            let mut upgraded = reopen(&path).expect("upgrade");
            assert_eq!(upgraded.archive().expect("archive"), expected);
            upgraded.adjust_rest(15).expect("legacy rest adjusts");
            assert!(upgraded.start_rest().is_err(), "no trigger set to restart");

            let mut json = serde_json::to_value(&expected).expect("json");
            json["version"] = 6.into();
            assert_eq!(
                parse_archive(&serde_json::to_vec(&json).expect("v6")).expect("v6 parse"),
                expected
            );
        }
    }

    #[test]
    fn fresh_stores_start_at_the_migration_sets_last_step() {
        let directory = TempDir::new().expect("fixture");
        let store =
            Database::create(&directory.path().join("fresh.sqlite"), &key()).expect("fresh store");
        assert_eq!(
            library::MIGRATIONS
                .progress(&store.connection)
                .expect("progress"),
            kafkade_store::Progress::At { step: 3, last: 3 }
        );
        let archive = store.archive().expect("archive");
        assert!(archive.exercises.is_empty() && archive.routines.is_empty());
        assert!(archive.workouts.is_empty() && archive.layout.unfiled.is_empty());
        assert_eq!(
            store.archive().expect("archive").settings,
            Settings::default()
        );
    }

    #[test]
    fn merging_moves_remembered_rest_and_survives_reopening() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("merge-rest.sqlite");
        let mut store = fixture(&path, "Synthetic merge rest");
        let input = |name: &str| ExerciseInput {
            name: name.into(),
            measure: rook_core::MeasureType::WeightReps,
            equipment: None,
            primary_muscles: Vec::new(),
            secondary_muscles: Vec::new(),
        };
        let mut ids = [
            store.create_exercise(input("Synthetic a")).expect("a"),
            store.create_exercise(input("Synthetic b")).expect("b"),
        ];
        ids.sort();
        let target = store.create_exercise(input("Synthetic target")).expect("t");
        for (id, seconds) in [(&ids[1], 45), (&ids[0], 150)] {
            let row = store.add_workout_exercise(id).expect("add");
            store.set_exercise_rest(&row, seconds).expect("rest");
        }
        assert_eq!(
            store
                .archive()
                .expect("archive")
                .settings
                .rest_defaults
                .len(),
            2
        );
        let sources = vec![ids[1].clone(), ids[0].clone()];
        let preview = store.merge_preview(&sources, &target).expect("preview");
        store
            .merge_exercises(&sources, &target, &preview.fingerprint)
            .expect("merge");
        store.close().map_err(|(_, e)| e).expect("close");
        let reopened = reopen(&path).expect("reopen");
        let defaults = reopened.archive().expect("archive").settings.rest_defaults;
        assert_eq!(
            defaults.into_iter().collect::<Vec<_>>(),
            vec![(target, 150)],
            "the smallest source ID's rest moves to the target"
        );
    }

    #[test]
    fn version_two_archives_upgrade_while_newer_ones_are_refused() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema3.sqlite");
        let store = fixture(&path, "Synthetic schema three");
        let expected = store.archive().expect("archive");
        store.close().map_err(|(_, e)| e).expect("close");
        let upgraded = reopen(&path).expect("upgrade");
        assert_eq!(upgraded.archive().expect("archive"), expected);

        let mut json = serde_json::to_value(&expected).expect("json");
        json["version"] = 2.into();
        let parsed = parse_archive(&serde_json::to_vec(&json).expect("v2")).expect("v2 parse");
        assert_eq!(parsed, expected);
        json["version"] = (ARCHIVE_VERSION + 1).into();
        assert!(matches!(
            parse_archive(&serde_json::to_vec(&json).expect("newer")),
            Err(DataError::Backup(_))
        ));
    }

    #[test]
    fn receipt_commits_with_archive_and_is_not_portable() {
        let directory = TempDir::new().expect("fixture");
        let source = fixture(&directory.path().join("source.sqlite"), "Synthetic B");
        let expected = source.archive().expect("archive");
        let backup = source.export_backup(PHRASE.into()).expect("backup");
        let target = directory.path().join("target.sqlite");
        assert!(
            Database::create_restored_with_id(
                &target,
                &key(),
                backup.clone(),
                "wrong".into(),
                RECEIPT.into()
            )
            .is_err()
        );
        assert!(!target.exists(), "a wrong passphrase leaves no library");
        let destination = Database::create_restored_with_id(
            &target,
            &key(),
            backup.clone(),
            PHRASE.into(),
            RECEIPT.into(),
        )
        .expect("restore");
        assert_eq!(destination.archive().expect("archive"), expected);
        assert_eq!(
            destination.restore_receipt().expect("receipt").as_deref(),
            Some(RECEIPT)
        );
        let portable = destination.export_backup(PHRASE.into()).expect("portable");
        let decrypted = decrypt_backup(&portable, PHRASE.into()).expect("decrypt");
        assert_eq!(decrypted, expected);
        assert!(
            !serde_json::to_string(&decrypted)
                .expect("json")
                .contains(RECEIPT)
        );
        let recovered = Database::create_restored_with_id(
            &directory.path().join("candidate.sqlite"),
            &DatabaseKey::from_bytes(&[99; 32]),
            backup,
            PHRASE.into(),
            RECEIPT.into(),
        )
        .expect("candidate");
        assert_eq!(recovered.archive().expect("archive"), expected);
        assert_eq!(
            recovered.restore_receipt().expect("receipt").as_deref(),
            Some(RECEIPT)
        );
    }

    #[test]
    fn encrypted_and_decrypted_size_limits_are_exact() {
        let encrypted_limit = MAX_BACKUP_BYTES + 1024 * 1024;
        assert!(matches!(
            decrypt_backup(&vec![0; encrypted_limit], PHRASE.into()),
            Err(DataError::Crypto)
        ));
        assert!(matches!(
            decrypt_backup(&vec![0; encrypted_limit + 1], PHRASE.into()),
            Err(DataError::Backup(_))
        ));
        for extra in [0, 1] {
            let mut plaintext = vec![b' '; MAX_BACKUP_BYTES + extra];
            let end = plaintext.len();
            plaintext[end - 2..].copy_from_slice(b"{}");
            let encryptor =
                age::Encryptor::with_user_passphrase(SecretString::from(PHRASE.to_owned()));
            let mut ciphertext = Vec::new();
            let mut writer = encryptor.wrap_output(&mut ciphertext).expect("age writer");
            writer.write_all(&plaintext).expect("synthetic payload");
            writer.finish().expect("finish");
            let failure =
                decrypt_backup(&ciphertext, PHRASE.into()).expect_err("invalid/oversized archive");
            if extra == 0 {
                assert!(
                    matches!(failure, DataError::Backup(message) if message == "The backup record format is invalid.")
                );
            } else {
                assert!(
                    matches!(failure, DataError::Backup(message) if message == "The decrypted backup exceeds the prototype's size limit.")
                );
            }
        }
    }

    #[test]
    fn transaction_worker() {
        let Some((boundary, root)) = child::role() else {
            return;
        };
        let root = root.as_path();
        let committed = boundary == "committed";
        let archive = decrypt_backup(
            &std::fs::read(root.join("backup.age")).expect("backup"),
            PHRASE.into(),
        )
        .expect("archive");
        let mut database = reopen(&root.join("target.sqlite")).expect("open");
        database
            .replace_archive_observed(&archive, Some(RECEIPT), |after_commit| {
                if after_commit == committed {
                    // Held at the boundary until the parent kills this process.
                    child::ready();
                    child::wait_until_done();
                }
            })
            .expect("restore");
    }

    #[test]
    fn process_termination_preserves_archive_and_receipt_atomicity() {
        for committed in [false, true] {
            let directory = TempDir::new().expect("fixture");
            let source = fixture(&directory.path().join("source.sqlite"), "Synthetic B");
            let expected = source.archive().expect("archive");
            std::fs::write(
                directory.path().join("backup.age"),
                source.export_backup(PHRASE.into()).expect("backup"),
            )
            .expect("file");
            let destination = fixture(&directory.path().join("target.sqlite"), "Synthetic A");
            let original = destination.archive().expect("archive");
            destination.close().map_err(|(_, e)| e).expect("close");
            // Starting waits until the worker holds its boundary.
            Child::start(
                "recovery_tests::transaction_worker",
                if committed { "committed" } else { "open" },
                directory.path(),
            )
            .kill();
            let reopened = reopen(&directory.path().join("target.sqlite")).expect("reopen");
            assert_eq!(
                reopened.archive().expect("archive"),
                if committed { expected } else { original }
            );
            assert_eq!(
                reopened.restore_receipt().expect("receipt").as_deref(),
                if committed { Some(RECEIPT) } else { None }
            );
        }
    }

    /// A store with a finished synthetic workout and no active one.
    fn finished_fixture(path: &Path, label: &str) -> (Database, String) {
        let mut store = fixture(path, label);
        let id = store.archive().expect("archive").workouts[0].exercises[0].sets[0]
            .id
            .clone();
        store.set_completed(&id, true).expect("complete");
        store.finish_workout().expect("finish");
        let workout = store.archive().expect("archive").workouts[0].id.clone();
        (store, workout)
    }

    #[test]
    fn version_seven_archives_read_unchanged() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema8.sqlite");
        let (store, _) = finished_fixture(&path, "Synthetic schema eight");
        let expected = store.archive().expect("archive");
        let bodies: Vec<String> = read_bodies(&store.connection, "SELECT body FROM workouts")
            .map(|workouts: Vec<serde_json::Value>| {
                workouts.iter().map(ToString::to_string).collect()
            })
            .expect("bodies");
        store.close().map_err(|(_, e)| e).expect("close");

        let upgraded = reopen(&path).expect("upgrade");
        assert_eq!(upgraded.archive().expect("archive"), expected);
        let after: Vec<String> = read_bodies(&upgraded.connection, "SELECT body FROM workouts")
            .map(|workouts: Vec<serde_json::Value>| {
                workouts.iter().map(ToString::to_string).collect()
            })
            .expect("bodies");
        assert_eq!(after, bodies, "reopening rewrites no records");

        let mut json = serde_json::to_value(&expected).expect("json");
        for version in [5, 6, 7] {
            json["version"] = version.into();
            assert_eq!(
                parse_archive(&serde_json::to_vec(&json).expect("older")).expect("parse"),
                expected,
                "version {version} reads unchanged"
            );
        }
    }

    #[test]
    fn version_eight_archives_read_with_default_plates() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema9.sqlite");
        let (store, _) = finished_fixture(&path, "Synthetic schema nine");
        let expected = store.archive().expect("archive");
        assert!(expected.settings.plates.is_default());
        let settings: String = store
            .connection
            .query_row("SELECT body FROM settings WHERE id = 1", [], |row| {
                row.get(0)
            })
            .expect("settings");
        assert!(
            !settings.contains("plates"),
            "default inventories are not written"
        );
        store.close().map_err(|(_, e)| e).expect("close");

        let mut upgraded = reopen(&path).expect("upgrade");
        assert_eq!(upgraded.archive().expect("archive"), expected);

        let mut json = serde_json::to_value(&expected).expect("json");
        for version in [5, 6, 7, 8] {
            json["version"] = version.into();
            let parsed = parse_archive(&serde_json::to_vec(&json).expect("older")).expect("parse");
            assert_eq!(parsed, expected, "version {version} reads unchanged");
            assert!(parsed.settings.plates.is_default());
        }
        json["version"] = (ARCHIVE_VERSION + 1).into();
        let newer = parse_archive(&serde_json::to_vec(&json).expect("newer"));
        assert!(matches!(newer, Err(DataError::Backup(message)) if message.contains("newer")));

        let mut inventory = rook_core::PlateInventory::default_kg();
        inventory.plates[0].count = 2;
        upgraded
            .replace_plate_inventory(WeightUnit::Kg, inventory.clone())
            .expect("inventory");
        let changed = upgraded.archive().expect("archive");
        assert_eq!(changed.settings.plates.kg, inventory);
        let json = serde_json::to_vec(&changed).expect("json");
        assert_eq!(parse_archive(&json).expect("round trip"), changed);
    }

    #[test]
    fn version_nine_archives_read_with_the_default_scheme() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema10.sqlite");
        let (store, _) = finished_fixture(&path, "Synthetic schema ten");
        let expected = store.archive().expect("archive");
        assert!(expected.settings.warmups.is_default());
        let settings: String = store
            .connection
            .query_row("SELECT body FROM settings WHERE id = 1", [], |row| {
                row.get(0)
            })
            .expect("settings");
        assert!(
            !settings.contains("warmups"),
            "the default scheme is not written"
        );
        let json = serde_json::to_string(&expected).expect("json");
        assert!(!json.contains("generated"), "no generated sets, no field");
        store.close().map_err(|(_, e)| e).expect("close");

        let mut upgraded = reopen(&path).expect("upgrade");
        assert_eq!(upgraded.archive().expect("archive"), expected);

        let mut json = serde_json::to_value(&expected).expect("json");
        for version in [5, 6, 7, 8, 9] {
            json["version"] = version.into();
            let parsed = parse_archive(&serde_json::to_vec(&json).expect("older")).expect("parse");
            assert_eq!(parsed, expected, "version {version} reads unchanged");
            assert!(parsed.settings.warmups.is_default());
        }
        json["version"] = (ARCHIVE_VERSION + 1).into();
        let newer = parse_archive(&serde_json::to_vec(&json).expect("newer"));
        assert!(matches!(newer, Err(DataError::Backup(message)) if message.contains("newer")));

        let scheme = WarmupScheme {
            steps: vec![rook_core::WarmupStep {
                percent: Some(50),
                reps: 5,
            }],
        };
        upgraded
            .replace_warmup_scheme(scheme.clone())
            .expect("scheme");
        let mut changed = upgraded.archive().expect("archive");
        assert_eq!(changed.settings.warmups, scheme);
        let set = &mut changed.workouts[0].exercises[0].sets[0];
        (set.kind, set.generated) = (SetKind::Warmup, true);
        let json = serde_json::to_vec(&changed).expect("json");
        assert_eq!(parse_archive(&json).expect("round trip"), changed);

        changed.workouts[0].exercises[0].sets[0].kind = SetKind::Working;
        let json = serde_json::to_vec(&changed).expect("json");
        assert!(
            matches!(parse_archive(&json), Err(DataError::Backup(message)) if message.contains("invalid records")),
            "a generated set must be a warm-up"
        );
    }

    #[test]
    fn history_save_worker() {
        let Some((boundary, root)) = child::role() else {
            return;
        };
        let root = root.as_path();
        let committed = boundary == "committed";
        let workout = std::fs::read_to_string(root.join("workout")).expect("id");
        let mut database = reopen(&root.join("target.sqlite")).expect("open");
        let mut edit = database.begin_history_edit(&workout).expect("begin");
        let set = edit.workout().exercises[0].sets[0].id.clone();
        edit.set_kind(&set, SetKind::Drop).expect("edit");
        let now = edit.workout().finished_ms.expect("finished") + 1_000;
        database
            .save_history_edit_observed(&edit, now, |after_commit| {
                if after_commit == committed {
                    // Held at the boundary until the parent kills this process.
                    child::ready();
                    child::wait_until_done();
                }
            })
            .expect("save");
    }

    #[test]
    fn process_termination_leaves_a_history_edit_saved_entirely_or_not_at_all() {
        for committed in [false, true] {
            let directory = TempDir::new().expect("fixture");
            let path = directory.path().join("target.sqlite");
            let (store, workout) = finished_fixture(&path, "Synthetic edit");
            let original = store.archive().expect("archive");
            let mut expected = original.clone();
            let edited = &mut expected.workouts[0];
            edited.exercises[0].sets[0].kind = SetKind::Drop;
            edited.edited_ms = Some(edited.finished_ms.expect("finished") + 1_000);
            store.close().map_err(|(_, e)| e).expect("close");
            std::fs::write(directory.path().join("workout"), &workout).expect("id");
            // Starting waits until the worker holds its boundary.
            Child::start(
                "recovery_tests::history_save_worker",
                if committed { "committed" } else { "open" },
                directory.path(),
            )
            .kill();
            let reopened = reopen(&path).expect("reopen");
            assert_eq!(
                reopened.archive().expect("archive"),
                if committed {
                    expected.clone()
                } else {
                    original
                }
            );
        }
    }

    /// Named routines, created in the given order, with one finished workout.
    fn named_routines(path: &Path, names: &[&str]) -> Database {
        let (mut store, _) = finished_fixture(path, names[0]);
        for name in &names[1..] {
            store
                .save_routine(
                    None,
                    (*name).into(),
                    vec![library_draft(Some("rook:barbell-bench-press"), "Bench")],
                )
                .expect("routine");
        }
        store
    }

    /// `archive` with the order versions before the arrangement showed: by
    /// lowercased name, ties by identifier.
    fn alphabetical(mut archive: Archive) -> Archive {
        let mut order: Vec<_> = archive
            .routines
            .iter()
            .map(|routine| (routine.name.to_lowercase(), routine.id.clone()))
            .collect();
        order.sort();
        archive.layout = RoutineLayout {
            folders: Vec::new(),
            unfiled: order.into_iter().map(|(_, id)| id).collect(),
        };
        archive
    }

    #[test]
    fn every_older_archive_gets_the_starting_order() {
        let directory = TempDir::new().expect("fixture");
        let mut store = named_routines(&directory.path().join("now.sqlite"), &["b", "A", "C"]);
        store.create_routine_folder("Folder", None).expect("folder");
        let current = store.archive().expect("archive");
        let expected = alphabetical(current.clone());
        // Version 11 introduced the arrangement, so from 11 on it is read as stored.
        for version in 2..11 {
            let mut json = serde_json::to_value(&current).expect("json");
            json["version"] = version.into();
            let ignored = serde_json::to_vec(&json).expect("with a layout");
            json.as_object_mut().expect("archive").remove("layout");
            let older = serde_json::to_vec(&json).expect("without one");
            for bytes in [&older, &older, &ignored] {
                assert_eq!(
                    parse_archive(bytes).expect("older"),
                    expected,
                    "version {version}"
                );
            }
        }
    }

    #[test]
    fn version_one_data_with_several_routines_gets_the_starting_order() {
        let mut legacy = legacy_archive();
        for name in ["b", "A"] {
            let mut routine = legacy.routines[0].clone();
            routine.id = new_id();
            routine.name = name.into();
            for plan in &mut routine.exercises {
                plan.id = new_id();
            }
            legacy.routines.push(routine);
        }
        let bytes = serde_json::to_vec(&legacy).expect("v1");
        let parsed = parse_archive(&bytes).expect("v1 parse");
        assert_eq!(parsed.layout.unfiled.len(), 3);
        assert_eq!(parsed, alphabetical(parsed.clone()));
        assert_eq!(parsed, parse_archive(&bytes).expect("second parse"));
    }

    #[test]
    fn archives_with_an_inconsistent_arrangement_are_refused_before_any_change() {
        type Change = fn(&mut serde_json::Value);
        let cases: [(&str, Change); 8] = [
            ("no layout", |json| {
                json.as_object_mut().expect("archive").remove("layout");
            }),
            ("missing routine", |json| {
                json["layout"]["unfiled"] = serde_json::json!([]);
            }),
            ("repeated routine", |json| {
                let id = json["layout"]["unfiled"][0].clone();
                json["layout"]["folders"][0]["routines"] = serde_json::json!([id]);
            }),
            ("unknown routine", |json| {
                json["layout"]["folders"][0]["routines"] = serde_json::json!([new_id()]);
            }),
            ("repeated folder ID", |json| {
                json["layout"]["folders"][1]["id"] = json["layout"]["folders"][0]["id"].clone();
            }),
            ("repeated folder name", |json| {
                json["layout"]["folders"][1]["name"] = "FIRST".into();
            }),
            ("blank folder name", |json| {
                json["layout"]["folders"][1]["name"] = "".into();
            }),
            ("unknown field", |json| {
                json["layout"]["extra"] = true.into();
            }),
        ];
        let directory = TempDir::new().expect("fixture");
        let mut store = named_routines(&directory.path().join("store.sqlite"), &["A"]);
        store.create_routine_folder("First", None).expect("first");
        store.create_routine_folder("Second", None).expect("second");
        let before = store.archive().expect("archive");
        for (rule, change) in cases {
            let mut json = serde_json::to_value(&before).expect("json");
            change(&mut json);
            let encryptor =
                age::Encryptor::with_user_passphrase(SecretString::from(PHRASE.to_owned()));
            let mut backup = Vec::new();
            let mut writer = encryptor.wrap_output(&mut backup).expect("age writer");
            writer
                .write_all(&serde_json::to_vec(&json).expect("bytes"))
                .expect("write");
            writer.finish().expect("finish");
            let path = directory.path().join("restored.sqlite");
            let refused = Database::create_restored(&path, &key(), backup, PHRASE.into());
            assert!(
                matches!(refused, Err(DataError::Backup(message)) if message.contains("invalid")),
                "{rule}"
            );
            assert!(!path.exists(), "{rule}: nothing was created");
        }

        let mut empty = serde_json::to_value(&before).expect("json");
        empty["routines"] = serde_json::json!([]);
        empty.as_object_mut().expect("archive").remove("layout");
        let empty = parse_archive(&serde_json::to_vec(&empty).expect("bytes")).expect("empty");
        assert_eq!(empty.layout, RoutineLayout::default());
    }

    #[test]
    fn folder_deletion_worker() {
        let Some((boundary, root)) = child::role() else {
            return;
        };
        let root = root.as_path();
        let committed = boundary == "committed";
        let folder = std::fs::read_to_string(root.join("folder")).expect("id");
        let mut database = reopen(&root.join("target.sqlite")).expect("open");
        database
            .delete_routine_folder_observed(&folder, true, |after_commit| {
                if after_commit == committed {
                    // Held at the boundary until the parent kills this process.
                    child::ready();
                    child::wait_until_done();
                }
            })
            .expect("delete");
    }

    #[test]
    fn process_termination_deletes_a_folder_and_its_routines_together_or_not_at_all() {
        for committed in [false, true] {
            let directory = TempDir::new().expect("fixture");
            let path = directory.path().join("target.sqlite");
            let mut store = named_routines(&path, &["A", "B", "C"]);
            let ids = store.archive().expect("archive").layout.unfiled;
            let folder = store
                .create_routine_folder("Folder", Some(&ids[0]))
                .expect("folder");
            store
                .move_routine(&ids[1], Some(&folder), None)
                .expect("move");
            let original = store.archive().expect("archive");
            let mut expected = original.clone();
            expected.routines.retain(|routine| routine.id == ids[2]);
            expected.layout.folders.clear();
            store.close().map_err(|(_, e)| e).expect("close");
            std::fs::write(directory.path().join("folder"), &folder).expect("id");
            // Starting waits until the worker holds its boundary.
            Child::start(
                "recovery_tests::folder_deletion_worker",
                if committed { "committed" } else { "open" },
                directory.path(),
            )
            .kill();
            let reopened = reopen(&path).expect("reopen");
            assert_eq!(
                reopened.archive().expect("archive"),
                if committed { expected } else { original }
            );
        }
    }

    /// A finished workout and a user exercise marked as imported by one batch (spec 012).
    fn with_import(mut archive: Archive) -> Archive {
        let batch = new_id();
        let mut exercise = rook_core::Exercise::user("Synthetic imported lift").expect("exercise");
        exercise.import_batch = Some(batch.clone());
        archive.exercises.push(exercise);
        let workout = archive
            .workouts
            .iter_mut()
            .find(|workout| workout.finished_ms.is_some())
            .expect("finished workout");
        workout.import_batch = Some(batch.clone());
        archive.imports.push(rook_core::ImportBatch {
            id: batch,
            source: rook_core::ImportSource::Strong,
            imported_ms: 1_767_225_600_000,
            workouts: vec![rook_core::ImportedWorkout {
                key: "2026-01-01 07:30:00\u{1f}synthetic".into(),
                digest: "a".repeat(64),
            }],
        });
        archive.validate().expect("valid");
        archive
    }

    #[test]
    fn migration_step_two_adds_imports_to_a_step_one_library_keeping_its_records() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("step1.sqlite");
        let app = library::app_id().expect("app");
        let old = kafkade_store::create(
            &path,
            &key(),
            &app,
            library::PROVIDER,
            &library::MIGRATIONS,
            1,
        )
        .expect("step 1 library");
        let exercise = rook_core::Exercise::user("Synthetic step one").expect("exercise");
        let connection = old.into_connection();
        connection
            .execute(
                "INSERT INTO exercises (id, body) VALUES (?1, ?2)",
                params![exercise.id, serde_json::to_string(&exercise).expect("json")],
            )
            .expect("insert");
        assert!(
            connection.prepare("SELECT 1 FROM imports").is_err(),
            "step 1 has no imports table"
        );
        drop(connection);

        let store = reopen(&path).expect("migrated");
        assert_eq!(
            library::MIGRATIONS
                .progress(&store.connection)
                .expect("progress"),
            kafkade_store::Progress::At { step: 3, last: 3 }
        );
        let archive = store.archive().expect("archive");
        assert_eq!(archive.exercises, vec![exercise]);
        assert!(archive.imports.is_empty());
    }

    /// Step 3 (spec 014, plan decision P1) runs on a step-2 library holding imports and keeps
    /// every record.
    #[test]
    fn migration_step_three_keeps_a_step_two_librarys_records_and_imports() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("step2.sqlite");
        let app = library::app_id().expect("app");
        let old = kafkade_store::create(
            &path,
            &key(),
            &app,
            library::PROVIDER,
            &library::MIGRATIONS,
            2,
        )
        .expect("step 2 library");
        let exercise = rook_core::Exercise::user("Synthetic step two").expect("exercise");
        let batch = rook_core::ImportBatch {
            id: rook_core::new_id(),
            source: rook_core::ImportSource::Strong,
            imported_ms: 1_767_225_600_000,
            workouts: vec![rook_core::ImportedWorkout {
                key: "2026-01-01 07:30:00\u{1f}synthetic".into(),
                digest: "a".repeat(64),
            }],
        };
        let connection = old.into_connection();
        connection
            .execute(
                "INSERT INTO exercises (id, body) VALUES (?1, ?2)",
                params![exercise.id, serde_json::to_string(&exercise).expect("json")],
            )
            .expect("insert");
        connection
            .execute(
                "INSERT INTO imports (id, body) VALUES (?1, ?2)",
                params![batch.id, serde_json::to_string(&batch).expect("json")],
            )
            .expect("insert");
        drop(connection);

        let store = reopen(&path).expect("migrated");
        assert_eq!(
            library::MIGRATIONS
                .progress(&store.connection)
                .expect("progress"),
            kafkade_store::Progress::At { step: 3, last: 3 }
        );
        let archive = store.archive().expect("archive");
        assert_eq!(archive.exercises, vec![exercise]);
        assert_eq!(archive.imports, vec![batch]);
    }

    #[test]
    fn imports_survive_backup_and_restore_and_older_archives_have_none() {
        let directory = TempDir::new().expect("fixture");
        let (mut store, _) = finished_fixture(&directory.path().join("source.sqlite"), "Synthetic");
        let archive = with_import(store.archive().expect("archive"));
        store.replace_archive(&archive, None).expect("write");
        let mut stored = store.archive().expect("archive");
        stored.sort_canonical();
        let mut expected = archive.clone();
        expected.sort_canonical();
        assert_eq!(stored, expected, "the store reads back batches and marks");

        let backup = store.export_backup(PHRASE.into()).expect("backup");
        let restored = Database::create_restored(
            &directory.path().join("restored.sqlite"),
            &key(),
            backup,
            PHRASE.into(),
        )
        .expect("restore");
        let mut restored = restored.archive().expect("archive");
        restored.sort_canonical();
        assert_eq!(restored, expected, "a version 13 backup keeps its imports");

        let (other, _) = finished_fixture(&directory.path().join("other.sqlite"), "Other");
        let replacement = other.archive().expect("archive");
        store.replace_archive(&replacement, None).expect("replace");
        assert!(
            store.archive().expect("archive").imports.is_empty(),
            "a restore replaces batches"
        );

        let mut json = serde_json::to_value(&archive).expect("json");
        json["version"] = 12.into();
        let twelve = parse_archive(&serde_json::to_vec(&json).expect("v12")).expect("parse");
        assert_eq!(twelve.version, ARCHIVE_VERSION);
        assert_eq!(twelve, archive, "version 12 reads unchanged as 13");

        let mut json = serde_json::to_value(&replacement).expect("json");
        json["version"] = 11.into();
        let older = parse_archive(&serde_json::to_vec(&json).expect("v11")).expect("parse");
        assert!(older.imports.is_empty());
        assert_eq!(older.version, ARCHIVE_VERSION);
        assert_eq!(older.workouts, replacement.workouts);
        assert_eq!(
            older.layout, replacement.layout,
            "version 11 keeps its arrangement"
        );
    }
}
