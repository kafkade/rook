//! kafkade-core's four shared checks (kafkade-testkit), run on rook's own library code (spec 009, US3,
//! research R7). Everything here is made up: a marker typed into every piece of content, a key, and a
//! passphrase. C1: nothing readable at rest. C2: no key in a file or a message. C3: an interrupted
//! step leaves a whole step. C4: nothing readable after any interruption.

use super::*;
use kafkade_testkit::interrupt::{self, Interruption, Stop};
use kafkade_testkit::scan::Scan;
use kafkade_testkit::{secrecy, this_test};
use rook_core::MeasureType;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set in an interruption's child, so `Database::prepare` reports each SQLite step as a tick.
pub(crate) static TICKS: AtomicBool = AtomicBool::new(false);

const MARKER: &str = "ROOKMARK7Q2XZ9";
const KEY: [u8; 32] = *b"rook made-up shared checks key!!";
const WRONG_KEY: [u8; 32] = [3; 32];
const PHRASE: &str = "rook made-up shared checks passphrase";
const RECEIPT: &str = "6f1d2c3b-4a59-4687-9a0b-1c2d3e4f5a6b";
/// The app's layout: every library in `stores/<library_id>/` (spec 009, D1).
const LIBRARY: &str = "stores/00112233445566778899aabbccddeeff/rook.sqlite";
const RESTORED: &str = "stores/ffeeddccbbaa99887766554433221100/rook.sqlite";

fn key() -> DatabaseKey {
    DatabaseKey::from_bytes(&KEY)
}

fn path(dir: &Path, library: &str) -> PathBuf {
    dir.join(library)
}

/// rook's first launch of the library code: a folder, then the library and its schema.
fn first_launch(dir: &Path, library: &str) -> Database {
    let path = path(dir, library);
    fs::create_dir_all(path.parent().expect("a folder")).expect("the library's folder");
    Database::create(&path, &key()).expect("a new library")
}

fn launch(dir: &Path, library: &str) -> Result<Database, DataError> {
    Database::open(&path(dir, library), &key()).map(|(database, _)| database)
}

fn active_set(database: &Database) -> String {
    let workout = Database::active_in(&database.archive().expect("archive")).expect("a workout");
    workout.exercises[0].sets[0].id.clone()
}

/// The journey: a routine, a finished workout with notes, and a second workout left open.
fn journey(database: &mut Database) {
    database
        .save_routine(
            None,
            format!("Push {MARKER}"),
            vec![ExerciseDraft {
                id: None,
                exercise_id: None,
                name: format!("Press {MARKER}"),
                sets: 3,
                reps: 8,
                weight_kg: 42.5,
                rest_seconds: 90,
                measure: Some(MeasureType::WeightReps),
                target_seconds: None,
                target_distance: None,
                distance_unit: None,
            }],
        )
        .expect("routine");
    let routine = database.archive().expect("archive").routines[0].id.clone();
    database.start_workout(&routine).expect("workout");
    database
        .set_workout_note(Some(format!("Felt strong {MARKER}")))
        .expect("workout note");
    let set = active_set(database);
    database
        .set_set_note(&set, Some(format!("Easy {MARKER}")))
        .expect("set note");
    database.set_completed(&set, true).expect("completed");
    database.finish_workout().expect("finished");
    database.start_workout(&routine).expect("second workout");
}

fn completed(database: &Database) -> Result<bool, &'static str> {
    let archive = database.archive().map_err(|_| "cant-read")?;
    let workout = Database::active_in(&archive).map_err(|_| "no-active-workout")?;
    Ok(workout.exercises[0].sets[0].completed)
}

/// C1 and C2: after the journey and a restore into a second library, nothing in rook's folder is
/// readable, and neither the key nor the passphrase is in any file.
#[test]
fn c1_c2_nothing_readable_and_no_key_at_rest() {
    let dir = tempfile::TempDir::new().expect("folder");
    let mut database = first_launch(dir.path(), LIBRARY);
    journey(&mut database);
    let backup = database.export_backup(PHRASE.into()).expect("backup");
    // The exported backup is a file the person keeps; it must be unreadable too.
    fs::write(dir.path().join("rook-backup.age"), &backup).expect("backup file");
    let restored_path = path(dir.path(), RESTORED);
    fs::create_dir_all(restored_path.parent().expect("a folder")).expect("folder");
    let restored = Database::create_restored_with_id(
        &restored_path,
        &key(),
        backup,
        PHRASE.into(),
        RECEIPT.into(),
    )
    .expect("restored");
    drop((database, restored));
    Scan::new()
        .marker(MARKER)
        .secret(&KEY)
        .secret(PHRASE.as_bytes())
        .root(dir.path())
        .run()
        .expect("scanned")
        .assert_passed();
}

/// C2: no message rook-db can produce, shown or logged, holds a key or the passphrase.
#[test]
fn c2_no_key_in_error_text() {
    let dir = tempfile::TempDir::new().expect("folder");
    let mut errors: Vec<DataError> = Vec::new();
    errors.extend(launch(dir.path(), LIBRARY).err());
    let mut database = first_launch(dir.path(), LIBRARY);
    journey(&mut database);
    let backup = database.export_backup(PHRASE.into()).expect("backup");
    errors.extend(database.save_routine(None, String::new(), Vec::new()).err());
    errors.extend(database.set_completed("no-such-set", true).err());
    drop(database);
    errors.extend(Database::create(&path(dir.path(), LIBRARY), &key()).err());
    errors.extend(
        Database::open(
            &path(dir.path(), LIBRARY),
            &DatabaseKey::from_bytes(&WRONG_KEY),
        )
        .err(),
    );
    let plain = dir.path().join("plain.sqlite");
    Connection::open(&plain)
        .and_then(|c| c.execute_batch("CREATE TABLE t (x);"))
        .expect("plain file");
    errors.extend(Database::open(&plain, &key()).err());
    errors.extend(decrypt_backup(&backup, "a wrong made-up passphrase".into()).err());
    errors.extend(parse_archive(b"not an archive").err());
    let refusals = [
        LibraryRefusal::InvalidKey,
        LibraryRefusal::UnsafeDatabaseCode,
        LibraryRefusal::NotFound,
        LibraryRefusal::NotEncrypted,
        LibraryRefusal::ProbablyWrongKey,
        LibraryRefusal::ProbablyDamaged,
        LibraryRefusal::WrongKeyOrDamaged,
        LibraryRefusal::NeedsRepair,
        LibraryRefusal::Busy,
        LibraryRefusal::CantWrite,
        LibraryRefusal::OutOfSpace,
        LibraryRefusal::AlreadyExists,
        LibraryRefusal::EarlierBuild,
        LibraryRefusal::NewerBuild,
        LibraryRefusal::NotRook,
        LibraryRefusal::Unfinished,
        LibraryRefusal::CreatedNotOpened,
        LibraryRefusal::Failed,
    ];
    errors.extend(refusals.into_iter().map(DataError::Library));
    assert!(
        errors.len() > refusals.len() + 6,
        "every journey error was produced"
    );
    let texts: Vec<String> = errors.iter().map(|e| format!("{e} {e:?}")).collect();
    let all: Vec<&str> = texts.iter().map(String::as_str).collect();
    assert_eq!(
        secrecy::check(&all, &[&KEY, &WRONG_KEY, PHRASE.as_bytes()]),
        Ok(())
    );
}

/// C3 and C4: rook's first launch, interrupted, leaves no library or one that opens. kafkade-store
/// links a library into place only once it is migrated, so "not found" holds until then (spec 010).
#[test]
fn c3_c4_an_interrupted_first_launch() {
    Interruption::new()
        .operation(|dir| {
            TICKS.store(true, Ordering::Relaxed);
            interrupt::point("before the first launch");
            let database = first_launch(dir, LIBRARY);
            interrupt::point("created");
            drop(database);
        })
        .check(|dir, stop| {
            let before = *stop == Stop::Point("before the first launch#1".to_owned());
            match launch(dir, LIBRARY) {
                Err(DataError::Library(LibraryRefusal::NotFound)) if before => Ok(()),
                Err(_) => Err("no-library-after-create"),
                Ok(_) if before => Err("a-library-before-create"),
                Ok(_) => Ok(()),
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .may_be_empty()
        .expect_points(&["before the first launch", "created"])
        .expect_ticks()
        .run(&this_test!());
}

/// C3 and C4: after a first launch stopped anywhere, the next launch finishes it: it creates the
/// library when none of its files is there and opens it otherwise, at rook's last step and empty
/// (spec 010, D1).
#[test]
fn c3_c4_an_interrupted_first_launch_resumes() {
    Interruption::new()
        .operation(|dir| {
            TICKS.store(true, Ordering::Relaxed);
            interrupt::point("before the first launch");
            let database = first_launch(dir, LIBRARY);
            interrupt::point("created");
            drop(database);
        })
        .check(|dir, _| {
            let library = path(dir, LIBRARY);
            // The app makes the library's folder before anything else, as a fresh first launch does.
            fs::create_dir_all(library.parent().ok_or("no-folder")?).map_err(|_| "no-folder")?;
            let (database, _) = Database::resume(&library, &key()).map_err(|_| "didnt-resume")?;
            let archive = database.archive().map_err(|_| "cant-read")?;
            match archive.workouts.is_empty() && archive.routines.is_empty() {
                true => Ok(()),
                false => Err("not-a-new-library"),
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .may_be_empty()
        .expect_points(&["before the first launch", "created"])
        .expect_ticks()
        .run(&this_test!());
}

/// C3 and C4: opening, interrupted, leaves the library as it was.
#[test]
fn c3_c4_an_interrupted_open() {
    Interruption::new()
        .setup(|dir| journey(&mut first_launch(dir, LIBRARY)))
        .operation(|dir| {
            TICKS.store(true, Ordering::Relaxed);
            interrupt::point("before opening");
            let database = launch(dir, LIBRARY).expect("opened");
            interrupt::point("opened");
            drop(database);
        })
        .check(|dir, _| {
            let database = launch(dir, LIBRARY).map_err(|_| "didnt-open")?;
            match completed(&database)? {
                false => Ok(()),
                true => Err("changed-by-opening"),
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .witness(LIBRARY)
        .expect_points(&["before opening", "opened"])
        .expect_ticks()
        .run(&this_test!());
}

/// C3 and C4: completing a set, interrupted anywhere, leaves it done or not done, and nothing readable.
#[test]
fn c3_c4_an_interrupted_save() {
    Interruption::new()
        .setup(|dir| journey(&mut first_launch(dir, LIBRARY)))
        .operation(|dir| {
            TICKS.store(true, Ordering::Relaxed);
            let mut database = launch(dir, LIBRARY).expect("opened");
            let set = active_set(&database);
            interrupt::point("before the save");
            database
                .update_set(&set, SetPatch::default(), Some(true))
                .expect("saved");
            interrupt::point("after the save");
        })
        .check(|dir, stop| {
            let database = launch(dir, LIBRARY).map_err(|_| "didnt-open")?;
            match (completed(&database)?, stop) {
                (true, Stop::Point(label)) if label.starts_with("before") => Err("saved-too-early"),
                (false, Stop::Point(label)) if label.starts_with("after") => Err("lost-a-save"),
                (false, Stop::Finished) => Err("lost-a-save"),
                _ => Ok(()),
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .witness(LIBRARY)
        .expect_points(&["before the save", "after the save"])
        .expect_ticks()
        .run(&this_test!());
}

/// C3 and C4: restoring into a new library, interrupted, keeps the original whole, and leaves the
/// new library refused, without a receipt, or complete with it. The app selects only a library
/// whose receipt matches (specs 001 and 009). The backup is decrypted by the other checks; here the
/// archive is read from the original, so each run stays fast.
#[test]
fn c3_c4_an_interrupted_restore_into_a_new_library() {
    Interruption::new()
        .setup(|dir| journey(&mut first_launch(dir, LIBRARY)))
        .operation(|dir| {
            TICKS.store(true, Ordering::Relaxed);
            let archive = launch(dir, LIBRARY)
                .expect("opened")
                .archive()
                .expect("archive");
            interrupt::point("before the restore");
            let mut restored = first_launch(dir, RESTORED);
            interrupt::point("created");
            restored
                .replace_archive(&archive, Some(RECEIPT))
                .expect("restored");
            interrupt::point("restored");
        })
        .check(|dir, stop| {
            let original = launch(dir, LIBRARY).map_err(|_| "original-didnt-open")?;
            let expected = original.archive().map_err(|_| "cant-read")?;
            if completed(&original)? {
                return Err("original-changed");
            }
            match launch(dir, RESTORED) {
                Err(_) if matches!(stop, Stop::Point(l) if l.starts_with("restored")) => {
                    Err("restored-library-refused")
                }
                Err(_) => Ok(()),
                Ok(restored) => match restored.restore_receipt().map_err(|_| "cant-read")? {
                    None => Ok(()),
                    Some(receipt) if receipt == RECEIPT => {
                        let archive = restored.archive().map_err(|_| "cant-read")?;
                        if serde_json::to_value(&archive).ok()
                            == serde_json::to_value(&expected).ok()
                        {
                            Ok(())
                        } else {
                            Err("receipt-without-the-whole-archive")
                        }
                    }
                    Some(_) => Err("another-receipt"),
                },
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .witness(LIBRARY)
        .expect_points(&["before the restore", "created", "restored"])
        .expect_ticks()
        .run(&this_test!());
}
