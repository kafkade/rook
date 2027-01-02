use std::fs;
use std::io::Write;
use std::path::Path;

use age::secrecy::SecretString;
use rook_core::{Archive, ExerciseDraft, PreferencesPatch, WeightUnit};
use rook_db::{Database, DatabaseKey, LibraryLease, LibraryRefusal, LibraryRemoval};

fn kg(value: f64, reps: u32) -> rook_core::SetPatch {
    rook_core::SetPatch {
        reps: Some(reps),
        load: Some(rook_core::LoadPatch::Set {
            value,
            unit: WeightUnit::Kg,
        }),
        ..Default::default()
    }
}
use tempfile::TempDir;

const PASSPHRASE: &str = "synthetic backup phrase for tests";
const MARKER: &str = "PRIVATE_SYNTHETIC_ROUTINE";

fn key(byte: u8) -> DatabaseKey {
    DatabaseKey::from_bytes(&[byte; 32])
}

/// Creates the test library, or opens it when it already exists.
fn database(path: &Path) -> Database {
    if path.exists() {
        Database::open(path, &key(17))
            .map(|(database, _)| database)
            .expect("test database must open")
    } else {
        Database::create(path, &key(17)).expect("test database must be created")
    }
}

fn routine(database: &mut Database) -> String {
    database
        .save_routine(
            None,
            MARKER.into(),
            vec![ExerciseDraft {
                id: None,
                exercise_id: None,
                name: "Synthetic press".into(),
                sets: 2,
                reps: 8,
                weight_kg: 60.0,
                rest_seconds: 90,
                measure: Some(rook_core::MeasureType::WeightReps),
                target_seconds: None,
                target_distance: None,
                distance_unit: None,
            }],
        )
        .expect("synthetic routine must save");
    database.archive().expect("read archive").routines[0]
        .id
        .clone()
}

fn encrypted_archive(archive: &Archive) -> Vec<u8> {
    let encryptor = age::Encryptor::with_user_passphrase(SecretString::from(PASSPHRASE.to_owned()));
    let mut output = Vec::new();
    let mut writer = encryptor.wrap_output(&mut output).expect("age writer");
    writer
        .write_all(&serde_json::to_vec(archive).expect("serialize fixture"))
        .expect("write fixture");
    writer.finish().expect("finish age");
    output
}

#[test]
fn encrypted_store_reopens_but_wrong_keys_and_plain_sqlite_cannot_read_it() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("rook.sqlite");
    let mut store = database(&path);
    routine(&mut store);
    let bytes = fs::read(&path).expect("read encrypted fixture");
    assert!(!bytes.starts_with(b"SQLite format 3"));
    assert!(
        !bytes
            .windows(MARKER.len())
            .any(|window| window == MARKER.as_bytes())
    );
    store
        .close()
        .map_err(|(_, error)| error)
        .expect("close store");
    assert!(Database::open(&path, &key(18)).is_err());
    assert_eq!(fs::read(&path).expect("read unchanged fixture"), bytes);
    let plain = rusqlite::Connection::open(&path).expect("SQLite connection");
    assert!(plain.prepare("SELECT * FROM routines").is_err());
    assert_eq!(
        database(&path)
            .archive()
            .expect("reopened archive")
            .routines
            .len(),
        1
    );
}

#[test]
fn invalid_key_length_and_values_do_not_create_successful_records() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("rook.sqlite");
    assert!(rook_db::device_key(&[1; 31]).is_err());
    assert!(!path.exists());
    let mut store = database(&path);
    let routine_id = routine(&mut store);
    store.start_workout(&routine_id).expect("start workout");
    let before = store.archive().expect("archive");
    let id = before.workouts[0].exercises[0].sets[0].id.clone();
    assert!(store.update_set(&id, kg(f64::NAN, 8), Some(true)).is_err());
    assert!(store.update_set(&id, kg(-1.0, 8), Some(true)).is_err());
    assert!(store.update_set(&id, kg(60.0, 0), Some(true)).is_err());
    assert_eq!(store.archive().expect("archive"), before);
}

#[test]
fn full_workout_loop_preserves_drafts_rest_deadlines_and_historical_snapshots() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("rook.sqlite");
    let mut store = database(&path);
    let routine_id = routine(&mut store);
    store.start_workout(&routine_id).expect("start workout");
    assert!(store.start_workout(&routine_id).is_err());
    assert!(store.finish_workout().is_err());
    let original = store.archive().expect("archive");
    let first = original.workouts[0].exercises[0].sets[0].id.clone();
    store
        .update_set(&first, kg(62.5, 9), Some(true))
        .expect("complete set");
    let after_set = store.archive().expect("archive");
    assert!(after_set.workouts[0].rest_end_ms.is_some());
    assert_eq!(after_set.workouts[0].volume_kg(), 562.5);
    store
        .close()
        .map_err(|(_, error)| error)
        .expect("close store");
    let mut store = database(&path);
    assert_eq!(store.archive().expect("archive"), after_set);
    store.adjust_rest(30).expect("extend rest");
    store.skip_rest().expect("skip rest");
    assert!(
        store.archive().expect("archive").workouts[0]
            .rest_end_ms
            .is_none()
    );
    store.finish_workout().expect("finish");
    let finished = store.archive().expect("archive").workouts[0].clone();
    assert!(finished.finished_ms.is_some());
    let plan = store.archive().expect("archive").routines[0].exercises[0].clone();
    store
        .save_routine(
            Some(routine_id.clone()),
            "Renamed routine".into(),
            vec![ExerciseDraft {
                id: Some(plan.id),
                exercise_id: None,
                name: "Renamed exercise".into(),
                sets: 2,
                reps: 12,
                weight_kg: 30.0,
                rest_seconds: 0,
                measure: Some(rook_core::MeasureType::WeightReps),
                target_seconds: None,
                target_distance: None,
                distance_unit: None,
            }],
        )
        .expect("edit routine");
    assert_eq!(store.archive().expect("archive").workouts[0], finished);
    store.start_workout(&routine_id).expect("restart");
    let active = store
        .archive()
        .expect("archive")
        .workouts
        .into_iter()
        .find(|workout| workout.finished_ms.is_none())
        .expect("active workout");
    // The renamed entry links a different exercise in the same slot, so the
    // old exercise's sets do not prefill it; the plan's targets do.
    assert_eq!(active.exercises[0].sets[0].weight_kg, 30.0);
    assert_eq!(active.exercises[0].sets[0].reps, 12);
    store.delete_routine(&routine_id).expect("delete template");
    assert_eq!(store.archive().expect("archive").workouts.len(), 2);
}

#[test]
fn encrypted_backup_restores_on_a_replacement_device_with_a_different_database_key() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut original = database(&directory.path().join("original.sqlite"));
    let id = routine(&mut original);
    original.start_workout(&id).expect("start");
    let set = original.archive().expect("archive").workouts[0].exercises[0].sets[0]
        .id
        .clone();
    original
        .update_set(&set, kg(60.0, 8), Some(true))
        .expect("set");
    original
        .update_preferences(PreferencesPatch {
            unit: Some(WeightUnit::Lb),
            rest_alerts: Some(true),
            effort_scale: Some(rook_core::EffortScale::Rir),
            auto_start_rest: Some(false),
            rest_live_activity: Some(false),
            lock_screen_detail: Some(true),
        })
        .expect("settings");
    let expected = original.archive().expect("archive");
    let backup = original.export_backup(PASSPHRASE.into()).expect("backup");
    assert!(backup.starts_with(b"age-encryption.org/v1"));
    assert!(
        !backup
            .windows(MARKER.len())
            .any(|window| window == MARKER.as_bytes())
    );
    let restored = Database::create_restored(
        &directory.path().join("replacement.sqlite"),
        &key(99),
        backup,
        PASSPHRASE.into(),
    )
    .expect("restore with a different device key");
    assert_eq!(restored.archive().expect("archive"), expected);
}

#[test]
fn wrong_passphrase_and_tampering_create_no_library() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut store = database(&directory.path().join("rook.sqlite"));
    routine(&mut store);
    let backup = store.export_backup(PASSPHRASE.into()).expect("backup");
    let mut tampered = backup.clone();
    let last = tampered.last_mut().expect("nonempty age fixture");
    *last ^= 1;
    for (ciphertext, passphrase) in [
        (backup, "wrong synthetic passphrase"),
        (tampered, PASSPHRASE),
    ] {
        let path = directory.path().join("restored.sqlite");
        assert!(Database::create_restored(&path, &key(1), ciphertext, passphrase.into()).is_err());
        assert!(!path.exists());
        assert!(!path.with_extension("sqlite.kchk").exists());
    }
}

#[test]
fn unsupported_or_invalid_backup_is_rejected_before_replacement_or_file_creation() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut store = database(&directory.path().join("rook.sqlite"));
    let id = routine(&mut store);
    store.start_workout(&id).expect("start");
    let before = store.archive().expect("archive");
    let mut invalid = before.clone();
    invalid.version = rook_core::ARCHIVE_VERSION + 1;
    let newer = encrypted_archive(&invalid);
    invalid.version = rook_core::ARCHIVE_VERSION;
    invalid.workouts.push(invalid.workouts[0].clone());
    for ciphertext in [newer, encrypted_archive(&invalid)] {
        let path = directory.path().join("should-not-exist.sqlite");
        assert!(Database::create_restored(&path, &key(1), ciphertext, PASSPHRASE.into()).is_err());
        assert!(!path.exists());
    }
    assert_eq!(store.archive().expect("archive"), before);
}

#[test]
fn encrypted_journal_does_not_contain_workout_text() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("rook.sqlite");
    let mut store = database(&path);
    routine(&mut store);
    let connection = rusqlite::Connection::open(&path).expect("fixture connection");
    connection
        .pragma_update(None, "key", format!("x'{}'", "11".repeat(32)))
        .expect("set synthetic key");
    connection
        .execute_batch("BEGIN IMMEDIATE; UPDATE routines SET body = body || ' ';")
        .expect("open transaction");
    let journal = fs::read(directory.path().join("rook.sqlite-journal")).expect("journal exists");
    assert!(
        !journal
            .windows(MARKER.len())
            .any(|window| window == MARKER.as_bytes())
    );
    connection.execute_batch("ROLLBACK").expect("rollback");
}

#[test]
fn routines_share_exercises_by_name_and_history_keeps_performed_names() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut store = database(&directory.path().join("rook.sqlite"));
    let first = routine(&mut store);
    let draft = |exercise_id: Option<String>, name: &str| ExerciseDraft {
        id: None,
        exercise_id,
        name: name.into(),
        sets: 1,
        reps: 5,
        weight_kg: 20.0,
        rest_seconds: 0,
        measure: Some(rook_core::MeasureType::WeightReps),
        target_seconds: None,
        target_distance: None,
        distance_unit: None,
    };
    store
        .save_routine(
            None,
            "Second".into(),
            vec![draft(None, " synthetic PRESS ")],
        )
        .expect("second routine");
    let archive = store.archive().expect("archive");
    assert_eq!(archive.exercises.len(), 1);
    let press = archive.exercises[0].id.clone();
    assert!(
        archive
            .routines
            .iter()
            .all(|r| r.exercises[0].exercise_id == press)
    );

    store.start_workout(&first).expect("start");
    let set = store.archive().expect("archive").workouts[0].exercises[0].sets[0]
        .id
        .clone();
    store
        .update_set(&set, kg(60.0, 8), Some(true))
        .expect("set");
    store.finish_workout().expect("finish");
    let plan = store
        .archive()
        .expect("archive")
        .routines
        .iter()
        .find(|r| r.id == first)
        .expect("routine")
        .exercises[0]
        .clone();
    store
        .save_routine(
            Some(first.clone()),
            MARKER.into(),
            vec![ExerciseDraft {
                id: Some(plan.id),
                ..draft(Some(press.clone()), "Synthetic incline")
            }],
        )
        .expect("rename row");
    let archive = store.archive().expect("archive");
    assert_eq!(archive.exercises.len(), 2);
    assert!(
        archive
            .exercises
            .iter()
            .any(|e| e.id == press && e.name == "Synthetic press")
    );
    let workout = &archive.workouts[0].exercises[0];
    assert_eq!(
        (workout.exercise_id.as_str(), workout.name.as_str()),
        (press.as_str(), "Synthetic press")
    );
}

fn active(database: &Database) -> rook_core::Workout {
    database
        .archive()
        .expect("read archive")
        .workouts
        .into_iter()
        .find(|workout| workout.finished_ms.is_none())
        .expect("active workout")
}

fn reopen(database: Database, path: &Path) -> Database {
    database.close().map_err(|(_, error)| error).expect("close");
    self::database(path)
}

#[test]
fn an_empty_workout_is_edited_live_and_every_edit_survives_reopening() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("adhoc.sqlite");
    let mut store = database(&path);
    store
        .start_empty_workout("Evening workout")
        .expect("start empty");
    assert!(
        store.start_empty_workout("Evening workout").is_err(),
        "one active workout"
    );
    let empty = active(&store);
    assert_eq!(empty.routine_id, None);
    assert!(empty.exercises.is_empty());
    assert!(store.finish_workout().is_err(), "nothing to finish yet");

    // The empty active workout round-trips through an encrypted backup.
    let backup = store.export_backup(PASSPHRASE.into()).expect("export");
    let restored_path = directory.path().join("restored.sqlite");
    let restored = Database::create_restored(&restored_path, &key(29), backup, PASSPHRASE.into())
        .expect("restore empty active workout");
    assert_eq!(
        restored.archive().expect("restored"),
        store.archive().expect("original")
    );

    let press = store
        .add_workout_exercise("rook:barbell-bench-press")
        .expect("add press");
    let row = store
        .add_workout_exercise("rook:seated-cable-row")
        .expect("add row");
    assert!(store.add_workout_exercise("rook:missing").is_err());
    let mut store = reopen(store, &path);
    assert_eq!(active(&store).exercises.len(), 2);

    store
        .move_workout_exercise(&row, 0)
        .expect("move row first");
    let mut store = reopen(store, &path);
    let order: Vec<_> = active(&store)
        .exercises
        .iter()
        .map(|exercise| exercise.id.clone())
        .collect();
    assert_eq!(order, [row.clone(), press.clone()]);

    store.add_set(&press).expect("add set");
    let sets: Vec<_> = active(&store).exercises[1]
        .sets
        .iter()
        .map(|set| set.id.clone())
        .collect();
    store
        .update_set(&sets[1], kg(80.0, 5), Some(true))
        .expect("complete second set");
    store.move_set(&sets[1], 0).expect("move set first");
    let mut store = reopen(store, &path);
    let moved = &active(&store).exercises[1].sets;
    assert_eq!(moved[0].id, sets[1]);
    assert!(moved[0].completed && moved[0].weight_kg == 80.0);

    store.remove_workout_exercise(&row).expect("remove row");
    let mut store = reopen(store, &path);
    assert_eq!(active(&store).exercises.len(), 1);

    store.finish_workout().expect("finish");
    let archive = store.archive().expect("archive");
    let finished = &archive.workouts[0];
    assert_eq!(finished.routine_name, "Evening workout");
    assert_eq!(finished.routine_id, None);
    assert_eq!(finished.completed_sets(), 1);
}

#[test]
fn saving_a_workout_as_a_routine_writes_only_a_new_routine() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("save.sqlite");
    let mut store = database(&path);
    store
        .start_empty_workout("Morning workout")
        .expect("start empty");
    let press = store
        .add_workout_exercise("rook:barbell-bench-press")
        .expect("add");
    store.add_set(&press).expect("second set");
    let sets: Vec<_> = active(&store).exercises[0]
        .sets
        .iter()
        .map(|set| set.id.clone())
        .collect();
    store
        .set_set_kind(&sets[0], rook_core::SetKind::Warmup)
        .expect("warm-up");
    store
        .update_set(&sets[0], kg(20.0, 10), Some(true))
        .expect("complete warm-up");
    store
        .update_set(&sets[1], kg(70.0, 6), Some(true))
        .expect("complete");
    assert!(
        store
            .save_workout_as_routine(&active(&store).id, "Synthetic day")
            .is_err(),
        "the active workout is not history yet"
    );
    store.finish_workout().expect("finish");
    let before = store.archive().expect("before");
    let workout_id = before.workouts[0].id.clone();

    let routine_id = store
        .save_workout_as_routine(&workout_id, "Synthetic day")
        .expect("save as routine");
    let after = store.archive().expect("after");
    assert_eq!(after.workouts, before.workouts, "history is unchanged");
    assert_eq!(after.exercises, before.exercises, "no exercises created");
    let routine = after
        .routines
        .iter()
        .find(|routine| routine.id == routine_id)
        .expect("routine");
    assert_eq!(routine.name, "Synthetic day");
    assert_eq!(routine.exercises.len(), 1);
    assert_eq!(routine.exercises[0].exercise_id, "rook:barbell-bench-press");
    assert_eq!(
        (routine.exercises[0].sets, routine.exercises[0].reps),
        (2, 6)
    );
    assert!((routine.exercises[0].weight_kg - 70.0).abs() < 1e-9);
    assert_ne!(routine.exercises[0].id, press);
    assert!(
        store.save_workout_as_routine(&workout_id, " ").is_err(),
        "routine names are validated"
    );

    // A workout started from the saved routine leaves the earlier one alone.
    store
        .start_workout(&routine_id)
        .expect("start saved routine");
    let started = active(&store);
    assert_eq!(started.routine_id.as_deref(), Some(routine_id.as_str()));
    let opened: Vec<_> = started.exercises[0]
        .sets
        .iter()
        .map(|set| (set.kind, set.weight_kg, set.reps, set.completed))
        .collect();
    assert_eq!(
        opened,
        [
            (rook_core::SetKind::Warmup, 20.0, 10, false),
            (rook_core::SetKind::Working, 70.0, 6, false),
        ],
        "the first workout opens as the saved session was performed"
    );
    let mut store = reopen(store, &path);
    store.discard_workout().expect("discard");
    assert_eq!(store.archive().expect("archive").workouts, before.workouts);
}

#[test]
fn rest_preferences_pauses_and_remembered_rest_persist_through_reopen_and_backup() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("rook.sqlite");
    let mut store = database(&path);
    let routine_id = routine(&mut store);
    store
        .update_preferences(PreferencesPatch {
            auto_start_rest: Some(false),
            ..Default::default()
        })
        .expect("auto-start off");
    store
        .update_preferences(PreferencesPatch {
            lock_screen_detail: Some(true),
            ..Default::default()
        })
        .expect("detail on");
    let settings = store.archive().expect("archive").settings;
    assert!(!settings.auto_start_rest && settings.lock_screen_detail);
    assert!(
        settings.rest_live_activity,
        "untouched preferences keep their values"
    );

    store.start_workout(&routine_id).expect("start");
    let workout = store.archive().expect("archive").workouts[0].clone();
    let row = workout.exercises[0].clone();
    store.set_exercise_rest(&row.id, 120).expect("rest");
    store
        .update_set(&row.sets[0].id, kg(60.0, 8), Some(true))
        .expect("complete");
    let active = store.archive().expect("archive").workouts[0].clone();
    assert_eq!(
        active.rest_end_ms, None,
        "auto-start off leaves rest to the lifter"
    );
    assert!(store.adjust_rest(-15).is_err(), "nothing to adjust");
    store.start_rest().expect("manual start");
    let resting = store.archive().expect("archive").workouts[0].clone();
    let start = resting.rest_start_ms.expect("rest start");
    assert_eq!(resting.rest_end_ms, Some(start + 120_000));
    store.adjust_rest(-15).expect("shorten");
    assert_eq!(
        store.archive().expect("archive").workouts[0].rest_end_ms,
        Some(start + 105_000)
    );

    store.pause_workout().expect("pause");
    store.close().map_err(|(_, error)| error).expect("close");
    let mut store = database(&path);
    let paused = store.archive().expect("archive").workouts[0].clone();
    assert!(paused.is_paused(), "a pause survives relaunch");
    assert_eq!(paused.rest_end_ms, None, "pausing ended rest");
    store
        .update_set(&row.sets[1].id, kg(60.0, 8), Some(true))
        .expect("complete while paused");
    assert!(
        !store.archive().expect("archive").workouts[0].is_paused(),
        "completing a set resumes"
    );
    store.pause_workout().expect("pause again");
    store.finish_workout().expect("finish while paused");
    let finished = store.archive().expect("archive").workouts[0].clone();
    let end = finished.finished_ms.expect("finished");
    assert_eq!(finished.pauses.len(), 2);
    assert!(finished.pauses.iter().all(|pause| pause.end_ms.is_some()));
    assert!(finished.active_ms(end) <= end - finished.started_ms);

    // The exercise's remembered rest is used when it is added to a new workout.
    store
        .start_empty_workout("Synthetic ad hoc")
        .expect("empty");
    let added = store
        .add_workout_exercise(&row.exercise_id)
        .expect("add exercise");
    let active = store
        .archive()
        .expect("archive")
        .workouts
        .into_iter()
        .find(|workout| workout.finished_ms.is_none())
        .expect("active");
    let added = active
        .exercises
        .iter()
        .find(|exercise| exercise.id == added)
        .expect("row");
    assert_eq!(added.rest_seconds, 120);

    let expected = store.archive().expect("archive");
    let backup = store.export_backup(PASSPHRASE.into()).expect("backup");
    let restored = Database::create_restored(
        &directory.path().join("restored.sqlite"),
        &key(31),
        backup,
        PASSPHRASE.into(),
    )
    .expect("restore");
    assert_eq!(
        restored.archive().expect("archive"),
        expected,
        "pauses and rest settings restore"
    );
}

/// A store with one finished workout (two completed sets of 60 kg × 8) and
/// its routine; returns the store, the workout ID, and the routine ID.
fn finished_workout(path: &Path) -> (Database, String, String) {
    let mut store = database(path);
    let routine_id = routine(&mut store);
    store.start_workout(&routine_id).expect("start");
    let sets: Vec<String> = store.archive().expect("archive").workouts[0].exercises[0]
        .sets
        .iter()
        .map(|set| set.id.clone())
        .collect();
    for set in &sets {
        store.update_set(set, kg(60.0, 8), Some(true)).expect("set");
    }
    store.finish_workout().expect("finish");
    let id = store.archive().expect("archive").workouts[0].id.clone();
    (store, id, routine_id)
}

fn stored(store: &Database, id: &str) -> rook_core::Workout {
    store
        .archive()
        .expect("archive")
        .workouts
        .into_iter()
        .find(|workout| workout.id == id)
        .expect("workout")
}

fn first_set_id(workout: &rook_core::Workout) -> String {
    workout.exercises[0].sets[0].id.clone()
}

#[test]
fn a_saved_history_edit_persists_marks_the_workout_and_leaves_routines_alone() {
    let directory = TempDir::new().expect("fixture");
    let path = directory.path().join("edit.sqlite");
    let (mut store, id, _) = finished_workout(&path);
    let before = store.archive().expect("archive");
    assert_eq!(
        stored(&store, &id).edited_ms,
        None,
        "never-edited workouts have no mark"
    );

    let mut edit = store.begin_history_edit(&id).expect("begin");
    let set = first_set_id(edit.workout());
    edit.update_set(&set, kg(100.0, 5)).expect("correct");
    store.save_history_edit(&edit).expect("save");

    // One process holds a library once: close before reopening (spec 013, research R2).
    store.close().map_err(|(_, error)| error).expect("close");
    let store = Database::open(&path, &key(17))
        .map(|(database, _)| database)
        .expect("reopen");
    let after = stored(&store, &id);
    assert_eq!(after.exercises[0].sets[0].weight_kg, 100.0);
    assert_eq!(after.exercises[0].sets[0].reps, 5);
    assert!(
        after
            .edited_ms
            .is_some_and(|edited| edited >= after.finished_ms.expect("finished"))
    );
    let archive = store.archive().expect("archive");
    assert_eq!(
        archive.routines, before.routines,
        "history edits never change routines"
    );
    assert_eq!(
        serde_json::to_string(&archive.routines).expect("json"),
        serde_json::to_string(&before.routines).expect("json")
    );
    // Derived values follow the stored sets (ADR 0007).
    assert_eq!(after.volume_kg(), 100.0 * 5.0 + 60.0 * 8.0);
}

#[test]
fn a_corrected_workout_feeds_previous_performance_and_keeps_entered_units() {
    for unit in [WeightUnit::Kg, WeightUnit::Lb] {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("units.sqlite");
        let (mut store, id, routine_id) = finished_workout(&path);
        store
            .update_preferences(PreferencesPatch {
                unit: Some(unit),
                ..PreferencesPatch::default()
            })
            .expect("unit setting");
        let mut edit = store.begin_history_edit(&id).expect("begin");
        let set = first_set_id(edit.workout());
        let pounds = rook_core::SetPatch {
            load: Some(rook_core::LoadPatch::Set {
                value: 225.0,
                unit: WeightUnit::Lb,
            }),
            ..Default::default()
        };
        edit.update_set(&set, pounds).expect("lb value");
        store.save_history_edit(&edit).expect("save");
        let saved = &stored(&store, &id).exercises[0].sets[0];
        assert_eq!(
            saved.weight_unit,
            Some(WeightUnit::Lb),
            "entered unit kept with the {unit:?} setting"
        );
        assert!((WeightUnit::Lb.from_kg(saved.weight_kg) - 225.0).abs() < 1e-9);

        store.start_workout(&routine_id).expect("next workout");
        let active = store
            .archive()
            .expect("archive")
            .workouts
            .into_iter()
            .find(|workout| workout.finished_ms.is_none())
            .expect("active");
        assert_eq!(
            active.exercises[0].sets[0].weight_kg, saved.weight_kg,
            "a workout started afterwards prefills the corrected value"
        );
    }
}

#[test]
fn stale_history_edits_conflict_and_change_nothing() {
    let directory = TempDir::new().expect("fixture");
    let (mut store, id, _) = finished_workout(&directory.path().join("stale.sqlite"));
    let conflict = |result: Result<(), rook_db::DataError>| {
        assert!(
            matches!(result, Err(rook_db::DataError::Conflict(_))),
            "{result:?}"
        );
    };

    // Changed by another saved edit.
    let mut first = store.begin_history_edit(&id).expect("first");
    let mut second = store.begin_history_edit(&id).expect("second");
    let set = first_set_id(first.workout());
    first.update_set(&set, kg(70.0, 8)).expect("first change");
    second.update_set(&set, kg(80.0, 8)).expect("second change");
    store.save_history_edit(&first).expect("first save");
    let after_first = store.archive().expect("archive");
    conflict(store.save_history_edit(&second));
    assert_eq!(store.archive().expect("archive"), after_first);

    // Deleted.
    let mut edit = store.begin_history_edit(&id).expect("begin");
    edit.update_set(&set, kg(95.0, 8)).expect("change");
    store.delete_workout(&id).expect("delete");
    let deleted = store.archive().expect("archive");
    conflict(store.save_history_edit(&edit));
    assert_eq!(store.archive().expect("archive"), deleted);
}

#[test]
fn history_edits_keep_the_active_workout_and_refuse_to_edit_it() {
    let directory = TempDir::new().expect("fixture");
    let (mut store, id, routine_id) = finished_workout(&directory.path().join("active.sqlite"));
    store.start_workout(&routine_id).expect("active workout");
    let active_before = store
        .archive()
        .expect("archive")
        .workouts
        .into_iter()
        .find(|workout| workout.finished_ms.is_none())
        .expect("active");
    assert!(
        store.begin_history_edit(&active_before.id).is_err(),
        "the active workout isn't a history edit"
    );

    let mut edit = store.begin_history_edit(&id).expect("begin");
    let set = first_set_id(edit.workout());
    edit.update_set(&set, kg(120.0, 3)).expect("change");
    store.save_history_edit(&edit).expect("save");
    let active_after = store
        .archive()
        .expect("archive")
        .workouts
        .into_iter()
        .find(|workout| workout.finished_ms.is_none())
        .expect("active");
    assert_eq!(
        active_after, active_before,
        "the active workout's stored values never change"
    );
}

#[test]
fn a_finish_in_the_future_is_refused_on_save() {
    let directory = TempDir::new().expect("fixture");
    let (mut store, id, _) = finished_workout(&directory.path().join("future.sqlite"));
    let before = store.archive().expect("archive");
    let mut edit = store.begin_history_edit(&id).expect("begin");
    let start = edit.workout().started_ms;
    edit.set_timing(start, start + 10 * 365 * 24 * 3_600_000, Vec::new())
        .expect("draft accepts it");
    assert!(store.save_history_edit(&edit).is_err());
    assert_eq!(store.archive().expect("archive"), before);
}

#[test]
fn edits_and_deletes_follow_backups_made_afterwards_and_earlier_backups_restore_them() {
    let directory = TempDir::new().expect("fixture");
    let (mut store, id, routine_id) = finished_workout(&directory.path().join("backup.sqlite"));
    let earlier = store
        .export_backup(PASSPHRASE.into())
        .expect("earlier backup");
    let original = store.archive().expect("archive");

    let mut edit = store.begin_history_edit(&id).expect("begin");
    let set = first_set_id(edit.workout());
    edit.set_kind(&set, rook_core::SetKind::Drop).expect("kind");
    store.save_history_edit(&edit).expect("save");
    let edited = store.archive().expect("archive");
    let after_edit = store.export_backup(PASSPHRASE.into()).expect("backup");
    let restored = Database::create_restored(
        &directory.path().join("edited.sqlite"),
        &key(23),
        after_edit,
        PASSPHRASE.into(),
    )
    .expect("restore edited");
    assert_eq!(
        restored.archive().expect("archive"),
        edited,
        "the edit and its mark survive backup"
    );
    assert!(stored(&restored, &id).edited_ms.is_some());

    store.delete_workout(&id).expect("delete");
    let after_delete = store.export_backup(PASSPHRASE.into()).expect("backup");
    let restored = Database::create_restored(
        &directory.path().join("deleted.sqlite"),
        &key(29),
        after_delete,
        PASSPHRASE.into(),
    )
    .expect("restore deleted");
    assert!(restored.archive().expect("archive").workouts.is_empty());

    let restored = Database::create_restored(
        &directory.path().join("earlier.sqlite"),
        &key(31),
        earlier,
        PASSPHRASE.into(),
    )
    .expect("restore earlier");
    assert_eq!(
        restored.archive().expect("archive"),
        original,
        "an earlier backup brings the workout back"
    );
    assert_eq!(
        restored.archive().expect("archive").routines[0].id,
        routine_id
    );
}

#[test]
fn deleting_removes_only_finished_workouts_and_keeps_routines() {
    let directory = TempDir::new().expect("fixture");
    let path = directory.path().join("delete.sqlite");
    let (mut store, id, routine_id) = finished_workout(&path);
    let routines = store.archive().expect("archive").routines;
    store.start_workout(&routine_id).expect("active");
    let active = store
        .archive()
        .expect("archive")
        .workouts
        .into_iter()
        .find(|workout| workout.finished_ms.is_none())
        .expect("active");
    assert!(
        store.delete_workout(&active.id).is_err(),
        "the active workout is discarded, not deleted"
    );
    store.delete_workout(&id).expect("delete");
    assert!(
        store.delete_workout(&id).is_err(),
        "a missing workout can't be deleted twice"
    );
    store.close().map_err(|(_, error)| error).expect("close");
    let store = Database::open(&path, &key(17))
        .map(|(database, _)| database)
        .expect("reopen");
    let archive = store.archive().expect("archive");
    assert!(
        archive.workouts.iter().all(|workout| workout.id != id),
        "still deleted after reopening"
    );
    assert_eq!(archive.routines, routines);
    assert_eq!(archive.workouts, vec![active]);
}

#[test]
fn plate_inventories_and_bar_choices_persist_validate_and_restore_on_a_replacement_device() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("plates.sqlite");
    let mut store = database(&path);
    let squat = "rook:barbell-back-squat";
    let defaults = rook_core::PlateSettings::default();
    assert_eq!(store.archive().expect("archive").settings.plates, defaults);

    let technique = rook_core::Bar {
        id: rook_core::new_id(),
        name: "Technique bar".into(),
        weight: 15.0,
    };
    let mut kg_inventory = rook_core::PlateInventory::default_kg();
    kg_inventory.bars.push(technique.clone());
    kg_inventory.plates[0].count = 0;
    store
        .replace_plate_inventory(WeightUnit::Kg, kg_inventory.clone())
        .expect("kg inventory");
    store
        .choose_exercise_bar(squat, WeightUnit::Kg, &technique.id)
        .expect("bar choice");
    let mut lb_inventory = rook_core::PlateInventory::default_lb();
    lb_inventory.plates.retain(|plate| plate.weight != 35.0);
    store
        .replace_plate_inventory(WeightUnit::Lb, lb_inventory.clone())
        .expect("lb inventory");

    let mut store = reopen(store, &path);
    let plates = store.archive().expect("archive").settings.plates;
    assert_eq!((&plates.kg, &plates.lb), (&kg_inventory, &lb_inventory));
    assert_eq!(
        plates.bar_for(squat, WeightUnit::Kg).expect("bar"),
        &technique
    );
    assert_eq!(
        plates
            .bar_for("rook:barbell-bench-press", WeightUnit::Kg)
            .expect("bar")
            .weight,
        20.0
    );
    assert_eq!(
        plates.bar_for(squat, WeightUnit::Lb).expect("bar").weight,
        45.0
    );

    let before = store.archive().expect("archive");
    let mut invalid = kg_inventory.clone();
    invalid.plates[1].weight = 1.125;
    assert!(
        store
            .replace_plate_inventory(WeightUnit::Kg, invalid)
            .is_err()
    );
    assert!(
        store
            .choose_exercise_bar("not-an-exercise", WeightUnit::Kg, &technique.id)
            .is_err()
    );
    assert!(
        store
            .choose_exercise_bar(squat, WeightUnit::Lb, &technique.id)
            .is_err(),
        "a kg bar can't be chosen for lb"
    );
    assert_eq!(
        store.archive().expect("archive"),
        before,
        "rejections change nothing"
    );

    let backup = store.export_backup(PASSPHRASE.into()).expect("backup");
    let restored = Database::create_restored(
        &directory.path().join("replacement.sqlite"),
        &key(77),
        backup,
        PASSPHRASE.into(),
    )
    .expect("restore on a replacement device");
    assert_eq!(restored.archive().expect("archive").settings.plates, plates);

    store
        .replace_plate_inventory(WeightUnit::Kg, rook_core::PlateInventory::default_kg())
        .expect("remove the technique bar");
    let plates = store.archive().expect("archive").settings.plates;
    assert!(
        plates.bar_choices.is_empty(),
        "the removed bar's choice is gone"
    );
    assert_eq!(
        plates.bar_for(squat, WeightUnit::Kg).expect("bar").weight,
        20.0
    );
}

#[test]
fn warm_ups_and_the_scheme_persist_validate_and_restore_on_a_replacement_device() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("warmups.sqlite");
    let mut store = database(&path);
    assert_eq!(
        store.archive().expect("archive").settings.warmups,
        rook_core::WarmupScheme::default()
    );
    store
        .start_empty_workout("Synthetic squat day")
        .expect("workout");
    let row = store
        .add_workout_exercise("rook:barbell-back-squat")
        .expect("squat");
    let set = active(&store).exercises[0].sets[0].id.clone();
    store.update_set(&set, kg(0.0, 5), None).expect("no weight");
    let before = store.archive().expect("archive");
    assert!(store.add_warmups(&row).is_err(), "no working weight yet");
    assert!(store.add_warmups("not-a-row").is_err());
    assert_eq!(
        store.archive().expect("archive"),
        before,
        "refusals change nothing"
    );

    store.update_set(&set, kg(140.0, 5), None).expect("weight");
    assert_eq!(store.add_warmups(&row).expect("add"), 4);
    let mut store = reopen(store, &path);
    let sets = active(&store).exercises[0].sets.clone();
    let loads: Vec<(f64, bool)> = sets
        .iter()
        .map(|set| (set.weight_kg, set.generated))
        .collect();
    assert_eq!(
        loads,
        [
            (20.0, true),
            (55.0, true),
            (85.0, true),
            (112.5, true),
            (140.0, false)
        ]
    );

    // A kind change makes a generated warm-up ordinary; other edits keep the mark.
    store
        .update_set(&sets[1].id, kg(57.5, 5), None)
        .expect("edit");
    store
        .set_set_kind(&sets[1].id, rook_core::SetKind::Warmup)
        .expect("same kind");
    assert!(active(&store).exercises[0].sets[1].generated);
    store
        .set_set_kind(&sets[1].id, rook_core::SetKind::Working)
        .expect("kind");
    assert!(!active(&store).exercises[0].sets[1].generated);

    let custom = rook_core::WarmupScheme {
        steps: vec![
            rook_core::WarmupStep {
                percent: None,
                reps: 5,
            },
            rook_core::WarmupStep {
                percent: None,
                reps: 5,
            },
            rook_core::WarmupStep {
                percent: Some(50),
                reps: 5,
            },
        ],
    };
    store.replace_warmup_scheme(custom.clone()).expect("scheme");
    let before = store.archive().expect("archive");
    let invalid = rook_core::WarmupScheme {
        steps: vec![
            rook_core::WarmupStep {
                percent: Some(50),
                reps: 5,
            },
            rook_core::WarmupStep {
                percent: None,
                reps: 5,
            },
        ],
    };
    assert!(store.replace_warmup_scheme(invalid).is_err());
    assert_eq!(
        store.archive().expect("archive"),
        before,
        "rejections change nothing"
    );

    let store = reopen(store, &path);
    let archive = store.archive().expect("archive");
    assert_eq!(archive.settings.warmups, custom);
    let backup = store.export_backup(PASSPHRASE.into()).expect("backup");
    let restored = Database::create_restored(
        &directory.path().join("replacement.sqlite"),
        &key(77),
        backup,
        PASSPHRASE.into(),
    )
    .expect("restore on a replacement device");
    let restored = restored.archive().expect("archive");
    assert_eq!(restored.settings.warmups, custom);
    assert_eq!(
        restored.workouts, archive.workouts,
        "generated marks restore"
    );
}

/// Logs a finished workout of one exercise with completed weight × reps sets.
fn logged(store: &mut Database, exercise: &str, sets: &[(f64, u32)]) -> String {
    // Distinct start times keep the record order independent of random IDs.
    std::thread::sleep(std::time::Duration::from_millis(3));
    store
        .start_empty_workout("Synthetic session")
        .expect("start");
    let row = store.add_workout_exercise(exercise).expect("exercise");
    for _ in 1..sets.len() {
        store.add_set(&row).expect("set");
    }
    let ids: Vec<String> = active(store).exercises[0]
        .sets
        .iter()
        .map(|set| set.id.clone())
        .collect();
    for (id, &(weight, reps)) in ids.iter().zip(sets) {
        store
            .update_set(id, kg(weight, reps), Some(true))
            .expect("log");
    }
    store.skip_rest().expect("rest");
    store.finish_workout().expect("finish");
    store
        .archive()
        .expect("archive")
        .workouts
        .into_iter()
        .max_by_key(|workout| workout.started_ms)
        .expect("finished")
        .id
}

fn heaviest(store: &Database, exercise: &str) -> (f64, Option<String>) {
    let book = rook_core::RecordBook::build(&store.archive().expect("archive").workouts);
    let series = book
        .series
        .iter()
        .find(|series| series.exercise_id == exercise)
        .expect("series");
    let record = &series.records[0];
    assert_eq!(record.kind, rook_core::RecordKind::HeaviestWeight);
    (record.value, record.set_id.clone())
}

/// An exercise's charted heaviest weights, oldest first (spec 006).
fn charted(store: &Database, exercise: &str) -> Vec<f64> {
    rook_core::exercise_histories(&store.archive().expect("archive").workouts)
        .iter()
        .filter(|history| history.exercise_id == exercise)
        .flat_map(|history| &history.sessions)
        .flat_map(|session| &session.values)
        .filter(|value| value.metric == rook_core::ChartMetric::HeaviestWeight)
        .map(|value| value.value)
        .collect()
}

fn markers(store: &Database, set_id: &str) -> Vec<rook_core::RecordKind> {
    rook_core::RecordBook::build(&store.archive().expect("archive").workouts)
        .markers
        .get(set_id)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn records_follow_history_edits_deletions_merges_and_restores() {
    use rook_core::RecordKind::{BestSetVolume, EstimatedOneRepMax, HeaviestWeight};
    let all = [HeaviestWeight, EstimatedOneRepMax, BestSetVolume];
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("records.sqlite");
    let mut store = database(&path);
    let input = |name: &str| rook_core::ExerciseInput {
        name: name.into(),
        measure: rook_core::MeasureType::WeightReps,
        equipment: None,
        primary_muscles: Vec::new(),
        secondary_muscles: Vec::new(),
    };
    let squat = store
        .create_exercise(input("Synthetic squat"))
        .expect("squat");
    let other = store
        .create_exercise(input("Synthetic squat copy"))
        .expect("copy");
    let set_of = |store: &Database, workout: &str| -> String {
        store
            .archive()
            .expect("archive")
            .workouts
            .iter()
            .find(|w| w.id == workout)
            .expect("workout")
            .exercises[0]
            .sets[0]
            .id
            .clone()
    };

    logged(&mut store, &squat, &[(100.0, 5)]);
    let typo = logged(&mut store, &squat, &[(1000.0, 5)]);
    let later = logged(&mut store, &squat, &[(120.0, 5)]);
    let (typo_set, later_set) = (set_of(&store, &typo), set_of(&store, &later));
    assert_eq!(heaviest(&store, &squat).0, 1000.0);
    assert_eq!(charted(&store, &squat), [100.0, 1000.0, 120.0]);
    assert_eq!(markers(&store, &typo_set).first(), Some(&HeaviestWeight));
    assert!(
        markers(&store, &later_set).is_empty(),
        "1000 kg still holds it"
    );

    // Correcting the typo moves the record to the later workout (FR-012).
    let mut edit = store.begin_history_edit(&typo).expect("begin");
    edit.update_set(&typo_set, kg(100.0, 5)).expect("correct");
    store.save_history_edit(&edit).expect("save");
    assert_eq!(heaviest(&store, &squat), (120.0, Some(later_set.clone())));
    assert_eq!(charted(&store, &squat), [100.0, 100.0, 120.0]);
    assert!(
        markers(&store, &typo_set).is_empty(),
        "100 kg ties the baseline"
    );
    assert_eq!(markers(&store, &later_set), all);

    // Deleting that workout gives the record back to the earliest 100 kg.
    store.delete_workout(&later).expect("delete");
    let (value, holder) = heaviest(&store, &squat);
    assert_eq!(value, 100.0);
    assert_eq!(charted(&store, &squat), [100.0, 100.0]);
    assert_ne!(
        holder,
        Some(typo_set.clone()),
        "the earliest equal set holds it"
    );

    // A merge combines history: the copy's own baseline now beats the squat's best.
    let copied = logged(&mut store, &other, &[(130.0, 5)]);
    let copied_set = set_of(&store, &copied);
    assert!(
        markers(&store, &copied_set).is_empty(),
        "first session of its own exercise"
    );
    let preview = store
        .merge_preview(std::slice::from_ref(&other), &squat)
        .expect("preview");
    store
        .merge_exercises(std::slice::from_ref(&other), &squat, &preview.fingerprint)
        .expect("merge");
    assert_eq!(heaviest(&store, &squat).0, 130.0);
    assert_eq!(charted(&store, &squat), [100.0, 100.0, 130.0]);
    assert!(
        charted(&store, &other).is_empty(),
        "the copy's history moved"
    );
    assert_eq!(markers(&store, &copied_set), all);

    // A restore on a replacement device gives the same records and histories.
    let workouts = store.archive().expect("archive").workouts;
    let book = rook_core::RecordBook::build(&workouts);
    let histories = rook_core::exercise_histories(&workouts);
    let backup = store.export_backup(PASSPHRASE.into()).expect("backup");
    let restored = Database::create_restored(
        &directory.path().join("replacement.sqlite"),
        &key(77),
        backup,
        PASSPHRASE.into(),
    )
    .expect("restore on a replacement device");
    let restored = restored.archive().expect("archive").workouts;
    assert_eq!(rook_core::RecordBook::build(&restored), book);
    assert_eq!(rook_core::exercise_histories(&restored), histories);
}

/// Writes the synthetic backup that the Debug `long-history` fixture restores
/// (spec 006, SC-004): 1,000 workouts of five exercises and 20 sets. Run with
/// `cargo test --release -p rook-db write_long_history -- --ignored`, and delete
/// `target/long-history.rook.age` afterwards.
#[test]
#[ignore = "writes a local file for a manual timing check"]
fn write_long_history_backup() {
    use rook_core::{MeasureType, SetKind, Workout, WorkoutExercise, WorkoutSet, new_id};
    const EXERCISES: [(&str, &str); 5] = [
        ("rook:barbell-back-squat", "Barbell back squat"),
        ("rook:barbell-bench-press", "Barbell bench press"),
        ("rook:deadlift", "Deadlift"),
        ("rook:romanian-deadlift", "Romanian deadlift"),
        ("rook:barbell-row", "Barbell row"),
    ];
    const DAY: i64 = 86_400_000;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_millis() as i64;
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut archive = database(&directory.path().join("seed.sqlite"))
        .archive()
        .expect("archive");
    for day in 1..=1_000_i64 {
        let start = now - day * DAY;
        let mut workout = Workout::empty("Synthetic session", start).expect("workout");
        workout.finished_ms = Some(start + 3_600_000);
        workout.exercises = EXERCISES
            .iter()
            .map(|&(id, name)| WorkoutExercise {
                id: new_id(),
                template_id: new_id(),
                exercise_id: id.into(),
                name: name.into(),
                rest_seconds: 90,
                sets: (0..4)
                    .map(|index| WorkoutSet {
                        completed: true,
                        weight_unit: Some(WeightUnit::Kg),
                        ..WorkoutSet::new(
                            100.0 + (day % 40) as f64 - (day / 20) as f64,
                            5 + index,
                            SetKind::Working,
                        )
                    })
                    .collect(),
                note: None,
                measure: MeasureType::WeightReps,
            })
            .collect();
        archive.workouts.push(workout);
    }
    archive.validate().expect("valid synthetic archive");
    let phrase = "synthetic long history";
    let encryptor = age::Encryptor::with_user_passphrase(SecretString::from(phrase.to_owned()));
    let mut backup = Vec::new();
    let mut writer = encryptor.wrap_output(&mut backup).expect("age writer");
    writer
        .write_all(&serde_json::to_vec(&archive).expect("serialize"))
        .expect("encrypt");
    writer.finish().expect("finish");
    rook_db::decrypt_backup(&backup, phrase.into()).expect("readable backup");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/long-history.rook.age");
    fs::write(path, backup).expect("write backup");
}

fn plan(exercise_id: &str, name: &str) -> ExerciseDraft {
    ExerciseDraft {
        id: None,
        exercise_id: Some(exercise_id.into()),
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

/// Saves a new routine and returns its ID; new routines go last in No folder.
fn save(store: &mut Database, name: &str) -> String {
    store
        .save_routine(
            None,
            name.into(),
            vec![plan("rook:barbell-bench-press", "Barbell bench press")],
        )
        .expect("routine");
    let archive = store.archive().expect("archive");
    let id = archive.layout.unfiled.last().expect("listed").clone();
    let saved = archive.routines.iter().find(|routine| routine.id == id);
    assert_eq!(saved.expect("saved last").name, name);
    id
}

fn layout(store: &Database) -> rook_core::RoutineLayout {
    store.archive().expect("archive").layout
}

fn user_exercise(name: &str, measure: rook_core::MeasureType) -> rook_core::ExerciseInput {
    rook_core::ExerciseInput {
        name: name.into(),
        measure,
        equipment: None,
        primary_muscles: Vec::new(),
        secondary_muscles: Vec::new(),
    }
}

#[test]
fn an_order_survives_reopening_and_edits_to_routines_and_exercises() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("order.sqlite");
    let mut store = database(&path);
    let weight_reps = rook_core::MeasureType::WeightReps;
    let press = store
        .create_exercise(user_exercise("Synthetic press", weight_reps))
        .expect("press");
    let ids: Vec<_> = ["D", "C", "B", "A"]
        .iter()
        .map(|name| save(&mut store, name))
        .collect();
    assert_eq!(layout(&store).unfiled, ids, "creation order");
    let folder = store
        .create_routine_folder("Block", Some(&ids[2]))
        .expect("folder");
    store
        .move_routine(&ids[3], Some(&folder), Some(0))
        .expect("into the folder");
    store.move_routine(&ids[1], None, Some(0)).expect("first");
    let arranged = layout(&store);
    assert_eq!(arranged.unfiled, [ids[1].clone(), ids[0].clone()]);
    assert_eq!(
        arranged.folders[0].routines,
        [ids[3].clone(), ids[2].clone()]
    );
    store = reopen(store, &path);
    assert_eq!(layout(&store), arranged);

    store
        .save_routine(
            Some(ids[2].clone()),
            "Zebra".into(),
            vec![plan(&press, "Synthetic press")],
        )
        .expect("rename and edit");
    assert_eq!(layout(&store), arranged);
    store
        .update_exercise(
            &press,
            user_exercise("Synthetic press", rook_core::MeasureType::Duration),
        )
        .expect("measure");
    assert_eq!(layout(&store), arranged);
    let target = store
        .create_exercise(user_exercise(
            "Synthetic hold",
            rook_core::MeasureType::Duration,
        ))
        .expect("target");
    let sources = [press];
    let preview = store.merge_preview(&sources, &target).expect("preview");
    store
        .merge_exercises(&sources, &target, &preview.fingerprint)
        .expect("merge");
    assert_eq!(layout(&store), arranged);
}

#[test]
fn deleting_a_folder_never_changes_a_workout_and_failures_change_nothing() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut store = database(&directory.path().join("folders.sqlite"));
    let ids: Vec<_> = ["A", "B", "C", "D"]
        .iter()
        .map(|name| save(&mut store, name))
        .collect();
    store.start_workout(&ids[0]).expect("start");
    let set = first_set_id(&active(&store));
    store.set_completed(&set, true).expect("complete");
    store.finish_workout().expect("finish");
    let finished = store.archive().expect("archive").workouts[0].id.clone();
    store.start_workout(&ids[1]).expect("start another");
    let workouts = store.archive().expect("archive").workouts;
    let gone = store
        .create_routine_folder("Deleted", Some(&ids[0]))
        .expect("folder");
    store
        .move_routine(&ids[1], Some(&gone), None)
        .expect("move");
    let kept = store
        .create_routine_folder("Kept", Some(&ids[2]))
        .expect("folder");

    let before = store.archive().expect("archive");
    let unknown = rook_core::new_id();
    type Attempt<'a> = Box<dyn Fn(&mut Database) -> bool + 'a>;
    let attempts: Vec<(&str, Attempt)> = vec![
        (
            "repeated name",
            Box::new(|store| store.create_routine_folder("kept", None).is_err()),
        ),
        (
            "new folder with an unknown routine",
            Box::new(|store| store.create_routine_folder("New", Some(&unknown)).is_err()),
        ),
        (
            "rename to a taken name",
            Box::new(|store| store.rename_routine_folder(&gone, " KEPT ").is_err()),
        ),
        (
            "folder past the end",
            Box::new(|store| store.move_routine_folder(&gone, 2).is_err()),
        ),
        (
            "delete an unknown folder",
            Box::new(|store| store.delete_routine_folder(&unknown, true).is_err()),
        ),
        (
            "routine past the end",
            Box::new(|store| store.move_routine(&ids[0], None, Some(2)).is_err()),
        ),
        (
            "unknown target folder",
            Box::new(|store| store.move_routine(&ids[0], Some(&unknown), None).is_err()),
        ),
        (
            "duplicate an unknown routine",
            Box::new(|store| store.duplicate_routine(&unknown).is_err()),
        ),
        (
            "delete an unknown routine",
            Box::new(|store| store.delete_routine(&unknown).is_err()),
        ),
    ];
    for (name, fails) in &attempts {
        assert!(fails(&mut store), "{name}");
        assert_eq!(store.archive().expect("archive"), before, "{name}");
    }

    store.move_routine_folder(&kept, 0).expect("reorder");
    store
        .rename_routine_folder(&kept, "Renamed")
        .expect("rename");
    let first = layout(&store).folders[0].clone();
    assert_eq!((first.id, first.name), (kept.clone(), "Renamed".into()));
    store
        .delete_routine_folder(&kept, false)
        .expect("keep routines");
    let after = store.archive().expect("archive");
    assert_eq!(after.layout.unfiled, [ids[3].clone(), ids[2].clone()]);
    assert_eq!(after.routines, before.routines);
    assert_eq!(after.workouts, workouts);
    store
        .delete_routine_folder(&gone, true)
        .expect("delete routines");
    let after = store.archive().expect("archive");
    assert!(after.layout.folders.is_empty());
    let mut left: Vec<_> = after.routines.iter().map(|r| r.id.clone()).collect();
    left.sort_by_key(|id| ids.iter().position(|item| item == id));
    assert_eq!(left, ids[2..]);
    assert_eq!(after.workouts, workouts);

    let saved = store
        .save_workout_as_routine(&finished, "Saved")
        .expect("save as routine");
    store.delete_routine(&ids[3]).expect("delete");
    assert_eq!(layout(&store).unfiled, [ids[2].clone(), saved]);
}

/// 20 routines in four folders, one of them empty, and in none.
fn arranged_store(path: &Path) -> Database {
    let mut store = database(path);
    let ids: Vec<_> = (0..20)
        .map(|index| save(&mut store, &format!("Synthetic {index}")))
        .collect();
    for (name, routines) in [
        ("Strength block", &ids[3..9]),
        ("Travel", &ids[12..14]),
        ("Deload", &ids[0..0]),
        ("Hypertrophy", &ids[14..19]),
    ] {
        let folder = store.create_routine_folder(name, None).expect("folder");
        for id in routines {
            store
                .move_routine(id, Some(&folder), Some(0))
                .expect("move");
        }
    }
    store
}

#[test]
fn an_arrangement_survives_reopening_and_a_restore_on_a_replacement_device() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("arranged.sqlite");
    let store = arranged_store(&path);
    let expected = store.archive().expect("archive");
    let sizes: Vec<_> = expected
        .layout
        .folders
        .iter()
        .map(|folder| folder.routines.len())
        .collect();
    assert_eq!(sizes, [6, 2, 0, 5]);
    assert_eq!(expected.layout.unfiled.len(), 7);
    let store = reopen(store, &path);
    assert_eq!(store.archive().expect("archive"), expected);
    let restored = Database::create_restored(
        &directory.path().join("replacement.sqlite"),
        &key(99),
        store.export_backup(PASSPHRASE.into()).expect("backup"),
        PASSPHRASE.into(),
    )
    .expect("restore");
    assert_eq!(restored.archive().expect("archive"), expected);
}

#[test]
fn restoring_a_backup_without_an_arrangement_replaces_the_current_one() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut source = database(&directory.path().join("source.sqlite"));
    let [b, c, a] = ["b", "C", "A"].map(|name| save(&mut source, name));
    let mut json = serde_json::to_value(source.archive().expect("archive")).expect("json");
    json["version"] = 10.into();
    json.as_object_mut().expect("archive").remove("layout");
    let encryptor = age::Encryptor::with_user_passphrase(SecretString::from(PASSPHRASE.to_owned()));
    let mut backup = Vec::new();
    let mut writer = encryptor.wrap_output(&mut backup).expect("age writer");
    writer
        .write_all(&serde_json::to_vec(&json).expect("version 10"))
        .expect("write");
    writer.finish().expect("finish");

    arranged_store(&directory.path().join("arranged.sqlite"));
    let restored = Database::create_restored(
        &directory.path().join("restored.sqlite"),
        &key(31),
        backup.clone(),
        PASSPHRASE.into(),
    )
    .expect("restore")
    .archive()
    .expect("archive");
    assert!(restored.layout.folders.is_empty());
    assert_eq!(restored.layout.unfiled, [a, b, c]);
    let parsed = rook_db::decrypt_backup(&backup, PASSPHRASE.into()).expect("second parse");
    assert_eq!(restored, parsed, "a retried restore recognizes its data");
}

#[test]
fn a_duplicate_is_independent_and_shares_exercise_history() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let mut store = database(&directory.path().join("duplicate.sqlite"));
    let exercise = store
        .create_exercise(user_exercise(
            "Synthetic press",
            rook_core::MeasureType::WeightReps,
        ))
        .expect("exercise");
    store
        .save_routine(
            None,
            "Upper A".into(),
            vec![plan(&exercise, "Synthetic press")],
        )
        .expect("routine");
    let original = layout(&store).unfiled[0].clone();
    let other = save(&mut store, "Lower A");
    let folder = store
        .create_routine_folder("Block", Some(&original))
        .expect("folder");
    store
        .move_routine(&other, Some(&folder), None)
        .expect("move");
    store.start_workout(&original).expect("start");
    let set = first_set_id(&active(&store));
    store
        .update_set(&set, kg(82.5, 3), Some(true))
        .expect("log");
    store.finish_workout().expect("finish");
    // Saving a routine refuses a newly chosen archived exercise; a copy keeps it.
    store
        .set_exercise_archived(&exercise, true)
        .expect("archive");

    let before = store.archive().expect("archive");
    let copy = store.duplicate_routine(&original).expect("duplicate");
    let after = store.archive().expect("archive");
    assert_eq!(
        after.layout.folders[0].routines,
        [original.clone(), copy.clone(), other]
    );
    assert_eq!(after.workouts, before.workouts);
    let find = |store: &Database, id: &str| {
        let routines = store.archive().expect("archive").routines;
        routines.into_iter().find(|routine| routine.id == id)
    };
    let source = find(&store, &original).expect("original");
    let copied = find(&store, &copy).expect("copy");
    assert_eq!(copied.name, "Upper A copy");
    assert_eq!(copied.exercises[0].exercise_id, exercise);
    assert_ne!(copied.exercises[0].id, source.exercises[0].id);

    store.start_workout(&copy).expect("start the copy");
    let started = active(&store);
    let prefilled = &started.exercises[0].sets[0];
    assert_eq!((prefilled.weight_kg, prefilled.reps), (82.5, 3));
    store.discard_workout().expect("discard");

    let edited = |routine: &rook_core::Routine| ExerciseDraft {
        id: Some(routine.exercises[0].id.clone()),
        reps: 12,
        ..plan(&exercise, "Synthetic press")
    };
    store
        .save_routine(Some(copy.clone()), "Changed".into(), vec![edited(&copied)])
        .expect("edit the copy");
    store.move_routine(&copy, None, None).expect("move");
    assert_eq!(find(&store, &original), Some(source.clone()));
    let changed = find(&store, &copy);
    store
        .save_routine(
            Some(original.clone()),
            "Upper B".into(),
            vec![edited(&source)],
        )
        .expect("edit the original");
    assert_eq!(find(&store, &copy), changed);
    let second = store.duplicate_routine(&original).expect("second copy");
    let kept = find(&store, &second);
    store.delete_routine(&copy).expect("delete a copy");
    assert!(find(&store, &original).is_some());
    store.delete_routine(&original).expect("delete original");
    assert_eq!(find(&store, &second), kept);
}

fn key_check_matches(path: &Path, byte: u8) -> bool {
    let bytes = fs::read(path.with_extension("sqlite.kchk")).expect("key check beside the library");
    let app = kafkade_crypt::AppId::new("rook").expect("app id");
    kafkade_crypt::KeyCheck::compare(&bytes, &key(byte), &app)
        == kafkade_crypt::KeyCheckResult::Matches
}

#[test]
fn creating_writes_a_matching_key_check() {
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("rook.sqlite");
    database(&path);
    let mut names: Vec<_> = fs::read_dir(directory.path())
        .expect("folder")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("name")
        })
        .collect();
    names.sort();
    // The lease's file is kafkade-store's and holds nothing (vault format L35).
    assert_eq!(
        names,
        ["rook.sqlite", "rook.sqlite.kchk", "rook.sqlite.lease"]
    );
    assert_eq!(
        fs::metadata(directory.path().join("rook.sqlite.lease"))
            .expect("lease")
            .len(),
        0
    );
    assert!(key_check_matches(&path, 17));
    assert!(!key_check_matches(&path, 18));
    assert!(
        Database::create(&path, &key(17)).is_err(),
        "creating never replaces a library"
    );
}

#[test]
fn no_workout_text_in_any_library_file() {
    const NOTE: &str = "PRIVATE_SYNTHETIC_NOTE";
    let directory = TempDir::new().expect("temporary fixture directory");
    let path = directory.path().join("rook.sqlite");
    let mut store = database(&path);
    let routine_id = routine(&mut store);
    store.start_workout(&routine_id).expect("start workout");
    store
        .set_workout_note(Some(NOTE.into()))
        .expect("workout note");
    let set = store.archive().expect("archive").workouts[0].exercises[0].sets[0]
        .id
        .clone();
    store
        .update_set(&set, kg(60.0, 8), Some(true))
        .expect("log a set");
    // Hold a write open so the rollback journal exists while the folder is read.
    let writer = rusqlite::Connection::open(&path).expect("second connection");
    writer
        .pragma_update(None, "key", format!("x'{}'", "11".repeat(32)))
        .expect("synthetic key");
    writer
        .execute_batch("BEGIN IMMEDIATE; UPDATE workouts SET body = body || ' ';")
        .expect("open transaction");
    let mut files = 0;
    for entry in fs::read_dir(directory.path()).expect("folder") {
        let bytes = fs::read(entry.expect("entry").path()).expect("file");
        files += 1;
        for text in [MARKER, NOTE, "Synthetic press"] {
            assert!(
                !bytes
                    .windows(text.len())
                    .any(|window| window == text.as_bytes()),
                "{text} found in a library file"
            );
        }
    }
    assert_eq!(
        files, 4,
        "database, journal, key check and the empty lease file"
    );
    writer.execute_batch("ROLLBACK").expect("rollback");
}

// Spec 008: every refusal from safe opening, one test per vault-format row rook can reach.

type Folder = std::collections::BTreeMap<String, Vec<u8>>;

/// Every file in the folder but kafkade-store's lease file, which taking the lease may create and
/// which always stays empty (spec 013, FR-004; vault format L35, L36).
fn snapshot(directory: &Path) -> Folder {
    fs::read_dir(directory)
        .expect("folder")
        .filter_map(|entry| {
            let entry = entry.expect("entry");
            let name = entry.file_name().into_string().expect("name");
            let bytes = fs::read(entry.path()).expect("file");
            if name.ends_with(".lease") {
                assert!(bytes.is_empty(), "the lease file holds nothing");
                return None;
            }
            Some((name, bytes))
        })
        .collect()
}

fn refusal(result: Result<(Database, rook_db::OpenNotice), rook_db::DataError>) -> LibraryRefusal {
    match result {
        Err(rook_db::DataError::Library(refusal)) => refusal,
        Err(error) => panic!("expected a library refusal, got {error}"),
        Ok(_) => panic!("expected a library refusal, but the library opened"),
    }
}

/// A closed library with one routine, in its own folder.
fn library(directory: &TempDir) -> std::path::PathBuf {
    let path = directory.path().join("rook.sqlite");
    let mut store = database(&path);
    routine(&mut store);
    store.close().map_err(|(_, error)| error).expect("close");
    path
}

fn assert_refused_unchanged(path: &Path, key_byte: u8, expected: LibraryRefusal) {
    let folder = path.parent().expect("folder");
    let before = snapshot(folder);
    assert_eq!(refusal(Database::open(path, &key(key_byte))), expected);
    assert_eq!(snapshot(folder), before, "{expected:?} changed a file");
}

#[test]
fn refusal_l3_wrong_provider() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    let other = if cfg!(target_vendor = "apple") {
        kafkade_store::Provider::OpenSsl
    } else {
        kafkade_store::Provider::CommonCrypto
    };
    let before = snapshot(directory.path());
    let app = kafkade_crypt::AppId::new("rook").expect("app id");
    let error = kafkade_store::open(&path, &key(17), &app, other, kafkade_store::Repair::Refuse)
        .expect_err("another provider is refused");
    assert_eq!(
        LibraryRefusal::from(error),
        LibraryRefusal::UnsafeDatabaseCode
    );
    assert_eq!(snapshot(directory.path()), before);
}

#[test]
fn refusal_l4_missing_database() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    fs::remove_file(&path).expect("remove database");
    assert_refused_unchanged(&path, 17, LibraryRefusal::NotFound);
    assert!(!path.exists(), "nothing was created");
}

#[test]
fn refusal_l5_empty_file() {
    let directory = TempDir::new().expect("fixture");
    let path = directory.path().join("rook.sqlite");
    fs::write(&path, []).expect("empty file");
    assert_refused_unchanged(&path, 17, LibraryRefusal::NotEncrypted);
}

#[test]
fn refusal_l6_plain_sqlite() {
    let directory = TempDir::new().expect("fixture");
    let path = directory.path().join("rook.sqlite");
    rusqlite::Connection::open(&path)
        .expect("plain database")
        .execute_batch("CREATE TABLE routines (id TEXT PRIMARY KEY, body TEXT NOT NULL);")
        .expect("plain table");
    assert_refused_unchanged(&path, 17, LibraryRefusal::NotEncrypted);
}

#[test]
fn refusal_l7_wrong_key() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    assert_refused_unchanged(&path, 18, LibraryRefusal::ProbablyWrongKey);
}

/// Flips one bit in page 1 after SQLCipher's salt, so the page fails its authentication.
fn damage_page_one(path: &Path) {
    let mut bytes = fs::read(path).expect("database");
    bytes[200] ^= 1;
    fs::write(path, bytes).expect("damaged database");
}

#[test]
fn refusal_l8_damaged_page() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    damage_page_one(&path);
    assert_refused_unchanged(&path, 17, LibraryRefusal::ProbablyDamaged);
}

#[test]
fn refusal_l9_damaged_without_key_check() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    damage_page_one(&path);
    fs::remove_file(path.with_extension("sqlite.kchk")).expect("remove key check");
    assert_refused_unchanged(&path, 17, LibraryRefusal::WrongKeyOrDamaged);
}

#[test]
fn refusal_l15_busy() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    let holder = rusqlite::Connection::open(&path).expect("second connection");
    holder
        .pragma_update(None, "key", format!("x'{}'", "11".repeat(32)))
        .expect("synthetic key");
    holder
        .execute_batch("BEGIN EXCLUSIVE;")
        .expect("hold the library");
    let before = snapshot(directory.path());
    assert_eq!(
        refusal(Database::open(&path, &key(17))),
        LibraryRefusal::Busy
    );
    assert_eq!(snapshot(directory.path()), before);
    holder.execute_batch("ROLLBACK;").expect("release");
}

#[test]
fn refusal_l16_already_exists() {
    let directory = TempDir::new().expect("fixture");
    library(&directory);
    for leftover in ["rook.sqlite", "rook.sqlite-journal", "rook.sqlite.kchk"] {
        let other = TempDir::new().expect("fixture");
        let source = directory.path().join(leftover);
        if source.exists() {
            fs::copy(source, other.path().join(leftover)).expect("copy");
        } else {
            fs::write(other.path().join(leftover), b"synthetic journal").expect("journal");
        }
        let before = snapshot(other.path());
        let result = Database::create(&other.path().join("rook.sqlite"), &key(17));
        assert!(
            matches!(
                result,
                Err(rook_db::DataError::Library(LibraryRefusal::AlreadyExists))
            ),
            "{leftover}"
        );
        assert_eq!(snapshot(other.path()), before);
    }
}

/// A copy of the library taken while a write is open: the database and a hot journal, as a
/// crash leaves them, plus the key check.
fn crashed_copy(directory: &TempDir) -> TempDir {
    let path = library(directory);
    let writer = rusqlite::Connection::open(&path).expect("second connection");
    writer
        .pragma_update(None, "key", format!("x'{}'", "11".repeat(32)))
        .expect("synthetic key");
    writer
        .execute_batch("PRAGMA cache_size = 0; BEGIN IMMEDIATE; DELETE FROM routines; ")
        .expect("open write");
    writer
        .cache_flush()
        .expect("write the change to the database while the journal holds the original");
    let crashed = TempDir::new().expect("fixture");
    for name in ["rook.sqlite", "rook.sqlite-journal", "rook.sqlite.kchk"] {
        fs::copy(directory.path().join(name), crashed.path().join(name)).expect("copy");
    }
    writer.execute_batch("ROLLBACK;").expect("rollback");
    crashed
}

#[test]
fn a_hot_journal_is_repaired_when_the_key_check_matches() {
    let directory = TempDir::new().expect("fixture");
    let crashed = crashed_copy(&directory);
    let (store, notice) =
        Database::open(&crashed.path().join("rook.sqlite"), &key(17)).expect("repaired");
    assert!(notice.journal_repaired);
    assert_eq!(
        store.archive().expect("archive").routines.len(),
        1,
        "the interrupted change was undone"
    );
}

#[test]
fn a_hot_journal_is_kept_without_a_matching_key_check() {
    let directory = TempDir::new().expect("fixture");
    let crashed = crashed_copy(&directory);
    fs::remove_file(crashed.path().join("rook.sqlite.kchk")).expect("remove key check");
    assert_refused_unchanged(
        &crashed.path().join("rook.sqlite"),
        17,
        LibraryRefusal::NeedsRepair,
    );
}

fn raw(path: &Path) -> rusqlite::Connection {
    let connection = rusqlite::Connection::open(path).expect("raw connection");
    connection
        .pragma_update(None, "key", format!("x'{}'", "11".repeat(32)))
        .expect("synthetic key");
    connection
}

#[test]
fn an_earlier_build_library_is_refused_unchanged() {
    let directory = TempDir::new().expect("fixture");
    let path = directory.path().join("rook.sqlite");
    // As builds before spec 008 made it: a raw key, rook's own schema number, no key check.
    raw(&path)
        .execute_batch(
            "CREATE TABLE routines (id TEXT PRIMARY KEY, body TEXT NOT NULL);
             PRAGMA user_version = 12;",
        )
        .expect("earlier library");
    assert_refused_unchanged(&path, 17, LibraryRefusal::EarlierBuild);
    assert!(
        !path.with_extension("sqlite.kchk").exists(),
        "no key check is written beside a refused library"
    );
}

#[test]
fn a_newer_step_is_refused() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    raw(&path)
        // Far past rook's last step, which grows with new migrations.
        .pragma_update(None, "user_version", 1_000)
        .expect("newer step");
    assert_refused_unchanged(&path, 17, LibraryRefusal::NewerBuild);
}

#[test]
fn another_set_is_refused() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    raw(&path)
        .pragma_update(None, "application_id", 7)
        .expect("another set's mark");
    assert_refused_unchanged(&path, 17, LibraryRefusal::NotRook);
}

// Spec 008 US3: a library that opens fixes its own key check.

#[test]
fn a_missing_or_wrong_key_check_is_repaired_on_open() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    let key_check = path.with_extension("sqlite.kchk");
    let app = kafkade_crypt::AppId::new("rook").expect("app id");
    let other = kafkade_crypt::KeyCheck::make(&key(18), &app).expect("another key's check");
    for damage in [None, Some(other.to_bytes()), Some(b"KCHK".to_vec())] {
        match &damage {
            None => fs::remove_file(&key_check).expect("remove"),
            Some(bytes) => fs::write(&key_check, bytes).expect("replace"),
        }
        let (store, notice) = Database::open(&path, &key(17)).expect("opens");
        assert!(notice.key_check_repaired && !notice.journal_repaired);
        assert!(key_check_matches(&path, 17));
        store.close().map_err(|(_, error)| error).expect("close");
    }
}

#[test]
fn a_newer_key_check_is_left_alone() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    let key_check = path.with_extension("sqlite.kchk");
    let mut newer = fs::read(&key_check).expect("key check");
    newer[4] = 1;
    fs::write(&key_check, &newer).expect("newer version");
    let (_, notice) = Database::open(&path, &key(17)).expect("opens");
    assert!(!notice.key_check_repaired);
    assert_eq!(fs::read(&key_check).expect("key check"), newer);
}

fn inspect(path: &Path) -> kafkade_store::Inspection {
    let app = kafkade_crypt::AppId::new("rook").expect("app id");
    let provider = if cfg!(target_vendor = "apple") {
        kafkade_store::Provider::CommonCrypto
    } else {
        kafkade_store::Provider::OpenSsl
    };
    kafkade_store::inspect(path, &key(17), &app, provider).expect("inspected")
}

/// A new library, first or restored, appears already migrated with a matching key check (spec 010,
/// US1).
#[test]
fn a_new_library_is_migrated_with_a_matching_key_check() {
    let directory = TempDir::new().expect("fixture");
    let first = directory.path().join("first").join("rook.sqlite");
    let restored = directory.path().join("restored").join("rook.sqlite");
    fs::create_dir_all(first.parent().expect("folder")).expect("folder");
    fs::create_dir_all(restored.parent().expect("folder")).expect("folder");
    drop(database(&first));
    let mut source = database(&directory.path().join("source.sqlite"));
    routine(&mut source);
    let backup = source.export_backup(PASSPHRASE.into()).expect("backup");
    drop(
        Database::create_restored(&restored, &key(17), backup, PASSPHRASE.into())
            .expect("restored"),
    );
    for path in [first, restored] {
        let inspection = inspect(&path);
        assert_eq!(
            inspection.key_check,
            Some(kafkade_store::KeyCheckState::Matches)
        );
        let kafkade_store::Database::Readable(header) = inspection.database else {
            panic!("{:?}", inspection.database);
        };
        // rook's last step is checked against the set in `fresh_stores_start_at_the_migration_sets_last_step`.
        assert!(header.user_version >= 1 && header.has_objects, "{header:?}");
    }
}

/// Resuming a first launch creates only where none of the library's files is there, and
/// otherwise opens what is there (spec 010, D1).
#[test]
fn resume_creates_only_without_library_files_and_otherwise_opens() {
    let directory = TempDir::new().expect("fixture");
    let empty = directory.path().join("empty").join("rook.sqlite");
    fs::create_dir_all(empty.parent().expect("folder")).expect("folder");
    let (store, _) = Database::resume(&empty, &key(17)).expect("created");
    drop(store);
    assert!(empty.exists());

    let leftovers = directory.path().join("leftovers").join("rook.sqlite");
    let folder = leftovers.parent().expect("folder");
    fs::create_dir_all(folder).expect("folder");
    let leftover = folder.join("rook.sqlite.creating-0123456789abcdef");
    fs::write(&leftover, b"made up").expect("leftover");
    drop(Database::resume(&leftovers, &key(17)).expect("created"));
    assert!(!leftover.exists(), "creating removes its leftovers");

    let made = TempDir::new().expect("library");
    let path = library(&made);
    let (store, _) = Database::resume(&path, &key(17)).expect("opened");
    assert_eq!(store.archive().expect("archive").routines.len(), 1);
    drop(store);
    let before = snapshot(made.path());
    assert_eq!(
        refusal(Database::resume(&path, &key(18))),
        LibraryRefusal::ProbablyWrongKey
    );
    assert_eq!(snapshot(made.path()), before);
}

/// A library with no rook migrations: kafkade-store publishes a library only once it is migrated,
/// so this was never a rook library that finished being created, and it is refused (spec 010, D2).
#[test]
fn a_library_with_no_rook_migrations_is_refused_unchanged() {
    for keep_key_check in [true, false] {
        let directory = TempDir::new().expect("fixture");
        let path = directory.path().join("rook.sqlite");
        // Page 1 under the device key, and no schema, mark or step.
        raw(&path).execute_batch("VACUUM;").expect("empty library");
        if keep_key_check {
            // A key check depends only on the key and the app, so another library's matches.
            let other = TempDir::new().expect("other");
            let made = library(&other);
            fs::copy(
                made.with_extension("sqlite.kchk"),
                path.with_extension("sqlite.kchk"),
            )
            .expect("key check");
            assert!(key_check_matches(&path, 17));
        }
        assert_refused_unchanged(&path, 17, LibraryRefusal::Unfinished);
    }
}

#[test]
fn a_library_held_after_the_first_read_is_reported_busy() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    // A reader that starts after safe opening's own read: the write lock rook needs to migrate
    // and to set its journal mode waits, then reports busy, as a held library should.
    let holder = raw(&path);
    holder
        .execute_batch("BEGIN IMMEDIATE;")
        .expect("hold a write lock");
    let before = snapshot(directory.path());
    let result = Database::open(&path, &key(17));
    assert!(
        matches!(
            result,
            Err(rook_db::DataError::Library(LibraryRefusal::Busy))
        ),
        "{:?}",
        result.as_ref().err()
    );
    assert_eq!(snapshot(directory.path()), before);
    holder.execute_batch("ROLLBACK;").expect("release");
}

// Spec 013 US3: a library behind a rollback is classified from the header opening read after the
// rollback, and accepted or refused in the same open (vault format L29, L30).

/// A child that writes `role`'s header values (`name=value` pairs) to the library in `dir` without
/// committing, spills them to the database file, and holds there until it is killed, leaving a hot
/// journal as a crash does.
#[test]
fn child_writing_an_uncommitted_header() {
    let Some((role, dir)) = kafkade_testkit::child::role() else {
        return;
    };
    let writer = raw(&dir.join("rook.sqlite"));
    writer
        .execute_batch("PRAGMA cache_size = 0; BEGIN IMMEDIATE;")
        .expect("open write");
    for pair in role.split(',') {
        let (name, value) = pair.split_once('=').expect("name=value");
        let value: i64 = value.parse().expect("number");
        writer.pragma_update(None, name, value).expect("header");
    }
    // A header change alone isn't spilled before the commit; a new table is, with the header.
    writer
        .execute_batch(
            "CREATE TABLE uncommitted (x); INSERT INTO uncommitted VALUES (zeroblob(9000));",
        )
        .expect("uncommitted table");
    writer
        .cache_flush()
        .expect("spill the change to the database file");
    kafkade_testkit::child::ready();
    kafkade_testkit::child::wait_until_done();
}

/// rook's mark, as a library it made records it.
fn rook_mark() -> i64 {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    raw(&path)
        .query_row("PRAGMA application_id", [], |row| row.get(0))
        .expect("mark")
}

/// What a library holds, read through a plain keyed connection: its header, and each table with
/// its row count.
fn contents(path: &Path) -> (i64, i64, Vec<(String, i64)>) {
    let connection = raw(path);
    let header = |name: &str| -> i64 {
        connection
            .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .expect("header")
    };
    let (mark, step) = (header("application_id"), header("user_version"));
    let mut tables = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .expect("schema")
        .query_map([], |row| row.get::<_, String>(0))
        .expect("tables")
        .collect::<Result<Vec<_>, _>>()
        .expect("names")
        .into_iter()
        .map(|table| {
            let rows = connection
                .query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |row| {
                    row.get(0)
                })
                .expect("rows");
            (table, rows)
        })
        .collect::<Vec<_>>();
    tables.sort();
    (mark, step, tables)
}

/// Leaves `uncommitted` behind a hot journal in the library's folder: a writer killed mid-write.
fn behind_a_hot_journal(path: &Path, uncommitted: &str) {
    let folder = path.parent().expect("folder");
    kafkade_testkit::child::Child::start(
        "child_writing_an_uncommitted_header",
        uncommitted,
        folder,
    )
    .kill();
    assert!(
        path.with_extension("sqlite-journal").exists(),
        "the killed writer left its journal"
    );
}

#[test]
fn libraries_rook_accepts_open_after_a_rollback() {
    let newer = "user_version=1000";
    // Part way: a step behind, as an earlier rook left it; the uncommitted header looks newer.
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    raw(&path)
        .execute_batch("DROP TABLE imports; PRAGMA user_version = 1;")
        .expect("one step behind");
    behind_a_hot_journal(&path, newer);
    let (store, notice) = Database::open(&path, &key(17)).expect("part way opens");
    assert!(notice.journal_repaired);
    assert_eq!(store.archive().expect("archive").routines.len(), 1);
    drop(store);

    // Complete, with an uncommitted header that looks like another set's.
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    behind_a_hot_journal(&path, "application_id=7");
    let (store, notice) = Database::open(&path, &key(17)).expect("complete opens");
    assert!(notice.journal_repaired);
    assert_eq!(store.archive().expect("archive").routines.len(), 1);
}

/// A standing's name, how to make it, and the refusal it gets.
type Standing = (&'static str, fn(&Path), LibraryRefusal);

#[test]
fn libraries_rook_refuses_after_a_rollback_keep_their_last_commit() {
    let mark = rook_mark();
    let looks_complete = format!("application_id={mark},user_version=2");
    let cases: [Standing; 3] = [
        (
            "newer",
            |path| {
                raw(path)
                    .pragma_update(None, "user_version", 1_000)
                    .expect("newer");
            },
            LibraryRefusal::NewerBuild,
        ),
        (
            "another set's",
            |path| {
                raw(path)
                    .pragma_update(None, "application_id", 7)
                    .expect("another set");
            },
            LibraryRefusal::NotRook,
        ),
        (
            "never migrated",
            |path| {
                let folder = path.parent().expect("folder");
                for name in ["rook.sqlite", "rook.sqlite.kchk"] {
                    fs::rename(folder.join(name), folder.join(format!("{name}.made")))
                        .expect("set aside");
                }
                raw(path).execute_batch("VACUUM;").expect("empty library");
                // A key check depends only on the key and the app, so the made library's matches.
                fs::rename(
                    folder.join("rook.sqlite.kchk.made"),
                    folder.join("rook.sqlite.kchk"),
                )
                .expect("key check");
                fs::remove_file(folder.join("rook.sqlite.made")).expect("remove");
            },
            LibraryRefusal::Unfinished,
        ),
    ];
    for (standing, make, expected) in cases {
        let directory = TempDir::new().expect("fixture");
        let path = library(&directory);
        make(&path);
        assert!(key_check_matches(&path, 17), "{standing}");
        let committed = contents(&path);
        let mut others = snapshot(directory.path());
        others.remove("rook.sqlite");
        behind_a_hot_journal(&path, &looks_complete);
        assert_eq!(
            refusal(Database::open(&path, &key(17))),
            expected,
            "{standing}"
        );
        // Only the rollback changed the library: it holds its last commit again, and every other
        // file is as it was. SQLCipher encrypts each page it writes afresh, so the restored page's
        // bytes differ while what it holds doesn't.
        assert_eq!(contents(&path), committed, "{standing}");
        let mut files = snapshot(directory.path());
        files.remove("rook.sqlite");
        assert_eq!(files, others, "{standing}");
    }
}

// Spec 013 US4: the library's lease between processes (vault format L32–L36).

/// A child that holds the library in `dir` the way `role` says: `open` through rook, or
/// `exclusive` or `shared` through the lease alone.
#[test]
fn child_holding_a_library() {
    let Some((role, dir)) = kafkade_testkit::child::role() else {
        return;
    };
    let path = dir.join("rook.sqlite");
    let _held: Box<dyn std::any::Any> = match role.as_str() {
        "open" => Box::new(Database::open(&path, &key(17)).expect("open")),
        "exclusive" => Box::new(rook_db::LibraryLease::exclusive(&path).expect("exclusive")),
        "shared" => Box::new(
            kafkade_store::Lease::shared(&path, std::time::Duration::from_secs(3)).expect("shared"),
        ),
        other => panic!("unknown role {other}"),
    };
    kafkade_testkit::child::ready();
    kafkade_testkit::child::wait_until_done();
}

fn hold(path: &Path, role: &str) -> kafkade_testkit::child::Child {
    kafkade_testkit::child::Child::start(
        "child_holding_a_library",
        role,
        path.parent().expect("folder"),
    )
}

/// Asserts `attempt` waits about the lease's three seconds, then reports busy.
fn assert_busy_after_the_wait<T>(attempt: impl FnOnce() -> Result<T, rook_db::DataError>) {
    let started = std::time::Instant::now();
    let result = attempt();
    let waited = started.elapsed();
    assert!(
        matches!(
            result,
            Err(rook_db::DataError::Library(LibraryRefusal::Busy))
        ),
        "{:?}",
        result.err()
    );
    assert!(
        waited >= std::time::Duration::from_millis(2_500)
            && waited < std::time::Duration::from_secs(10),
        "{waited:?}"
    );
}

#[test]
fn a_library_another_process_holds_is_busy_after_the_wait() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    let held = hold(&path, "open");
    let before = snapshot(directory.path());
    assert_busy_after_the_wait(|| Database::open(&path, &key(17)));
    assert_busy_after_the_wait(|| Database::resume(&path, &key(17)));
    assert_busy_after_the_wait(|| Database::create(&path, &key(17)));
    assert_busy_after_the_wait(|| rook_db::LibraryLease::exclusive(&path).map_err(Into::into));
    assert_eq!(
        snapshot(directory.path()),
        before,
        "waiting changed nothing"
    );
    drop(held);
    // An exclusive holder in another process keeps rook out the same way.
    let held = hold(&path, "exclusive");
    assert_busy_after_the_wait(|| Database::open(&path, &key(17)));
    drop(held);
    drop(Database::open(&path, &key(17)).expect("free again"));
}

#[test]
fn open_libraries_share_the_lease_and_a_killed_holder_frees_it() {
    let directory = TempDir::new().expect("fixture");
    let path = library(&directory);
    // Another shared holder, such as a reader, holds it while rook has it open (L33): the second
    // child got ready while the first held it. Opening itself takes the lease exclusively, so a
    // second process can't open the library until the first closes it.
    let first = hold(&path, "open");
    let second = hold(&path, "shared");
    drop(second);
    // A holder that ends any way, killed here, releases its lease (L34).
    first.kill();
    let held = hold(&path, "exclusive");
    held.kill();
    drop(Database::open(&path, &key(17)).expect("opens once the holder is gone"));
}

#[test]
fn a_lease_on_a_missing_folder_is_not_found_and_creates_nothing() {
    let directory = TempDir::new().expect("fixture");
    let missing = directory.path().join("missing");
    let result = rook_db::LibraryLease::exclusive(&missing.join("rook.sqlite"));
    assert_eq!(result.err(), Some(LibraryRefusal::NotFound));
    assert!(!missing.exists());
}

// Spec 016: removing an obsolete library through kafkade-store (research R5, R6).

/// A closed library in its own folder, with a creation leftover beside it.
fn closed_library(dir: &TempDir) -> std::path::PathBuf {
    let folder = dir.path().join("library");
    fs::create_dir(&folder).expect("library folder");
    let path = folder.join("rook.sqlite");
    Database::create(&path, &key(17))
        .expect("library created")
        .close()
        .map_err(|(_, error)| error)
        .expect("library closed");
    fs::write(
        folder.join("rook.sqlite.creating-0123456789abcdef"),
        b"synthetic",
    )
    .expect("leftover");
    path
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .expect("folder listed")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn removing_a_closed_library_removes_every_store_name_and_its_folder() {
    let dir = TempDir::new().expect("temp dir");
    let path = closed_library(&dir);
    let removed = LibraryLease::exclusive(&path)
        .expect("lease")
        .remove()
        .expect("removed");
    assert_eq!(
        removed,
        LibraryRemoval {
            library: true,
            folder_removed: true
        }
    );
    assert!(!dir.path().join("library").exists());
}

#[test]
fn removing_keeps_other_names_and_their_folder() {
    let dir = TempDir::new().expect("temp dir");
    let path = closed_library(&dir);
    let folder = path.parent().expect("folder").to_path_buf();
    fs::write(folder.join("notes.txt"), b"synthetic").expect("other file");
    fs::write(folder.join("rook.sqlite.creating-a1b2"), b"synthetic").expect("look-alike");
    let removed = LibraryLease::exclusive(&path)
        .expect("lease")
        .remove()
        .expect("removed");
    assert_eq!(
        removed,
        LibraryRemoval {
            library: true,
            folder_removed: false
        }
    );
    assert_eq!(names(&folder), ["notes.txt", "rook.sqlite.creating-a1b2"]);
}

#[test]
fn every_state_a_stopped_removal_leaves_never_opens_and_removing_again_finishes() {
    // kafkade-store's order: the database, its log, the log's index, its journal, the key check, the leftovers.
    let order = [
        "rook.sqlite",
        "rook.sqlite-wal",
        "rook.sqlite-shm",
        "rook.sqlite-journal",
        "rook.sqlite.kchk",
        "rook.sqlite.creating-0123456789abcdef",
    ];
    for stop in 1..=order.len() {
        let dir = TempDir::new().expect("temp dir");
        let path = closed_library(&dir);
        let folder = path.parent().expect("folder").to_path_buf();
        for name in &order[..stop] {
            let _ = fs::remove_file(folder.join(name));
        }
        assert!(
            Database::open(&path, &key(17)).is_err(),
            "stopped after {}: nothing opens",
            order[stop - 1]
        );
        assert!(folder.exists(), "the open refusal changed nothing");
        let removed = LibraryLease::exclusive(&path)
            .expect("lease")
            .remove()
            .expect("removed");
        assert!(
            removed.folder_removed,
            "stopped after {}: removing again finishes",
            order[stop - 1]
        );
        assert!(!folder.exists());
    }
}

#[test]
fn a_folder_in_place_of_the_key_check_stops_the_removal_and_is_kept() {
    let dir = TempDir::new().expect("temp dir");
    let path = closed_library(&dir);
    let folder = path.parent().expect("folder").to_path_buf();
    fs::remove_file(folder.join("rook.sqlite.kchk")).expect("key check removed");
    fs::create_dir(folder.join("rook.sqlite.kchk")).expect("folder in its place");
    fs::write(folder.join("rook.sqlite.kchk").join("kept"), b"synthetic").expect("kept file");
    let error = LibraryLease::exclusive(&path)
        .expect("lease")
        .remove()
        .expect_err("stopped");
    let message = error.to_string();
    assert!(message.contains("key check"), "{message}");
    assert!(
        !message.contains(&dir.path().to_string_lossy().into_owned()),
        "no path: {message}"
    );
    assert!(folder.join("rook.sqlite.kchk").join("kept").exists());
}
