//! rook's library through kafkade-core's shared code (specs/008-kafkade-core-store): the app id,
//! the crypto provider, the migration set, the key, and how the shared results map to what rook
//! reports. Creating, safe opening, the key check and migrations are kafkade-core's; rook adds no
//! option or compatibility path of its own (FR-015).

use std::path::Path;

use kafkade_crypt::{AppId, DatabaseKey, LibraryId};
use kafkade_store::{
    CreateError, LibraryPaths, Migration, MigrationSet, OpenError, Provider, Standing, StoreError,
};
use zeroize::Zeroizing;

use crate::DataError;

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

/// Step 2 keeps confirmed imports, one JSON body per batch (spec 012, research R9).
const IMPORT_BATCHES: &str = "CREATE TABLE imports (id TEXT PRIMARY KEY, body TEXT NOT NULL);";

static STEPS: &[Migration] = &[
    Migration {
        step: 1,
        name: "initial_schema",
        sql: INITIAL_SCHEMA,
    },
    Migration {
        step: 2,
        name: "import_batches",
        sql: IMPORT_BATCHES,
    },
];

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
    /// Has no rook migrations at all. kafkade-store creates a library only once it is migrated, so
    /// this was never a rook library that finished being created (spec 010, D2).
    Unfinished,
    /// Creating put the library at its path but didn't return it. The library stays, and a later
    /// launch opens it (spec 010, research R3).
    CreatedNotOpened,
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
            Self::Unfinished => "The library was never finished.",
            Self::CreatedNotOpened => "The library was created but didn't open.",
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

impl From<CreateError> for LibraryRefusal {
    fn from(error: CreateError) -> Self {
        match error {
            CreateError::NotCreated(error) => error.into(),
            CreateError::Migration(error) => error.into(),
            CreateError::PublishedWithoutKeyCheck(_) | CreateError::Published(_) => {
                Self::CreatedNotOpened
            }
            _ => Self::Failed,
        }
    }
}

/// The names in a library's folder, sorted by kafkade-store's own names (spec 010, research R7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryFolderContents {
    /// The database, its journal, its log, the log's index and the key check.
    pub library_files: Vec<String>,
    /// Exactly the temporary names kafkade-store makes while creating or writing a key check.
    pub leftovers: Vec<String>,
    /// Every other name, including names that only look like a leftover.
    pub unexpected: Vec<String>,
}

/// Lists the folder of the library at `database` and sorts each name. Opens no file and changes
/// nothing; a missing folder has nothing in it.
pub fn library_folder_contents(database: &Path) -> Result<LibraryFolderContents, DataError> {
    let unreadable = || DataError::State("The library's folder couldn't be read.".to_owned());
    let paths = LibraryPaths::new(database).ok_or_else(unreadable)?;
    let library_files = [
        paths.database(),
        paths.journal(),
        paths.log(),
        paths.log_index(),
        paths.key_check(),
    ]
    .map(Path::file_name);
    let mut contents = LibraryFolderContents::default();
    let entries = match std::fs::read_dir(paths.folder()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(contents),
        Err(_) => return Err(unreadable()),
    };
    for entry in entries {
        let name = entry.map_err(|_| unreadable())?.file_name();
        let shown = name.to_string_lossy().into_owned();
        if library_files.contains(&Some(name.as_os_str())) {
            contents.library_files.push(shown);
        } else if paths.leftover(&name).is_some() {
            contents.leftovers.push(shown);
        } else {
            contents.unexpected.push(shown);
        }
    }
    for list in [
        &mut contents.library_files,
        &mut contents.leftovers,
        &mut contents.unexpected,
    ] {
        list.sort();
    }
    Ok(contents)
}

/// Whether rook opens a readable library, from where it stands against rook's migrations
/// (spec 010, research R4). A refusal here comes before anything is touched.
pub(crate) fn accept(standing: Standing) -> Result<(), LibraryRefusal> {
    match standing {
        Standing::PartWay { .. } | Standing::Complete { .. } => Ok(()),
        Standing::NotStarted => Err(LibraryRefusal::Unfinished),
        Standing::Newer { .. } => Err(LibraryRefusal::NewerBuild),
        Standing::AnotherSet => Err(LibraryRefusal::NotRook),
        Standing::UnmarkedNotEmpty | Standing::UnmarkedNumbered { .. } => {
            Err(LibraryRefusal::EarlierBuild)
        }
        _ => Err(LibraryRefusal::Failed),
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
            Unfinished,
            CreatedNotOpened,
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

    #[test]
    fn creation_failures_say_whether_the_library_is_there() {
        use kafkade_store::CreateError::*;
        let cases = [
            (
                NotCreated(OpenError::AlreadyExists),
                LibraryRefusal::AlreadyExists,
            ),
            (NotCreated(OpenError::Busy), LibraryRefusal::Busy),
            (
                Migration(StoreError::InvalidSet { reason: "made up" }),
                LibraryRefusal::Failed,
            ),
            (
                PublishedWithoutKeyCheck(OpenError::Busy),
                LibraryRefusal::CreatedNotOpened,
            ),
            (Published(OpenError::Busy), LibraryRefusal::CreatedNotOpened),
        ];
        for (error, refusal) in cases {
            assert_eq!(LibraryRefusal::from(error), refusal);
        }
    }

    #[test]
    fn folder_contents_use_kafkade_stores_exact_names() {
        let directory = tempfile::TempDir::new().expect("folder");
        let database = directory.path().join("rook.sqlite");
        let hex = "0123456789abcdef";
        let library = [
            "rook.sqlite",
            "rook.sqlite-journal",
            "rook.sqlite-wal",
            "rook.sqlite-shm",
            "rook.sqlite.kchk",
        ];
        let leftovers = [
            format!("rook.sqlite.creating-{hex}"),
            format!("rook.sqlite.creating-{hex}-journal"),
            format!("rook.sqlite.kchk.tmp-{hex}"),
        ];
        let unexpected = [
            "rook.sqlite.creating-a1b2".to_owned(),
            "rook.sqlite.creating-0123456789abcdeg".to_owned(),
            "rook.sqlite.creating-0123456789abcde".to_owned(),
            "notes.txt".to_owned(),
        ];
        let names = library
            .iter()
            .map(|name| (*name).to_owned())
            .chain(leftovers.iter().cloned())
            .chain(unexpected.iter().cloned());
        for name in names {
            std::fs::write(directory.path().join(name), b"made up").expect("file");
        }
        let contents = library_folder_contents(&database).expect("listed");
        let sorted = |names: &[String]| {
            let mut names = names.to_vec();
            names.sort();
            names
        };
        let library: Vec<String> = library.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(contents.library_files, sorted(&library));
        assert_eq!(contents.leftovers, sorted(&leftovers));
        assert_eq!(contents.unexpected, sorted(&unexpected));
        let missing = directory.path().join("missing").join("rook.sqlite");
        assert_eq!(
            library_folder_contents(&missing).expect("a missing folder"),
            LibraryFolderContents::default()
        );
    }
}
