use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use age::secrecy::SecretString;
use rook_core::{
    ARCHIVE_VERSION, Archive, Effort, Exercise, ExerciseDraft, ExerciseInput, HistoryEdit,
    MAX_EXERCISE_NOTE_CHARS, MAX_SET_NOTE_CHARS, MAX_SETS, MAX_WORKOUT_NOTE_CHARS, MergePreview,
    PlateInventory, PreferencesPatch, Routine, RoutineLayout, SetKind, SetPatch, Settings,
    ValidationError, WarmupScheme, WeightUnit, Workout, WorkoutSet, apply_patch, catalog,
    clean_note, copy_values, create_user_exercise, edit_user_exercise, fill_entered_units,
    merge_exercises, merge_preview, migrate_v1, reset_targets_for, set_user_exercise_archived, v1,
    validate_id,
};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use thiserror::Error;
use zeroize::Zeroizing;

pub const MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;
/// Schemas 4–11 add no tables. Schema 4 records may reference bundled `rook:`
/// exercise IDs; schema 5 records may carry set kinds, effort, and notes;
/// schema 6 records carry measures and entered units; schema 7 workouts may
/// have no routine and an active workout may have no exercises; schema 8
/// workouts may carry pauses and rest starts, and settings rest preferences;
/// schema 9 finished workouts may carry a history edit mark (ADR 0015);
/// schema 10 settings may carry plate inventories and bar choices (spec 003);
/// schema 11 settings may carry a warm-up scheme and sets a generated mark
/// (spec 004). Schema 12 adds the `routine_layout` table, which holds the order
/// and folders of routines as one document (ADR 0016). Older binaries refuse
/// newer schemas instead of failing validation.
pub const SCHEMA_VERSION: u32 = 12;
const EXERCISE_CATALOG_SCHEMA: u32 = 3;
const ENTERED_UNITS_SCHEMA: u32 = 6;
const OPTIONAL_ROUTINES_SCHEMA: u32 = 7;
const PAUSES_SCHEMA: u32 = 8;
const EDIT_MARK_SCHEMA: u32 = 9;
const PLATES_SCHEMA: u32 = 10;
const WARMUPS_SCHEMA: u32 = 11;
const ROUTINE_LAYOUT_SCHEMA: u32 = 12;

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
}

const CREATE_ROUTINE_LAYOUT: &str =
    "CREATE TABLE routine_layout (id INTEGER PRIMARY KEY CHECK(id = 1), body TEXT NOT NULL);";

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open(path: &Path, key: Vec<u8>) -> Result<Self, DataError> {
        Self::open_with_mode(path, key, true, || {})
    }

    pub fn open_existing(path: &Path, key: Vec<u8>) -> Result<Self, DataError> {
        Self::open_with_mode(path, key, false, || {})
    }

    fn open_with_mode(
        path: &Path,
        key: Vec<u8>,
        create: bool,
        before_migration_commit: impl FnOnce(),
    ) -> Result<Self, DataError> {
        let key = Zeroizing::new(key);
        if key.len() != 32 {
            return Err(DataError::State("A 32-byte device key is required.".into()));
        }
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_FULL_MUTEX;
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let connection = Connection::open_with_flags(path, flags)?;
        let version: Option<String> = connection
            .query_row("PRAGMA cipher_version", [], |row| row.get(0))
            .optional()?;
        if version.is_none_or(|version| version.is_empty()) {
            return Err(DataError::State(
                "SQLCipher is unavailable. rook will not open an unencrypted store.".into(),
            ));
        }
        let encoded = Zeroizing::new(
            key.iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        );
        let raw_key = Zeroizing::new(format!("x'{}'", encoded.as_str()));
        connection.pragma_update(None, "key", raw_key.as_str())?;
        // Read before any schema writes: a wrong key must not initialize or reset a store.
        connection.query_row("SELECT count(*) FROM sqlite_master", [], |row| {
            row.get::<_, i64>(0)
        })?;
        let schema: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema == 0 && !create {
            return Err(DataError::ExistingStore(
                "The selected database is empty or unrecognized. Restore an encrypted backup."
                    .into(),
            ));
        }
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA temp_store = MEMORY;
             PRAGMA journal_mode = DELETE;
             PRAGMA synchronous = FULL;",
        )?;
        if schema > SCHEMA_VERSION {
            return Err(DataError::ExistingStore(
                "This database was created by a newer rook version.".into(),
            ));
        }
        let mut database = Self { connection };
        let mut before_migration_commit = Some(before_migration_commit);
        match schema {
            0 => database.connection.execute_batch(&format!(
                "BEGIN IMMEDIATE;
                 CREATE TABLE exercises (id TEXT PRIMARY KEY, body TEXT NOT NULL);
                 CREATE TABLE routines (id TEXT PRIMARY KEY, body TEXT NOT NULL);
                 CREATE TABLE workouts (
                    id TEXT PRIMARY KEY,
                    started_ms INTEGER NOT NULL,
                    finished_ms INTEGER,
                    body TEXT NOT NULL
                 );
                 CREATE UNIQUE INDEX one_active_workout ON workouts((1))
                    WHERE finished_ms IS NULL;
                 CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK(id = 1), body TEXT NOT NULL);
                 INSERT INTO settings VALUES (1, '{{\"unit\":\"Kg\",\"rest_alerts\":false}}');
                 CREATE TABLE restore_metadata (
                    id INTEGER PRIMARY KEY CHECK(id = 1), operation_id TEXT
                 );
                 INSERT INTO restore_metadata VALUES (1, NULL);
                 {CREATE_ROUTINE_LAYOUT}
                 INSERT INTO routine_layout VALUES (1, '{{\"folders\":[],\"unfiled\":[]}}');
                 PRAGMA user_version = {SCHEMA_VERSION};
                 COMMIT;"
            ))?,
            1 => {
                database.connection.execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE restore_metadata (
                        id INTEGER PRIMARY KEY CHECK(id = 1), operation_id TEXT
                     );
                     INSERT INTO restore_metadata VALUES (1, NULL);
                     PRAGMA user_version = 2;
                     COMMIT;",
                )?;
                database.migrate_exercise_catalog(before_migration_commit.take())?;
            }
            2 => database.migrate_exercise_catalog(before_migration_commit.take())?,
            _ => {}
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if (EXERCISE_CATALOG_SCHEMA..ENTERED_UNITS_SCHEMA).contains(&schema) {
            database.migrate_entered_units(before_migration_commit.take())?;
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema == ENTERED_UNITS_SCHEMA {
            database.bump_schema(OPTIONAL_ROUTINES_SCHEMA, before_migration_commit.take())?;
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema == OPTIONAL_ROUTINES_SCHEMA {
            database.bump_schema(PAUSES_SCHEMA, before_migration_commit.take())?;
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema == PAUSES_SCHEMA {
            database.bump_schema(EDIT_MARK_SCHEMA, before_migration_commit.take())?;
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema == EDIT_MARK_SCHEMA {
            database.bump_schema(PLATES_SCHEMA, before_migration_commit.take())?;
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema == PLATES_SCHEMA {
            database.bump_schema(WARMUPS_SCHEMA, before_migration_commit.take())?;
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema == WARMUPS_SCHEMA {
            database.migrate_routine_layout(before_migration_commit.take())?;
        }
        database.restore_receipt()?;
        Ok(database)
    }

    /// Schema 2 to 3: one transaction converts embedded exercises into catalog
    /// records. Interruption before commit leaves the schema 2 store intact.
    fn migrate_exercise_catalog(
        &mut self,
        before_commit: Option<impl FnOnce()>,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let settings_json: String =
            transaction.query_row("SELECT body FROM settings WHERE id = 1", [], |row| {
                row.get(0)
            })?;
        let routines = read_bodies::<v1::Routine>(&transaction, "SELECT body FROM routines")?;
        let workouts = read_bodies::<v1::Workout>(&transaction, "SELECT body FROM workouts")?;
        let archive = migrate_v1(v1::Archive {
            version: 1,
            settings: serde_json::from_str(&settings_json)?,
            routines,
            workouts,
        })?;
        transaction
            .execute_batch("CREATE TABLE exercises (id TEXT PRIMARY KEY, body TEXT NOT NULL);")?;
        write_records(&transaction, &archive)?;
        transaction.pragma_update(None, "user_version", EXERCISE_CATALOG_SCHEMA)?;
        if let Some(before_commit) = before_commit {
            before_commit();
        }
        transaction.commit()?;
        Ok(())
    }

    /// Schemas 6 to 7 through 10 to 11: records are unchanged; the version
    /// marks stores that may hold workouts without a routine (7), pauses and
    /// rest preferences (8), history edit marks (9), plate inventories (10),
    /// or warm-up schemes and generated sets (11), so older binaries refuse them.
    fn bump_schema(
        &mut self,
        version: u32,
        before_commit: Option<impl FnOnce()>,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        read_archive_before_layout(&transaction)?;
        transaction.pragma_update(None, "user_version", version)?;
        if let Some(before_commit) = before_commit {
            before_commit();
        }
        transaction.commit()?;
        Ok(())
    }

    /// Schema 11 to 12: one transaction adds the arrangement, with routines in
    /// the order shown before (ADR 0016). Every other row is unchanged.
    fn migrate_routine_layout(
        &mut self,
        before_commit: Option<impl FnOnce()>,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let archive = read_archive_before_layout(&transaction)?;
        transaction.execute_batch(CREATE_ROUTINE_LAYOUT)?;
        write_layout(&transaction, &archive.layout)?;
        transaction.pragma_update(None, "user_version", ROUTINE_LAYOUT_SCHEMA)?;
        if let Some(before_commit) = before_commit {
            before_commit();
        }
        transaction.commit()?;
        Ok(())
    }

    /// Schemas 3–5 to 6: one transaction records the unit setting as the entered
    /// unit of every existing weight × reps set (ADR 0005). Records are decoded
    /// without validation first, since validation requires the units being
    /// added. Interruption before commit leaves the earlier schema intact.
    fn migrate_entered_units(
        &mut self,
        before_commit: Option<impl FnOnce()>,
    ) -> Result<(), DataError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut archive = read_records(&transaction)?;
        archive.layout = RoutineLayout::starting(&archive.routines);
        fill_entered_units(&mut archive);
        archive.validate()?;
        write_records(&transaction, &archive)?;
        transaction.pragma_update(None, "user_version", ENTERED_UNITS_SCHEMA)?;
        if let Some(before_commit) = before_commit {
            before_commit();
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn restore_receipt(&self) -> Result<Option<String>, DataError> {
        let receipt: Option<String> = self.connection.query_row(
            "SELECT operation_id FROM restore_metadata WHERE id = 1",
            [],
            |row| row.get(0),
        )?;
        if let Some(id) = &receipt {
            validate_id(id)?;
        }
        Ok(receipt)
    }

    pub fn close(self) -> Result<(), (Self, DataError)> {
        self.connection
            .close()
            .map_err(|(connection, error)| (Self { connection }, DataError::Sql(error)))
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

    pub fn restore_backup(
        &mut self,
        ciphertext: Vec<u8>,
        passphrase: String,
        confirmed: bool,
    ) -> Result<(), DataError> {
        if !confirmed {
            return Err(DataError::State(
                "Confirm replacement before restoring a backup.".into(),
            ));
        }
        let archive = decrypt_backup(&ciphertext, passphrase)?;
        self.replace_archive(&archive, None)
    }

    pub fn restore_backup_with_id(
        &mut self,
        ciphertext: Vec<u8>,
        passphrase: String,
        operation_id: String,
    ) -> Result<(), DataError> {
        validate_id(&operation_id)?;
        let archive = decrypt_backup(&ciphertext, passphrase)?;
        self.replace_archive(&archive, Some(&operation_id))
    }

    pub fn create_restored(
        path: &Path,
        key: Vec<u8>,
        ciphertext: Vec<u8>,
        passphrase: String,
    ) -> Result<Self, DataError> {
        Self::create_restored_inner(path, key, ciphertext, passphrase, None)
    }

    pub fn create_restored_with_id(
        path: &Path,
        key: Vec<u8>,
        ciphertext: Vec<u8>,
        passphrase: String,
        operation_id: String,
    ) -> Result<Self, DataError> {
        validate_id(&operation_id)?;
        Self::create_restored_inner(path, key, ciphertext, passphrase, Some(&operation_id))
    }

    fn create_restored_inner(
        path: &Path,
        key: Vec<u8>,
        ciphertext: Vec<u8>,
        passphrase: String,
        receipt: Option<&str>,
    ) -> Result<Self, DataError> {
        let archive = decrypt_backup(&ciphertext, passphrase)?;
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        drop(file);
        let mut database = Self::open(path, key)?;
        database.replace_archive(&archive, receipt)?;
        Ok(database)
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

/// Reads a store older than schema 12, which has no `routine_layout` table yet,
/// with the starting arrangement.
fn read_archive_before_layout(connection: &Connection) -> Result<Archive, DataError> {
    let mut archive = read_records(connection)?;
    archive.layout = RoutineLayout::starting(&archive.routines);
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

/// Upserts every exercise, routine, and workout of a validated archive. The
/// arrangement is separate, because migrations before schema 12 have no table for it.
fn write_records(transaction: &Transaction<'_>, archive: &Archive) -> Result<(), DataError> {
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
mod recovery_tests {
    use super::*;
    use rook_core::{ExerciseInput, new_id};
    use std::process::{Command, Stdio};
    use std::time::Instant;
    use tempfile::TempDir;

    const KEY: [u8; 32] = [71; 32];

    const PHRASE: &str = "synthetic recovery fixture passphrase";
    const RECEIPT: &str = "079eb305-d7d6-4f46-b21d-9b1322b7281c";

    fn fixture(path: &Path, label: &str) -> Database {
        let mut database = Database::open(path, KEY.to_vec()).expect("synthetic database");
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
    fn existing_only_open_never_initializes_missing_or_empty_storage() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("missing.sqlite");
        assert!(Database::open_existing(&path, KEY.to_vec()).is_err());
        assert!(!path.exists());
        std::fs::write(&path, []).expect("empty fixture");
        assert!(matches!(
            Database::open_existing(&path, KEY.to_vec()),
            Err(DataError::ExistingStore(_))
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

    /// Writes a schema 1 or 2 store exactly as earlier releases created it.
    fn legacy_store(path: &Path, schema: u32, archive: &v1::Archive) {
        let connection = Connection::open(path).expect("legacy connection");
        connection
            .pragma_update(None, "key", format!("x'{}'", "47".repeat(32)))
            .expect("legacy key");
        connection
            .execute_batch(
                "CREATE TABLE routines (id TEXT PRIMARY KEY, body TEXT NOT NULL);
                 CREATE TABLE workouts (
                    id TEXT PRIMARY KEY, started_ms INTEGER NOT NULL,
                    finished_ms INTEGER, body TEXT NOT NULL
                 );
                 CREATE UNIQUE INDEX one_active_workout ON workouts((1)) WHERE finished_ms IS NULL;
                 CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK(id = 1), body TEXT NOT NULL);",
            )
            .expect("legacy schema");
        connection
            .execute(
                "INSERT INTO settings VALUES (1, ?1)",
                [serde_json::to_string(&archive.settings).expect("settings")],
            )
            .expect("settings");
        for routine in &archive.routines {
            connection
                .execute(
                    "INSERT INTO routines VALUES (?1, ?2)",
                    params![routine.id, serde_json::to_string(routine).expect("routine")],
                )
                .expect("routine");
        }
        for workout in &archive.workouts {
            connection
                .execute(
                    "INSERT INTO workouts VALUES (?1, ?2, ?3, ?4)",
                    params![
                        workout.id,
                        workout.started_ms,
                        workout.finished_ms,
                        serde_json::to_string(workout).expect("workout")
                    ],
                )
                .expect("workout");
        }
        if schema == 2 {
            connection
                .execute_batch(
                    "CREATE TABLE restore_metadata (id INTEGER PRIMARY KEY CHECK(id = 1), operation_id TEXT);
                     INSERT INTO restore_metadata VALUES (1, NULL);",
                )
                .expect("receipt table");
        }
        connection
            .pragma_update(None, "user_version", schema)
            .expect("legacy version");
    }

    /// Turns a current store into one that schemas 3–11 could have written.
    fn fake_schema(store: &Database, schema: u32) {
        store
            .connection
            .execute_batch("DROP TABLE routine_layout;")
            .expect("no arrangement before schema 12");
        store
            .connection
            .pragma_update(None, "user_version", schema)
            .expect("older schema");
    }

    fn schema_version(connection: &Connection) -> u32 {
        connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("schema")
    }

    #[test]
    fn legacy_migrations_link_every_record_to_an_exercise_without_loss() {
        for schema in [1, 2] {
            let directory = TempDir::new().expect("fixture");
            let path = directory.path().join("legacy.sqlite");
            let legacy = legacy_archive();
            legacy_store(&path, schema, &legacy);
            let migrated = Database::open_existing(&path, KEY.to_vec()).expect("migrate");
            let archive = migrated.archive().expect("archive");
            assert_eq!(archive, migrate_v1(legacy.clone()).expect("pure migration"));
            assert_eq!(schema_version(&migrated.connection), SCHEMA_VERSION);
            assert_eq!(migrated.restore_receipt().expect("receipt"), None);
            assert_eq!(archive.settings, legacy.settings);

            let names: Vec<_> = archive
                .exercises
                .iter()
                .map(|e| (e.id.as_str(), e.name.as_str()))
                .collect();
            let plans = &legacy.routines[0].exercises;
            let curl = &legacy.workouts[0].exercises[0].template_id;
            assert_eq!(names.len(), 3);
            assert!(names.contains(&(plans[0].id.as_str(), "Synthetic press")));
            assert!(names.contains(&(plans[1].id.as_str(), "Synthetic row")));
            assert!(
                names.contains(&(curl.as_str(), "Synthetic curl")),
                "latest name wins"
            );
            for (plan, old) in archive.routines[0].exercises.iter().zip(plans) {
                assert_eq!((&plan.id, &plan.exercise_id), (&old.id, &old.id));
                assert_eq!(
                    (plan.sets, plan.reps, plan.weight_kg, plan.rest_seconds),
                    (old.sets, old.reps, old.weight_kg, old.rest_seconds)
                );
            }
            for old in &legacy.workouts {
                let new = archive
                    .workouts
                    .iter()
                    .find(|w| w.id == old.id)
                    .expect("workout kept");
                assert_eq!(
                    (new.started_ms, new.finished_ms, &new.routine_name),
                    (old.started_ms, old.finished_ms, &old.routine_name)
                );
                for (exercise, previous) in new.exercises.iter().zip(&old.exercises) {
                    assert_eq!(exercise.exercise_id, previous.template_id);
                    assert_eq!(
                        (&exercise.id, &exercise.name),
                        (&previous.id, &previous.name)
                    );
                    for (set, old) in exercise.sets.iter().zip(&previous.sets) {
                        assert_eq!(
                            (&set.id, set.weight_kg, set.reps, set.completed, set.kind),
                            (
                                &old.id,
                                old.weight_kg,
                                old.reps,
                                old.completed,
                                SetKind::Working
                            )
                        );
                        assert_eq!(
                            set.weight_unit,
                            Some(legacy.settings.unit),
                            "unit setting at migration"
                        );
                    }
                }
            }
            migrated.close().map_err(|(_, e)| e).expect("close");
            let reopened = Database::open_existing(&path, KEY.to_vec()).expect("reopen");
            assert_eq!(reopened.archive().expect("archive"), archive);
        }
    }

    #[test]
    fn migration_worker() {
        let Ok(root) = std::env::var("ROOK_DB_MIGRATION_ROOT") else {
            return;
        };
        let root = Path::new(&root);
        let _ = Database::open_with_mode(&root.join("legacy.sqlite"), KEY.to_vec(), false, || {
            std::fs::write(root.join("boundary"), b"ready").expect("boundary");
            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }

    #[test]
    fn interrupted_migration_leaves_the_original_store_readable() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("legacy.sqlite");
        let legacy = legacy_archive();
        legacy_store(&path, 2, &legacy);
        let mut child = Command::new(std::env::current_exe().expect("test executable"))
            .args(["--exact", "recovery_tests::migration_worker", "--nocapture"])
            .env("ROOK_DB_MIGRATION_ROOT", directory.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("worker");
        let deadline = Instant::now() + Duration::from_secs(20);
        while !directory.path().join("boundary").exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        child.kill().expect("terminate specific worker");
        child.wait().expect("reap");
        assert!(
            directory.path().join("boundary").exists(),
            "worker did not reach boundary"
        );

        let original = Connection::open(&path).expect("raw reopen");
        original
            .pragma_update(None, "key", format!("x'{}'", "47".repeat(32)))
            .expect("key");
        assert_eq!(schema_version(&original), 2);
        let tables: i64 = original
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'exercises'",
                [],
                |row| row.get(0),
            )
            .expect("tables");
        assert_eq!(tables, 0);
        let routines = read_bodies::<v1::Routine>(&original, "SELECT body FROM routines")
            .expect("v1 routines");
        assert_eq!(routines, legacy.routines);
        drop(original);

        let migrated = Database::open_existing(&path, KEY.to_vec()).expect("retry migration");
        assert_eq!(
            migrated.archive().expect("archive"),
            migrate_v1(legacy).expect("migration")
        );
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
        let mut store = fixture(&directory.path().join("store.sqlite"), "Synthetic replaced");
        store
            .restore_backup(backup.clone(), PHRASE.into(), true)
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
            vec![99; 32],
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
            Database::open(&directory.path().join("store.sqlite"), KEY.to_vec()).expect("store");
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
            vec![99; 32],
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

        store
            .restore_backup_with_id(backup, PHRASE.into(), RECEIPT.into())
            .expect("undo by restore");
        assert_eq!(store.archive().expect("archive"), before);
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
            vec![99; 32],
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
    fn schema_four_stores_and_version_three_backups_read_existing_sets_as_working() {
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
        fake_schema(&store, 4);
        store.close().map_err(|(_, e)| e).expect("close");
        let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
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

    /// 0.02 lb in kg; the default serde_json parser reads it one ULP off.
    const ROUNDING_SENSITIVE_KG: f64 = 0.009_071_847_400_000_001;

    /// A schema 5 store as #19 wrote it: sets without entered units, lb setting.
    fn schema_five_store(path: &Path) -> Archive {
        let mut store = fixture(path, "Synthetic schema five");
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
                    set.as_object_mut().expect("set").remove("weight_unit");
                    set["weight_kg"] = serde_json::json!(ROUNDING_SENSITIVE_KG);
                }
            }
            store
                .connection
                .execute(
                    "UPDATE workouts SET body = ?2 WHERE id = ?1",
                    params![id, json.to_string()],
                )
                .expect("strip units");
        }
        store
            .connection
            .execute(
                "UPDATE settings SET body = '{\"unit\":\"Lb\",\"rest_alerts\":false}' WHERE id = 1",
                [],
            )
            .expect("lb setting");
        fake_schema(&store, 5);
        let expected = {
            let mut archive = read_records(&store.connection).expect("records");
            archive.layout = RoutineLayout::starting(&archive.routines);
            fill_entered_units(&mut archive);
            archive
        };
        store.close().map_err(|(_, e)| e).expect("close");
        expected
    }

    #[test]
    fn schema_five_stores_record_the_unit_setting_as_entered_units() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema5.sqlite");
        let expected = schema_five_store(&path);
        let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
        let archive = upgraded.archive().expect("archive");
        assert_eq!(archive, expected);
        assert!(
            archive
                .workouts
                .iter()
                .flat_map(|workout| &workout.exercises)
                .flat_map(|exercise| &exercise.sets)
                .all(|set| set.weight_kg.to_bits() == ROUNDING_SENSITIVE_KG.to_bits()),
            "migration preserves stored values bit for bit"
        );
        assert!(
            archive
                .workouts
                .iter()
                .flat_map(|workout| &workout.exercises)
                .flat_map(|exercise| &exercise.sets)
                .all(|set| set.weight_unit == Some(rook_core::WeightUnit::Lb))
        );
        assert_eq!(upgraded.restore_receipt().expect("receipt"), None);
        assert!(
            archive
                .workouts
                .iter()
                .any(|workout| workout.finished_ms.is_none()),
            "active kept"
        );
    }

    #[test]
    fn interrupted_unit_migration_leaves_schema_five_readable_and_retries() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("legacy.sqlite");
        let expected = schema_five_store(&path);
        let mut child = Command::new(std::env::current_exe().expect("test executable"))
            .args(["--exact", "recovery_tests::migration_worker", "--nocapture"])
            .env("ROOK_DB_MIGRATION_ROOT", directory.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("worker");
        let deadline = Instant::now() + Duration::from_secs(20);
        while !directory.path().join("boundary").exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        child.kill().expect("terminate specific worker");
        child.wait().expect("reap");
        assert!(
            directory.path().join("boundary").exists(),
            "worker did not reach boundary"
        );
        let original = Connection::open(&path).expect("raw reopen");
        original
            .pragma_update(None, "key", format!("x'{}'", "47".repeat(32)))
            .expect("key");
        assert_eq!(schema_version(&original), 5);
        let raw: String = original
            .query_row("SELECT body FROM workouts LIMIT 1", [], |row| row.get(0))
            .expect("body");
        assert!(!raw.contains("weight_unit"), "nothing was committed");
        drop(original);
        let retried = Database::open_existing(&path, KEY.to_vec()).expect("retry");
        assert_eq!(retried.archive().expect("archive"), expected);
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
            Database::open(&directory.path().join("store.sqlite"), KEY.to_vec()).expect("store");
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
            vec![99; 32],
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

    #[test]
    fn version_four_backups_take_entered_units_from_their_own_settings() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema5.sqlite");
        let expected = schema_five_store(&path);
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
    fn schema_six_stores_and_version_five_archives_read_unchanged_and_mark_schema_seven() {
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
        fake_schema(&store, 6);
        store.close().map_err(|(_, e)| e).expect("close");
        let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
        assert_eq!(upgraded.archive().expect("archive"), expected);
        let after: Vec<String> = read_bodies(&upgraded.connection, "SELECT body FROM workouts")
            .map(|workouts: Vec<serde_json::Value>| {
                workouts.iter().map(ToString::to_string).collect()
            })
            .expect("bodies");
        assert_eq!(after, bodies, "the version bump rewrites no records");
        assert!(expected.workouts[0].routine_id.is_some());
        let mut json = serde_json::to_value(&expected).expect("json");
        json["version"] = 5.into();
        assert_eq!(
            parse_archive(&serde_json::to_vec(&json).expect("v5")).expect("v5 parse"),
            expected
        );
    }

    #[test]
    fn interrupted_schema_seven_migration_leaves_schema_six_readable_and_retries() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema6-interrupted.sqlite");
        let store = fixture(&path, "Synthetic schema six");
        let expected = store.archive().expect("archive");
        fake_schema(&store, 6);
        store.close().map_err(|(_, e)| e).expect("close");
        let result = std::panic::catch_unwind(|| {
            let _ = Database::open_with_mode(&path, KEY.to_vec(), false, || {
                panic!("interrupted before commit")
            });
        });
        assert!(result.is_err());
        let connection = Connection::open(&path).expect("open");
        connection
            .pragma_update(None, "key", format!("x'{}'", "47".repeat(32)))
            .expect("key");
        assert_eq!(schema_version(&connection), 6);
        drop(connection);
        let reopened = Database::open_existing(&path, KEY.to_vec()).expect("retry");
        assert_eq!(schema_version(&reopened.connection), SCHEMA_VERSION);
        assert_eq!(reopened.archive().expect("archive"), expected);
    }

    #[test]
    fn schema_seven_stores_and_version_six_archives_keep_legacy_rest_deadlines() {
        for old_schema in [6, 7] {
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
            fake_schema(&store, old_schema);
            store.close().map_err(|(_, e)| e).expect("close");
            let mut upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
            assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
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
    fn fresh_stores_start_at_the_current_schema() {
        let directory = TempDir::new().expect("fixture");
        let store = Database::open(&directory.path().join("fresh.sqlite"), KEY.to_vec())
            .expect("fresh store");
        assert_eq!(schema_version(&store.connection), SCHEMA_VERSION);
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
        let reopened = Database::open_existing(&path, KEY.to_vec()).expect("reopen");
        let defaults = reopened.archive().expect("archive").settings.rest_defaults;
        assert_eq!(
            defaults.into_iter().collect::<Vec<_>>(),
            vec![(target, 150)],
            "the smallest source ID's rest moves to the target"
        );
    }

    #[test]
    fn schema_three_stores_and_version_two_archives_upgrade_while_newer_ones_are_refused() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema3.sqlite");
        let store = fixture(&path, "Synthetic schema three");
        let expected = store.archive().expect("archive");
        fake_schema(&store, 3);
        store.close().map_err(|(_, e)| e).expect("close");
        let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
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

        upgraded
            .connection
            .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .expect("newer schema");
        upgraded.close().map_err(|(_, e)| e).expect("close");
        assert!(matches!(
            Database::open_existing(&path, KEY.to_vec()),
            Err(DataError::ExistingStore(_))
        ));
    }

    #[test]
    fn receipt_commits_with_archive_and_is_not_portable() {
        let directory = TempDir::new().expect("fixture");
        let source = fixture(&directory.path().join("source.sqlite"), "Synthetic B");
        let expected = source.archive().expect("archive");
        let backup = source.export_backup(PHRASE.into()).expect("backup");
        let mut destination = fixture(&directory.path().join("target.sqlite"), "Synthetic A");
        let before = destination.archive().expect("archive");
        assert!(
            destination
                .restore_backup_with_id(backup.clone(), "wrong".into(), RECEIPT.into())
                .is_err()
        );
        assert_eq!(destination.archive().expect("archive"), before);
        assert_eq!(destination.restore_receipt().expect("receipt"), None);
        destination
            .restore_backup_with_id(backup.clone(), PHRASE.into(), RECEIPT.into())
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
            vec![99; 32],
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
        let Ok(root) = std::env::var("ROOK_DB_TEST_ROOT") else {
            return;
        };
        let root = Path::new(&root);
        let committed = std::env::var("ROOK_DB_TEST_COMMITTED").expect("boundary") == "true";
        let archive = decrypt_backup(
            &std::fs::read(root.join("backup.age")).expect("backup"),
            PHRASE.into(),
        )
        .expect("archive");
        let mut database =
            Database::open_existing(&root.join("target.sqlite"), KEY.to_vec()).expect("open");
        database
            .replace_archive_observed(&archive, Some(RECEIPT), |after_commit| {
                if after_commit == committed {
                    std::fs::write(root.join("boundary"), b"ready").expect("boundary");
                    loop {
                        std::thread::sleep(Duration::from_secs(1));
                    }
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
            let mut child = Command::new(std::env::current_exe().expect("test executable"))
                .args([
                    "--exact",
                    "recovery_tests::transaction_worker",
                    "--nocapture",
                ])
                .env("ROOK_DB_TEST_ROOT", directory.path())
                .env("ROOK_DB_TEST_COMMITTED", committed.to_string())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("worker");
            let deadline = Instant::now() + Duration::from_secs(20);
            while !directory.path().join("boundary").exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            child.kill().expect("terminate specific worker");
            child.wait().expect("reap");
            assert!(
                directory.path().join("boundary").exists(),
                "worker did not reach boundary"
            );
            let reopened =
                Database::open_existing(&directory.path().join("target.sqlite"), KEY.to_vec())
                    .expect("reopen");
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

    fn raw_schema(path: &Path) -> u32 {
        let connection = Connection::open(path).expect("raw open");
        let hex: String = KEY.iter().map(|byte| format!("{byte:02x}")).collect();
        connection
            .pragma_update(None, "key", format!("x'{hex}'"))
            .expect("key");
        schema_version(&connection)
    }

    #[test]
    fn schema_eight_stores_and_version_seven_archives_read_unchanged_and_mark_schema_nine() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema8.sqlite");
        let (store, _) = finished_fixture(&path, "Synthetic schema eight");
        let expected = store.archive().expect("archive");
        let bodies: Vec<String> = read_bodies(&store.connection, "SELECT body FROM workouts")
            .map(|workouts: Vec<serde_json::Value>| {
                workouts.iter().map(ToString::to_string).collect()
            })
            .expect("bodies");
        fake_schema(&store, PAUSES_SCHEMA);
        store.close().map_err(|(_, e)| e).expect("close");

        // An interruption before the bump commits leaves schema 8.
        let interrupted = std::panic::catch_unwind(|| {
            Database::open_with_mode(&path, KEY.to_vec(), false, || panic!("interrupted"))
        });
        assert!(interrupted.is_err());
        assert_eq!(raw_schema(&path), PAUSES_SCHEMA);

        let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
        assert_eq!(upgraded.archive().expect("archive"), expected);
        let after: Vec<String> = read_bodies(&upgraded.connection, "SELECT body FROM workouts")
            .map(|workouts: Vec<serde_json::Value>| {
                workouts.iter().map(ToString::to_string).collect()
            })
            .expect("bodies");
        assert_eq!(after, bodies, "the version bump rewrites no records");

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
    fn schema_nine_stores_and_version_eight_archives_read_with_default_plates_and_mark_schema_ten()
    {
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
        fake_schema(&store, EDIT_MARK_SCHEMA);
        store.close().map_err(|(_, e)| e).expect("close");

        let interrupted = std::panic::catch_unwind(|| {
            Database::open_with_mode(&path, KEY.to_vec(), false, || panic!("interrupted"))
        });
        assert!(interrupted.is_err());
        assert_eq!(raw_schema(&path), EDIT_MARK_SCHEMA);

        let mut upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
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
    fn schema_ten_stores_and_version_nine_archives_read_with_the_default_scheme_and_mark_schema_eleven()
     {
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
        fake_schema(&store, PLATES_SCHEMA);
        store.close().map_err(|(_, e)| e).expect("close");

        let interrupted = std::panic::catch_unwind(|| {
            Database::open_with_mode(&path, KEY.to_vec(), false, || panic!("interrupted"))
        });
        assert!(interrupted.is_err());
        assert_eq!(raw_schema(&path), PLATES_SCHEMA);

        let mut upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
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
        let Ok(root) = std::env::var("ROOK_DB_TEST_SAVE_ROOT") else {
            return;
        };
        let root = Path::new(&root);
        let committed = std::env::var("ROOK_DB_TEST_COMMITTED").expect("boundary") == "true";
        let workout = std::fs::read_to_string(root.join("workout")).expect("id");
        let mut database =
            Database::open_existing(&root.join("target.sqlite"), KEY.to_vec()).expect("open");
        let mut edit = database.begin_history_edit(&workout).expect("begin");
        let set = edit.workout().exercises[0].sets[0].id.clone();
        edit.set_kind(&set, SetKind::Drop).expect("edit");
        let now = edit.workout().finished_ms.expect("finished") + 1_000;
        database
            .save_history_edit_observed(&edit, now, |after_commit| {
                if after_commit == committed {
                    std::fs::write(root.join("boundary"), b"ready").expect("boundary");
                    loop {
                        std::thread::sleep(Duration::from_secs(1));
                    }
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
            let mut child = Command::new(std::env::current_exe().expect("test executable"))
                .args([
                    "--exact",
                    "recovery_tests::history_save_worker",
                    "--nocapture",
                ])
                .env("ROOK_DB_TEST_SAVE_ROOT", directory.path())
                .env("ROOK_DB_TEST_COMMITTED", committed.to_string())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("worker");
            let deadline = Instant::now() + Duration::from_secs(20);
            while !directory.path().join("boundary").exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            child.kill().expect("terminate specific worker");
            child.wait().expect("reap");
            assert!(
                directory.path().join("boundary").exists(),
                "worker did not reach boundary"
            );
            let reopened = Database::open_existing(&path, KEY.to_vec()).expect("reopen");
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
    fn schema_eleven_stores_open_in_the_order_shown_before() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema11.sqlite");
        let store = named_routines(&path, &["b", "A", "C", "a", "a"]);
        let created = store.archive().expect("archive");
        let expected = alphabetical(created.clone());
        assert_ne!(created, expected, "new routines go last");
        fake_schema(&store, WARMUPS_SCHEMA);
        store.close().map_err(|(_, e)| e).expect("close");

        let interrupted = std::panic::catch_unwind(|| {
            Database::open_with_mode(&path, KEY.to_vec(), false, || panic!("interrupted"))
        });
        assert!(interrupted.is_err());
        assert_eq!(raw_schema(&path), WARMUPS_SCHEMA);
        let original = Connection::open(&path).expect("raw reopen");
        original
            .pragma_update(None, "key", format!("x'{}'", "47".repeat(32)))
            .expect("key");
        let table = original.prepare("SELECT body FROM routine_layout");
        assert!(
            table.is_err_and(|error| error.to_string().contains("no such table")),
            "the interrupted step left no table"
        );
        assert_eq!(
            read_archive_before_layout(&original).expect("original"),
            expected
        );
        drop(original);

        let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
        assert_eq!(schema_version(&upgraded.connection), ROUTINE_LAYOUT_SCHEMA);
        assert_eq!(upgraded.archive().expect("archive"), expected);
        upgraded.close().map_err(|(_, e)| e).expect("close");
        let reopened = Database::open_existing(&path, KEY.to_vec()).expect("reopen");
        assert_eq!(reopened.archive().expect("archive"), expected);
    }

    #[test]
    fn every_older_schema_and_archive_gets_the_starting_order() {
        let directory = TempDir::new().expect("fixture");
        for schema in EXERCISE_CATALOG_SCHEMA..=WARMUPS_SCHEMA {
            let path = directory.path().join(format!("schema{schema}.sqlite"));
            let store = named_routines(&path, &["b", "A", "C"]);
            let expected = alphabetical(store.archive().expect("archive"));
            fake_schema(&store, schema);
            store.close().map_err(|(_, e)| e).expect("close");
            let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
            assert_eq!(schema_version(&upgraded.connection), SCHEMA_VERSION);
            assert_eq!(
                upgraded.archive().expect("archive"),
                expected,
                "schema {schema}"
            );
        }

        let mut store = named_routines(&directory.path().join("now.sqlite"), &["b", "A", "C"]);
        store.create_routine_folder("Folder", None).expect("folder");
        let current = store.archive().expect("archive");
        let expected = alphabetical(current.clone());
        for version in 2..ARCHIVE_VERSION {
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
        let directory = TempDir::new().expect("fixture");
        for schema in [1, 2] {
            let path = directory.path().join(format!("schema{schema}.sqlite"));
            legacy_store(&path, schema, &legacy);
            let upgraded = Database::open_existing(&path, KEY.to_vec()).expect("upgrade");
            assert_eq!(upgraded.archive().expect("archive"), parsed);
        }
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
            let refused = store.restore_backup(backup, PHRASE.into(), true);
            assert!(
                matches!(refused, Err(DataError::Backup(message)) if message.contains("invalid")),
                "{rule}"
            );
            assert_eq!(store.archive().expect("archive"), before, "{rule}");
        }

        let mut empty = serde_json::to_value(&before).expect("json");
        empty["routines"] = serde_json::json!([]);
        empty.as_object_mut().expect("archive").remove("layout");
        let empty = parse_archive(&serde_json::to_vec(&empty).expect("bytes")).expect("empty");
        assert_eq!(empty.layout, RoutineLayout::default());
    }

    #[test]
    fn folder_deletion_worker() {
        let Ok(root) = std::env::var("ROOK_DB_TEST_FOLDER_ROOT") else {
            return;
        };
        let root = Path::new(&root);
        let committed = std::env::var("ROOK_DB_TEST_COMMITTED").expect("boundary") == "true";
        let folder = std::fs::read_to_string(root.join("folder")).expect("id");
        let mut database =
            Database::open_existing(&root.join("target.sqlite"), KEY.to_vec()).expect("open");
        database
            .delete_routine_folder_observed(&folder, true, |after_commit| {
                if after_commit == committed {
                    std::fs::write(root.join("boundary"), b"ready").expect("boundary");
                    loop {
                        std::thread::sleep(Duration::from_secs(1));
                    }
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
            let mut child = Command::new(std::env::current_exe().expect("test executable"))
                .args([
                    "--exact",
                    "recovery_tests::folder_deletion_worker",
                    "--nocapture",
                ])
                .env("ROOK_DB_TEST_FOLDER_ROOT", directory.path())
                .env("ROOK_DB_TEST_COMMITTED", committed.to_string())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("worker");
            let deadline = Instant::now() + Duration::from_secs(20);
            while !directory.path().join("boundary").exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            child.kill().expect("terminate specific worker");
            child.wait().expect("reap");
            assert!(
                directory.path().join("boundary").exists(),
                "worker did not reach boundary"
            );
            let reopened = Database::open_existing(&path, KEY.to_vec()).expect("reopen");
            assert_eq!(
                reopened.archive().expect("archive"),
                if committed { expected } else { original }
            );
        }
    }
}
