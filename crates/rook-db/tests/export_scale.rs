//! SC-003 (specs/011-open-data-export): each unencrypted export of 1,000 workouts and
//! 30,000 sets finishes in under 5 s. Run in a release build:
//! `cargo test --locked --release -p rook-db export_scale -- --ignored --nocapture`.

use std::io::Write;
use std::time::{Duration, Instant};

use age::secrecy::SecretString;
use rook_core::export::{CsvUnit, ZoneSpan};
use rook_core::{MeasureType, SetKind, WeightUnit, Workout, WorkoutExercise, WorkoutSet, new_id};
use rook_db::{Database, DatabaseKey};
use tempfile::TempDir;

const EXERCISES: [(&str, &str); 5] = [
    ("rook:barbell-back-squat", "Barbell back squat"),
    ("rook:barbell-bench-press", "Barbell bench press"),
    ("rook:deadlift", "Deadlift"),
    ("rook:romanian-deadlift", "Romanian deadlift"),
    ("rook:barbell-row", "Barbell row"),
];
const LIMIT: Duration = Duration::from_secs(5);

#[test]
#[ignore = "timing check for a release build"]
fn export_scale() {
    let directory = TempDir::new().expect("directory");
    let key = DatabaseKey::from_bytes(&[41; 32]);
    let mut archive = Database::create(&directory.path().join("seed.sqlite"), &key)
        .expect("seed")
        .archive()
        .expect("archive");
    const DAY: i64 = 86_400_000;
    let start = 1_767_225_600_000; // 2026-01-01T00:00:00Z
    for day in 0..1_000_i64 {
        let mut workout = Workout::empty("Synthetic session", start - day * DAY).expect("workout");
        workout.finished_ms = Some(workout.started_ms + 3_600_000);
        workout.note = Some("Synthetic, with a comma".into());
        workout.exercises = EXERCISES
            .iter()
            .map(|&(id, name)| WorkoutExercise {
                id: new_id(),
                template_id: new_id(),
                exercise_id: id.into(),
                name: name.into(),
                rest_seconds: 90,
                sets: (0..6)
                    .map(|index| WorkoutSet {
                        completed: true,
                        weight_unit: Some(WeightUnit::Kg),
                        ..WorkoutSet::new(60.0 + (day % 40) as f64, 5 + index, SetKind::Working)
                    })
                    .collect(),
                note: None,
                measure: MeasureType::WeightReps,
            })
            .collect();
        archive.workouts.push(workout);
    }
    archive.validate().expect("valid synthetic archive");

    let phrase = "synthetic export scale";
    let encryptor = age::Encryptor::with_user_passphrase(SecretString::from(phrase.to_owned()));
    let mut backup = Vec::new();
    let mut writer = encryptor.wrap_output(&mut backup).expect("age writer");
    writer
        .write_all(&serde_json::to_vec(&archive).expect("serialize"))
        .expect("encrypt");
    writer.finish().expect("finish");
    let database = Database::create_restored(
        &directory.path().join("rook.sqlite"),
        &key,
        backup,
        phrase.into(),
    )
    .expect("restored library");

    let zone = [ZoneSpan {
        from_ms: 0,
        offset_seconds: 3_600,
    }];
    let begun = Instant::now();
    let csv = database
        .export_strong_csv(CsvUnit::Pounds, &zone)
        .expect("csv");
    let csv_time = begun.elapsed();
    assert_eq!(csv.lines().count(), 1 + 30_000);

    let begun = Instant::now();
    let json = database.export_archive_json().expect("json");
    let json_time = begun.elapsed();
    assert!(!json.is_empty());

    println!(
        "export_scale: CSV {csv_time:?} ({} KiB), JSON {json_time:?} ({} KiB)",
        csv.len() / 1_024,
        json.len() / 1_024
    );
    assert!(csv_time < LIMIT, "CSV took {csv_time:?}");
    assert!(json_time < LIMIT, "JSON took {json_time:?}");
}
