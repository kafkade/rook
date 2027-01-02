//! rook's library through kafkade-core's shared code (specs/008-kafkade-core-store): the app id,
//! the crypto provider, the migration set, the key, and how the shared results map to what rook
//! reports. Creating, safe opening, the key check and migrations are kafkade-core's; rook adds no
//! option or compatibility path of its own (FR-015).

use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use kafkade_crypt::{AppId, DatabaseKey, LibraryId};
use kafkade_store::{
    CreateError, ErrorCategory, FolderChoice, FolderOutcome, Lease, LeaseError, LeaseFile,
    Migration, MigrationSet, OpenError, Provider, RemoveError, SqliteFailure, Standing, StoreError,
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

/// Step 3 changes no structure. It marks libraries that may hold a Hevy import, so a build that
/// knows only steps 1 and 2, and can't read the `hevy` source, refuses them as made by a newer
/// build instead of failing to read an import (spec 014, plan decision P1).
const IMPORT_SOURCES: &str = "SELECT 1;";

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
    Migration {
        step: 3,
        name: "import_sources",
        sql: IMPORT_SOURCES,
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
    /// The device is out of space (spec 013, research R5).
    OutOfSpace,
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
            Self::OutOfSpace => "The device is out of space.",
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
            OpenError::Database(failure) => failure.into(),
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

/// The names in a library's folder, sorted by kafkade-store (spec 013, research R8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryFolderContents {
    /// The database, its journal, its log, the log's index and the key check.
    pub library_files: Vec<String>,
    /// Exactly the temporary names kafkade-store makes while creating or writing a key check.
    pub leftovers: Vec<String>,
    /// Whether the lease's file is there. It is kafkade-store's, never unexpected.
    pub lease: bool,
    /// Every other name, including names that only look like a leftover.
    pub unexpected: Vec<String>,
}

/// Lists the folder of the library at `database` and sorts each name. Opens no file and changes
/// nothing; a missing folder has nothing in it.
pub fn library_folder_contents(database: &Path) -> Result<LibraryFolderContents, DataError> {
    let unreadable = || DataError::State("The library's folder couldn't be read.".to_owned());
    let found = match kafkade_store::folder(database) {
        Ok(found) => found,
        Err(OpenError::File(ErrorKind::NotFound)) => return Ok(LibraryFolderContents::default()),
        Err(_) => return Err(unreadable()),
    };
    let shown = |names: Vec<std::ffi::OsString>| {
        let mut names: Vec<String> = names
            .into_iter()
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    Ok(LibraryFolderContents {
        library_files: shown(found.library_files),
        leftovers: shown(found.leftovers.into_iter().map(|(name, _)| name).collect()),
        lease: found.lease,
        unexpected: shown(found.other),
    })
}

/// How long rook waits for another holder of a library's lease, as long as its busy timeout.
pub(crate) const LEASE_WAIT: Duration = Duration::from_secs(3);

/// Holds the library's path exclusively, for deciding about it: inspecting, creating, repairing
/// and migrating (spec 013, research R2).
pub(crate) fn exclusive_lease(database: &Path) -> Result<Lease, LibraryRefusal> {
    Lease::exclusive(database, LEASE_WAIT).map_err(LibraryRefusal::from)
}

/// The exclusive lease on a library no `Database` has open, held while the app removes it
/// (spec 013, research R3). Released when dropped.
#[derive(Debug)]
pub struct LibraryLease {
    _lease: Lease,
}

impl LibraryLease {
    /// Waits up to three seconds for other holders; a missing folder is `NotFound`.
    pub fn exclusive(database: &Path) -> Result<Self, LibraryRefusal> {
        Ok(Self {
            _lease: exclusive_lease(database)?,
        })
    }

    /// Removes the library this lease holds through kafkade-store (spec 016, research R2): its files, the
    /// leftovers and, last, the lease's file, then the folder if nothing else is in it. Never any other name.
    /// A stop part way leaves nothing that opens, and removing again finishes.
    pub fn remove(self) -> Result<LibraryRemoval, DataError> {
        let removed = kafkade_store::remove(self._lease, FolderChoice::RemoveIfEmpty)
            .map_err(removal_error)?;
        Ok(LibraryRemoval {
            library: removed.library,
            // A lease's file another process still holds keeps the folder too (it can't happen in one process).
            folder_removed: removed.lease_file == LeaseFile::Removed
                && removed.folder == FolderOutcome::Removed,
        })
    }
}

/// What removing an obsolete library did (spec 016, data-model.md `LibraryRemoval`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryRemoval {
    /// Any of the library's files was there; false means there was no library.
    pub library: bool,
    /// The folder is gone; false means it held other names and was kept.
    pub folder_removed: bool,
}

/// A removal that stopped, or couldn't start, as a message naming the kind of name and the system's
/// category, never a path.
fn removal_error(error: RemoveError) -> DataError {
    DataError::Removal(match error {
        RemoveError::Stopped { at, cause } => {
            format!("An old library couldn't be fully removed ({at}: {cause}).")
        }
        _ => "An old library couldn't be removed: its lease isn't held exclusively.".to_owned(),
    })
}

/// Holds the library's path shared, for as long as it is open.
pub(crate) fn shared_lease(database: &Path) -> Result<Lease, LibraryRefusal> {
    Lease::shared(database, LEASE_WAIT).map_err(LibraryRefusal::from)
}

impl From<LeaseError> for LibraryRefusal {
    fn from(error: LeaseError) -> Self {
        match error {
            LeaseError::Busy => Self::Busy,
            LeaseError::File(ErrorKind::NotFound) => Self::NotFound,
            LeaseError::File(ErrorKind::ReadOnlyFilesystem | ErrorKind::PermissionDenied) => {
                Self::CantWrite
            }
            LeaseError::File(ErrorKind::StorageFull) => Self::OutOfSpace,
            _ => Self::Failed,
        }
    }
}

impl From<SqliteFailure> for LibraryRefusal {
    fn from(failure: SqliteFailure) -> Self {
        match failure.category() {
            ErrorCategory::ReadOnly => Self::CantWrite,
            ErrorCategory::OutOfSpace => Self::OutOfSpace,
            ErrorCategory::Damaged => Self::ProbablyDamaged,
            _ => Self::Failed,
        }
    }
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

impl From<StoreError> for LibraryRefusal {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Busy { .. } => Self::Busy,
            StoreError::Database(cause) | StoreError::StepFailed { cause, .. } => cause.into(),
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
            OutOfSpace,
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
    fn busy_and_failure_categories_map_to_refusals() {
        use rusqlite::ffi;
        let failure = SqliteFailure::from_code;
        assert_eq!(
            LibraryRefusal::from(StoreError::Busy { at: None }),
            LibraryRefusal::Busy
        );
        assert_eq!(LibraryRefusal::from(OpenError::Busy), LibraryRefusal::Busy);
        assert_eq!(LibraryRefusal::from(LeaseError::Busy), LibraryRefusal::Busy);
        for (kind, refusal) in [
            (ErrorKind::NotFound, LibraryRefusal::NotFound),
            (ErrorKind::ReadOnlyFilesystem, LibraryRefusal::CantWrite),
            (ErrorKind::PermissionDenied, LibraryRefusal::CantWrite),
            (ErrorKind::StorageFull, LibraryRefusal::OutOfSpace),
            (ErrorKind::Other, LibraryRefusal::Failed),
        ] {
            assert_eq!(
                LibraryRefusal::from(LeaseError::File(kind)),
                refusal,
                "{kind:?}"
            );
        }
        for (code, refusal) in [
            (ffi::SQLITE_READONLY, LibraryRefusal::CantWrite),
            (ffi::SQLITE_FULL, LibraryRefusal::OutOfSpace),
            (ffi::SQLITE_CORRUPT, LibraryRefusal::ProbablyDamaged),
            (ffi::SQLITE_IOERR, LibraryRefusal::Failed),
            (ffi::SQLITE_ERROR, LibraryRefusal::Failed),
        ] {
            assert_eq!(LibraryRefusal::from(failure(code)), refusal, "{code}");
            assert_eq!(
                LibraryRefusal::from(StoreError::Database(failure(code))),
                refusal
            );
            assert_eq!(
                LibraryRefusal::from(OpenError::Database(failure(code))),
                refusal
            );
        }
    }

    /// Step 3 changes no structure; it marks libraries that may hold a Hevy import so a build
    /// that knows two steps refuses them as newer instead of failing to read the import (spec
    /// 014, plan decision P1).
    #[test]
    fn builds_that_know_two_steps_refuse_a_library_at_step_three() {
        let directory = tempfile::TempDir::new().expect("folder");
        let path = directory.path().join("rook.sqlite");
        let key = device_key(&[7; 32]).expect("key");
        let app = app_id().expect("app");
        let created = kafkade_store::create(
            &path,
            &key,
            &app,
            PROVIDER,
            &MIGRATIONS,
            MIGRATIONS.last_step(),
        )
        .expect("library");
        drop(created);
        let before = std::fs::read(&path).expect("bytes");
        let older = MigrationSet::new("rook", &STEPS[..2]);
        let inspection = kafkade_store::inspect(&path, &key, &app, PROVIDER).expect("inspect");
        let kafkade_store::Database::Readable(header) = inspection.database else {
            panic!("a readable library");
        };
        assert_eq!(
            accept(header.standing(&MIGRATIONS).expect("standing")),
            Ok(())
        );
        assert_eq!(
            accept(header.standing(&older).expect("standing")),
            Err(LibraryRefusal::NewerBuild)
        );
        assert_eq!(
            std::fs::read(&path).expect("bytes"),
            before,
            "nothing changed"
        );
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
            "rook.sqlite.lease-journal".to_owned(),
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
        assert!(!library_folder_contents(&database).expect("listed").lease);
        // The lease's file is kafkade-store's, never unexpected (vault format L35, L37).
        std::fs::write(directory.path().join("rook.sqlite.lease"), b"").expect("lease");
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
        assert!(contents.lease);
        let missing = directory.path().join("missing").join("rook.sqlite");
        assert_eq!(
            library_folder_contents(&missing).expect("a missing folder"),
            LibraryFolderContents::default()
        );
    }
}
