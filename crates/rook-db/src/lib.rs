use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use age::secrecy::SecretString;
use rook_core::{
    Archive, ExerciseDraft, MAX_SETS, Routine, Settings, ValidationError, Workout, WorkoutSet,
    new_id, validate_id, validate_values,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use thiserror::Error;
use zeroize::Zeroizing;

pub const MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;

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
        Self::open_with_mode(path, key, true)
    }

    pub fn open_existing(path: &Path, key: Vec<u8>) -> Result<Self, DataError> {
        Self::open_with_mode(path, key, false)
    }

    fn open_with_mode(path: &Path, key: Vec<u8>, create: bool) -> Result<Self, DataError> {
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
        match schema {
            0 => connection.execute_batch(
                "BEGIN IMMEDIATE;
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
                 PRAGMA user_version = 2;
                 COMMIT;",
            )?,
            1 => connection.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE restore_metadata (
                    id INTEGER PRIMARY KEY CHECK(id = 1), operation_id TEXT
                 );
                 INSERT INTO restore_metadata VALUES (1, NULL);
                 PRAGMA user_version = 2;
                 COMMIT;",
            )?,
            2 => {}
            _ => {
                return Err(DataError::ExistingStore(
                    "This database was created by a newer rook version.".into(),
                ));
            }
        }
        let database = Self { connection };
        database.restore_receipt()?;
        Ok(database)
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
        let settings_json: String =
            self.connection
                .query_row("SELECT body FROM settings WHERE id = 1", [], |row| {
                    row.get(0)
                })?;
        let mut routine_statement = self
            .connection
            .prepare("SELECT body FROM routines ORDER BY id")?;
        let routines = routine_statement
            .query_map([], |row| row.get::<_, String>(0))?
            .map(|row| Ok(serde_json::from_str(&row?)?))
            .collect::<Result<Vec<Routine>, DataError>>()?;
        let mut workout_statement = self
            .connection
            .prepare("SELECT body FROM workouts ORDER BY started_ms DESC, id")?;
        let workouts = workout_statement
            .query_map([], |row| row.get::<_, String>(0))?
            .map(|row| Ok(serde_json::from_str(&row?)?))
            .collect::<Result<Vec<Workout>, DataError>>()?;
        let archive = Archive {
            version: 1,
            settings: serde_json::from_str(&settings_json)?,
            routines,
            workouts,
        };
        archive.validate()?;
        Ok(archive)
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
        let routine = Routine::from_draft(id, name, exercises)?;
        self.connection.execute(
            "INSERT INTO routines (id, body) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
            params![routine.id, serde_json::to_string(&routine)?],
        )?;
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
        let workout = Workout::from_routine(routine, now_ms(), previous);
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
        });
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
        transaction.execute("DELETE FROM routines", [])?;
        transaction.execute("DELETE FROM workouts", [])?;
        transaction.execute(
            "UPDATE settings SET body = ?1 WHERE id = 1",
            [serde_json::to_string(&archive.settings)?],
        )?;
        for routine in &archive.routines {
            transaction.execute(
                "INSERT INTO routines (id, body) VALUES (?1, ?2)",
                params![routine.id, serde_json::to_string(routine)?],
            )?;
        }
        for workout in &archive.workouts {
            transaction.execute(
                "INSERT INTO workouts (id, started_ms, finished_ms, body) VALUES (?1, ?2, ?3, ?4)",
                params![
                    workout.id,
                    workout.started_ms,
                    workout.finished_ms,
                    serde_json::to_string(workout)?
                ],
            )?;
        }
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
    let archive: Archive = serde_json::from_slice(&plaintext)
        .map_err(|_| DataError::Backup("The backup record format is invalid.".into()))?;
    archive
        .validate()
        .map_err(|_| DataError::Backup("The backup contains invalid records.".into()))?;
    Ok(archive)
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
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

    #[test]
    fn schema_one_migration_preserves_complete_archive() {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("legacy.sqlite");
        let database = fixture(&path, "Synthetic original");
        let expected = database.archive().expect("archive");
        database
            .connection
            .execute_batch("DROP TABLE restore_metadata; PRAGMA user_version = 1;")
            .expect("schema one fixture");
        database.close().map_err(|(_, e)| e).expect("close");
        let migrated = Database::open_existing(&path, KEY.to_vec()).expect("migrate");
        assert_eq!(migrated.archive().expect("archive"), expected);
        assert_eq!(migrated.restore_receipt().expect("receipt"), None);
        assert_eq!(
            migrated
                .connection
                .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
                .expect("schema"),
            2
        );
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
