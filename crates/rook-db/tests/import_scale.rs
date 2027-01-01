//! SC-002 (specs/012-strong-csv-import, specs/014-hevy-csv-import): a Strong or Hevy file of
//! 1,000 workouts and 30,000 sets previews in under 5 s and imports in under 10 s. Run in a
//! release build:
//! `cargo test --locked --release -p rook-db import_scale -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use rook_core::export::{CsvUnit, ZoneSpan};
use rook_core::import::ImportChoices;
use rook_db::{Database, DatabaseKey};
use tempfile::TempDir;

const EXERCISES: [&str; 5] = [
    "Squat (Barbell)",
    "Bench Press (Barbell)",
    "Synthetic Deadlift",
    "Synthetic Row",
    "Synthetic Press",
];

#[test]
#[ignore = "timing check for a release build"]
fn import_scale() {
    let mut csv = String::from(
        "Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE\n",
    );
    for day in 0..1_000_u32 {
        // Synthetic dates from 2022-01-01, on the first 28 days of each month.
        let (year, day_of_year) = (2022 + day / 336, day % 336);
        let date = format!(
            "{year}-{:02}-{:02} 07:30:00",
            day_of_year / 28 + 1,
            day_of_year % 28 + 1
        );
        for exercise in EXERCISES {
            for set in 1..=6 {
                csv.push_str(&format!(
                    "{date},Synthetic session,1h 5m,{exercise},{set},{}.5,{},0,0,,\"Synthetic, with a comma\",8\n",
                    60 + day % 40,
                    4 + set
                ));
            }
        }
    }
    let choices = ImportChoices {
        unit: Some(CsvUnit::Pounds),
        targets: Vec::new(),
    };
    time_import("import_scale", &csv, &choices);
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[test]
#[ignore = "timing check for a release build"]
fn import_scale_hevy() {
    let mut csv = String::from(
        "title,start_time,end_time,description,exercise_title,superset_id,exercise_notes,set_index,set_type,weight_kg,reps,distance_km,duration_seconds,rpe\n",
    );
    for day in 0..1_000_u32 {
        let (year, day_of_year) = (2022 + day / 336, day % 336);
        let date = format!(
            "{} {} {year}",
            day_of_year % 28 + 1,
            MONTHS[(day_of_year / 28) as usize]
        );
        for exercise in EXERCISES {
            for set in 0..6 {
                csv.push_str(&format!(
                    "Synthetic session,\"{date}, 07:30\",\"{date}, 08:35\",\"Synthetic, with a comma\",{exercise},,,{set},normal,{}.5,{},,,8\n",
                    60 + day % 40,
                    5 + set
                ));
            }
        }
    }
    time_import("import_scale_hevy", &csv, &ImportChoices::default());
}

fn time_import(name: &str, csv: &str, choices: &ImportChoices) {
    let directory = TempDir::new().expect("directory");
    let mut database = Database::create(
        &directory.path().join("rook.sqlite"),
        &DatabaseKey::from_bytes(&[43; 32]),
    )
    .expect("library");
    let zone = [ZoneSpan {
        from_ms: 0,
        offset_seconds: 3_600,
    }];
    let choices = choices.clone();

    let begun = Instant::now();
    let preview = database
        .preview_import(csv.as_bytes(), &choices, &zone)
        .expect("preview");
    let preview_time = begun.elapsed();
    assert_eq!((preview.new_workouts, preview.new_sets), (1_000, 30_000));

    let begun = Instant::now();
    let summary = database
        .import_workouts(csv.as_bytes(), &choices, &zone, &preview.fingerprint)
        .expect("import");
    let import_time = begun.elapsed();
    assert_eq!(summary.sets, 30_000);

    println!(
        "{name}: preview {preview_time:?}, import {import_time:?} ({} KiB file)",
        csv.len() / 1_024
    );
    assert!(
        preview_time < Duration::from_secs(5),
        "preview took {preview_time:?}"
    );
    assert!(
        import_time < Duration::from_secs(10),
        "import took {import_time:?}"
    );
}
