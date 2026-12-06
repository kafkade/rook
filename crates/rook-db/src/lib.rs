use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use age::secrecy::SecretString;
use rook_core::{
    ARCHIVE_VERSION, Archive, Effort, Exercise, ExerciseDraft, ExerciseInput,
    MAX_EXERCISE_NOTE_CHARS, MAX_SET_NOTE_CHARS, MAX_SETS, MAX_WORKOUT_NOTE_CHARS, MergePreview,
    Routine, SetKind, Settings, ValidationError, Workout, WorkoutSet, catalog, clean_note,
    create_user_exercise, edit_user_exercise, merge_exercises, merge_preview, migrate_v1, new_id,
    set_user_exercise_archived, v1, validate_id, validate_values,
};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use thiserror::Error;
use zeroize::Zeroizing;

pub const MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;
/// Schemas 4 and 5 add no tables. Schema 4 records may reference bundled
/// `rook:` exercise IDs; schema 5 records may carry set kinds, effort, and
/// notes. Older binaries refuse them as newer instead of failing validation.
pub const SCHEMA_VERSION: u32 = 5;
const EXERCISE_CATALOG_SCHEMA: u32 = 3;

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
}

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
        match schema {
            0 => database.connection.execute_batch(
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
                 INSERT INTO settings VALUES (1, '{\"unit\":\"Kg\",\"rest_alerts\":false}');
                 CREATE TABLE restore_metadata (
                    id INTEGER PRIMARY KEY CHECK(id = 1), operation_id TEXT
                 );
                 INSERT INTO restore_metadata VALUES (1, NULL);
                 PRAGMA user_version = 5;
                 COMMIT;",
            )?,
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
                database.migrate_exercise_catalog(before_migration_commit)?;
            }
            2 => database.migrate_exercise_catalog(before_migration_commit)?,
            _ => {}
        }
        let schema: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        // Absent kinds read as working sets and absent effort/notes as none, so
        // schemas 3 and 4 need only the version marker.
        if (EXERCISE_CATALOG_SCHEMA..SCHEMA_VERSION).contains(&schema) {
            database
                .connection
                .pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        database.restore_receipt()?;
        Ok(database)
    }

    /// Schema 2 to 3: one transaction converts embedded exercises into catalog
    /// records. Interruption before commit leaves the schema 2 store intact.
    fn migrate_exercise_catalog(&mut self, before_commit: impl FnOnce()) -> Result<(), DataError> {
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
        before_commit();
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
        state.validate()?;
        transaction.execute(
            "INSERT INTO exercises (id, body) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
            params![exercise.id, serde_json::to_string(&exercise)?],
        )?;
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
        let state = self.archive()?;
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
        let (routine, created) = Routine::from_draft(id, name, exercises, &full_catalog)?;
        let transaction = self.connection.transaction()?;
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
        transaction.commit()?;
        Ok(())
    }

    pub fn delete_routine(&mut self, id: &str) -> Result<(), DataError> {
        validate_id(id)?;
        let count = self
            .connection
            .execute("DELETE FROM routines WHERE id = ?1", [id])?;
        if count == 0 {
            return Err(DataError::State("The routine no longer exists.".into()));
        }
        Ok(())
    }

    pub fn start_workout(&mut self, routine_id: &str) -> Result<(), DataError> {
        let state = self.archive()?;
        if state
            .workouts
            .iter()
            .any(|workout| workout.finished_ms.is_none())
        {
            return Err(DataError::State(
                "Resume or discard the current workout before starting another.".into(),
            ));
        }
        let routine = state
            .routines
            .iter()
            .find(|routine| routine.id == routine_id)
            .ok_or_else(|| DataError::State("The routine no longer exists.".into()))?;
        let previous = state
            .workouts
            .iter()
            .find(|workout| workout.routine_id == routine_id);
        let workout =
            Workout::from_routine(routine, &catalog(&state.exercises)?, now_ms(), previous)?;
        self.store_workout(&workout)
    }

    fn active(&self) -> Result<Workout, DataError> {
        self.archive()?
            .workouts
            .into_iter()
            .find(|workout| workout.finished_ms.is_none())
            .ok_or_else(|| DataError::State("No active workout. Start a routine first.".into()))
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

    pub fn update_set(
        &mut self,
        set_id: &str,
        weight_kg: f64,
        reps: u32,
        completed: Option<bool>,
    ) -> Result<(), DataError> {
        validate_values(weight_kg, reps)?;
        let mut workout = self.active()?;
        let mut found = false;
        for exercise in &mut workout.exercises {
            if let Some(set) = exercise.sets.iter_mut().find(|set| set.id == set_id) {
                set.weight_kg = weight_kg;
                set.reps = reps;
                if let Some(value) = completed {
                    let newly_completed = value && !set.completed;
                    set.completed = value;
                    if newly_completed {
                        workout.rest_end_ms = if exercise.rest_seconds == 0 {
                            None
                        } else {
                            Some(now_ms() + i64::from(exercise.rest_seconds) * 1_000)
                        };
                    }
                }
                found = true;
                break;
            }
        }
        if !found {
            return Err(DataError::State("The set no longer exists.".into()));
        }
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
        exercise.sets.push(WorkoutSet {
            id: new_id(),
            weight_kg: previous.weight_kg,
            reps: previous.reps,
            completed: false,
            kind: previous.kind,
            effort: None,
            note: None,
        });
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

    pub fn set_set_kind(&mut self, set_id: &str, kind: SetKind) -> Result<(), DataError> {
        self.edit_active_set(set_id, |set| set.kind = kind)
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
        let workout = self.active()?;
        let set = workout
            .exercises
            .iter()
            .flat_map(|exercise| &exercise.sets)
            .find(|set| set.id == set_id)
            .ok_or_else(|| DataError::State("The set no longer exists.".into()))?;
        self.update_set(set_id, set.weight_kg, set.reps, Some(completed))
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
        self.store_workout(&workout)
    }

    pub fn adjust_rest(&mut self, additional_seconds: u32) -> Result<(), DataError> {
        let mut workout = self.active()?;
        let now = now_ms();
        let end =
            workout.rest_end_ms.unwrap_or(now).max(now) + i64::from(additional_seconds) * 1_000;
        if end - now > 3_600_000 {
            return Err(DataError::State("Rest cannot exceed 60 minutes.".into()));
        }
        workout.rest_end_ms = Some(end);
        self.store_workout(&workout)
    }

    pub fn skip_rest(&mut self) -> Result<(), DataError> {
        let mut workout = self.active()?;
        workout.rest_end_ms = None;
        self.store_workout(&workout)
    }

    pub fn finish_workout(&mut self) -> Result<(), DataError> {
        let mut workout = self.active()?;
        if workout.completed_sets() == 0 {
            return Err(DataError::State(
                "Complete at least one set before saving a workout.".into(),
            ));
        }
        workout.finished_ms = Some(now_ms());
        workout.rest_end_ms = None;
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

    pub fn update_settings(&mut self, settings: Settings) -> Result<(), DataError> {
        self.connection.execute(
            "UPDATE settings SET body = ?1 WHERE id = 1",
            [serde_json::to_string(&settings)?],
        )?;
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
        transaction.execute(
            "UPDATE settings SET body = ?1 WHERE id = 1",
            [serde_json::to_string(&archive.settings)?],
        )?;
        write_records(&transaction, archive)?;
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
    let settings_json: String =
        connection.query_row("SELECT body FROM settings WHERE id = 1", [], |row| {
            row.get(0)
        })?;
    let archive = Archive {
        version: ARCHIVE_VERSION,
        settings: serde_json::from_str(&settings_json)?,
        exercises: read_bodies(connection, "SELECT body FROM exercises ORDER BY id")?,
        routines: read_bodies(connection, "SELECT body FROM routines ORDER BY id")?,
        workouts: read_bodies(
            connection,
            "SELECT body FROM workouts ORDER BY started_ms DESC, id",
        )?,
    };
    archive.validate()?;
    Ok(archive)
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

/// Upserts every exercise, routine, and workout of a validated archive.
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
        // Versions 3 and 4 only add bundled references and optional set fields,
        // so versions 2 and 3 parse as is with working sets and no notes.
        2 | 3 => {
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
mod recovery_tests {
    use super::*;
    use rook_core::ExerciseInput;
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
        let set = |weight_kg: f64, completed: bool| WorkoutSet {
            completed,
            ..WorkoutSet::new(weight_kg, 8, SetKind::Working)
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
                        (&exercise.id, &exercise.name, &exercise.sets),
                        (&previous.id, &previous.name, &previous.sets)
                    );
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
        store
            .connection
            .pragma_update(None, "user_version", 4)
            .expect("schema 4");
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

    #[test]
    fn schema_three_stores_and_version_two_archives_upgrade_while_newer_ones_are_refused() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("schema3.sqlite");
        let store = fixture(&path, "Synthetic schema three");
        let expected = store.archive().expect("archive");
        store
            .connection
            .pragma_update(None, "user_version", 3)
            .expect("schema 3");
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
}
