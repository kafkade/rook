//! rook's library through kafkade-core's shared code (specs/008-kafkade-core-store): the app id,
//! the crypto provider, the migration set, the key, and how the shared results map to what rook
//! reports. Creating, safe opening, the key check and migrations are kafkade-core's; rook adds no
//! option or compatibility path of its own (FR-015).

use kafkade_crypt::{AppId, DatabaseKey, LibraryId};
use kafkade_store::{Migration, MigrationSet, OpenError, Provider, StoreError};
use zeroize::Zeroizing;

/// The id that binds rook's key check to rook. Never changes once released.
pub(crate) const APP_ID: &str = "rook";

/// SQLCipher's crypto provider: Apple's CommonCrypto in every Apple build (ADR 0017). Other
/// targets exist only to run the Rust tests in CI, with vendored OpenSSL, and never ship.
#[cfg(target_vendor = "apple")]
pub(crate) const PROVIDER: Provider = Provider::CommonCrypto;
#[cfg(not(target_vendor = "apple"))]
pub(crate) const PROVIDER: Provider = Provider::OpenSsl;

/// Step 1 creates the whole current schema. Later schema changes are new steps; a step never
/// changes once released.
const INITIAL_SCHEMA: &str = "
    CREATE TABLE exercises (id TEXT PRIMARY KEY, body TEXT NOT NULL);
    CREATE TABLE routines (id TEXT PRIMARY KEY, body TEXT NOT NULL);
    CREATE TABLE workouts (
        id TEXT PRIMARY KEY,
        started_ms INTEGER NOT NULL,
        finished_ms INTEGER,
        body TEXT NOT NULL
    );
    CREATE UNIQUE INDEX one_active_workout ON workouts((1)) WHERE finished_ms IS NULL;
    CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK(id = 1), body TEXT NOT NULL);
    INSERT INTO settings VALUES (1, '{\"unit\":\"Kg\",\"rest_alerts\":false}');
    CREATE TABLE restore_metadata (id INTEGER PRIMARY KEY CHECK(id = 1), operation_id TEXT);
    INSERT INTO restore_metadata VALUES (1, NULL);
    CREATE TABLE routine_layout (id INTEGER PRIMARY KEY CHECK(id = 1), body TEXT NOT NULL);
    INSERT INTO routine_layout VALUES (1, '{\"folders\":[],\"unfiled\":[]}');
";

static STEPS: &[Migration] = &[Migration {
    step: 1,
    name: "initial_schema",
    sql: INITIAL_SCHEMA,
}];

/// rook's migrations. The name marks every library the set has touched, so it never changes.
pub(crate) static MIGRATIONS: MigrationSet = MigrationSet::new("rook", STEPS);

pub(crate) fn app_id() -> Result<AppId, LibraryRefusal> {
    AppId::new(APP_ID).map_err(|_| LibraryRefusal::Failed)
}

/// A new random device key from kafkade-crypt, for the app to keep in the Keychain.
pub fn new_device_key() -> Result<Zeroizing<Vec<u8>>, LibraryRefusal> {
    let key = DatabaseKey::generate().map_err(|_| LibraryRefusal::Failed)?;
    Ok(Zeroizing::new(key.expose().to_vec()))
}

/// A new library's id: 16 random bytes from kafkade-crypt, made once per library and never reused.
/// The app names the library's Keychain item and folder after it (spec 009).
pub fn new_library_id() -> Result<[u8; 16], LibraryRefusal> {
    LibraryId::generate()
        .map(|id| *id.as_bytes())
        .map_err(|_| LibraryRefusal::Failed)
}

/// The device key the app loaded, checked to be exactly 32 bytes before any file is touched.
pub fn device_key(bytes: &[u8]) -> Result<DatabaseKey, LibraryRefusal> {
    let bytes: &[u8; 32] = bytes.try_into().map_err(|_| LibraryRefusal::InvalidKey)?;
    Ok(DatabaseKey::from_bytes(bytes))
}

/// What opening did besides opening, for the app to act on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenNotice {
    /// A journal left by an interrupted save was repaired (vault format L13). The person is told.
    pub journal_repaired: bool,
    /// A missing, unreadable or mismatched key check was replaced (L10). Not shown.
    pub key_check_repaired: bool,
}

/// Why rook has no usable library. Every refusal leaves the library's files as they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryRefusal {
    /// The device key isn't 32 bytes.
    InvalidKey,
    /// The database code isn't SQLCipher, is too old, or uses another crypto provider (L1–L3).
    UnsafeDatabaseCode,
    /// No database at the path (L4).
    NotFound,
    /// An empty file or a plain SQLite database (L5, L6).
    NotEncrypted,
    /// Doesn't open, and the key check doesn't match the key (L7).
    ProbablyWrongKey,
    /// Doesn't open, though the key check matches (L8).
    ProbablyDamaged,
    /// Doesn't open, and the key check is missing, unreadable or newer (L9).
    WrongKeyOrDamaged,
    /// A journal needs repair that isn't safe without a matching key check (L12, L14).
    NeedsRepair,
    /// Another connection holds the library (L15).
    Busy,
    /// Opens for reading but not for writing.
    CantWrite,
    /// Creating found library files already there (L16).
    AlreadyExists,
    /// Made by a build before rook used the shared migration runner.
    EarlierBuild,
    /// Made by a newer rook.
    NewerBuild,
    /// Marked by another migration set: not a rook library.
    NotRook,
    /// Anything else, such as a file error.
    Failed,
}

impl LibraryRefusal {
    /// What happened, without a path, key, key check or content (FR-012).
    pub fn describe(self) -> &'static str {
        match self {
            Self::InvalidKey => "The device key is not 32 bytes.",
            Self::UnsafeDatabaseCode => "The database code can't protect the library.",
            Self::NotFound => "There is no library here. Nothing was created.",
            Self::NotEncrypted => "The file isn't an encrypted library.",
            Self::ProbablyWrongKey => "The library doesn't open: probably the wrong key.",
            Self::ProbablyDamaged => "The library doesn't open: probably damaged.",
            Self::WrongKeyOrDamaged => "The library doesn't open: the wrong key or damage.",
            Self::NeedsRepair => "An interrupted save needs a repair that isn't safe to make.",
            Self::Busy => "Another connection holds the library.",
            Self::CantWrite => "The library can't be opened for writing.",
            Self::AlreadyExists => "A library is already here.",
            Self::EarlierBuild => "The library was made by an earlier build.",
            Self::NewerBuild => "The library was made by a newer version.",
            Self::NotRook => "The file isn't a rook library.",
            Self::Failed => "The library couldn't be created or opened.",
        }
    }
}

impl From<OpenError> for LibraryRefusal {
    fn from(error: OpenError) -> Self {
        match error {
            OpenError::UnsafeEngine(_) => Self::UnsafeDatabaseCode,
            OpenError::NotFound => Self::NotFound,
            OpenError::NotEncrypted => Self::NotEncrypted,
            OpenError::ProbablyWrongKey => Self::ProbablyWrongKey,
            OpenError::ProbablyDamaged => Self::ProbablyDamaged,
            OpenError::WrongKeyOrDamaged => Self::WrongKeyOrDamaged,
            OpenError::NeedsRepair => Self::NeedsRepair,
            OpenError::Busy => Self::Busy,
            OpenError::CantWrite => Self::CantWrite,
            OpenError::AlreadyExists => Self::AlreadyExists,
            _ => Self::Failed,
        }
    }
}

/// SQLite reported that another connection holds the library.
pub(crate) fn busy(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
    )
}

impl From<StoreError> for LibraryRefusal {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Database(ref cause) | StoreError::StepFailed { ref cause, .. }
                if busy(cause) =>
            {
                Self::Busy
            }
            StoreError::UnmarkedNotEmpty | StoreError::UnmarkedNumbered { .. } => {
                Self::EarlierBuild
            }
            StoreError::Ahead { .. } => Self::NewerBuild,
            StoreError::AnotherSet => Self::NotRook,
            StoreError::ReadOnly => Self::CantWrite,
            _ => Self::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_is_commoncrypto_on_apple() {
        if cfg!(target_vendor = "apple") {
            assert_eq!(PROVIDER, Provider::CommonCrypto);
        } else {
            assert_eq!(PROVIDER, Provider::OpenSsl);
        }
    }

    #[test]
    fn the_migration_set_and_app_id_are_valid() {
        MIGRATIONS.check().expect("valid set");
        app_id().expect("valid app id");
    }

    #[test]
    fn refusal_messages_name_no_path_or_key() {
        use LibraryRefusal::*;
        let all = [
            InvalidKey,
            UnsafeDatabaseCode,
            NotFound,
            NotEncrypted,
            ProbablyWrongKey,
            ProbablyDamaged,
            WrongKeyOrDamaged,
            NeedsRepair,
            Busy,
            CantWrite,
            AlreadyExists,
            EarlierBuild,
            NewerBuild,
            NotRook,
            Failed,
        ];
        for refusal in all {
            let message = crate::DataError::Library(refusal).to_string();
            assert!(!message.is_empty());
            assert!(
                !message.contains('/') && !message.contains("sqlite") && !message.contains("x'"),
                "{refusal:?}: {message}"
            );
        }
    }

    #[test]
    fn device_keys_are_32_random_bytes_and_other_lengths_are_refused() {
        let first = new_device_key().expect("key");
        let second = new_device_key().expect("key");
        assert_eq!(first.len(), 32);
        assert_ne!(*first, *second);
        assert!(device_key(&first).is_ok());
        assert_eq!(device_key(&[7; 31]).err(), Some(LibraryRefusal::InvalidKey));
        let (first, second) = (new_library_id().expect("id"), new_library_id().expect("id"));
        assert_ne!(first, second);
        assert_eq!(device_key(&[7; 33]).err(), Some(LibraryRefusal::InvalidKey));
    }
}
