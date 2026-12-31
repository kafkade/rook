//! Unencrypted exports (specs/011-open-data-export): a Strong-compatible CSV of
//! completed sets. Formats follow `research.md` R1–R5 in that spec and are
//! documented for readers in `docs/csv-export.md`. The JSON export is the
//! archive itself, serialized by the store.

use thiserror::Error;

use crate::{
    Archive, DistanceUnit, Effort, SetKind, WeightUnit, Workout, display_distance, display_load,
    round_display,
};

/// Strong's header, byte for byte (FR-007).
pub const STRONG_HEADER: &str = "Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE";
pub const MAX_ZONE_SPANS: usize = 1_000;
pub const MAX_OFFSET_SECONDS: i32 = 14 * 3_600;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ExportError {
    #[error("No completed workouts to export.")]
    NothingToExport,
    #[error("{0}")]
    InvalidZone(&'static str),
}

/// The CSV's units, chosen on the export screen (D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvUnit {
    Kilograms,
    Pounds,
}

impl CsvUnit {
    fn weight(self) -> WeightUnit {
        match self {
            Self::Kilograms => WeightUnit::Kg,
            Self::Pounds => WeightUnit::Lb,
        }
    }

    fn distance(self) -> DistanceUnit {
        match self {
            Self::Kilograms => DistanceUnit::Km,
            Self::Pounds => DistanceUnit::Mi,
        }
    }
}

/// One span of the device's time zone: from `from_ms` on, local time is UTC
/// plus `offset_seconds` (R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneSpan {
    pub from_ms: i64,
    pub offset_seconds: i32,
}

pub fn validate_zone(spans: &[ZoneSpan]) -> Result<(), ExportError> {
    if spans.is_empty() || spans.len() > MAX_ZONE_SPANS {
        return Err(ExportError::InvalidZone(
            "The time zone needs between 1 and 1,000 spans.",
        ));
    }
    if spans
        .windows(2)
        .any(|pair| pair[0].from_ms >= pair[1].from_ms)
    {
        return Err(ExportError::InvalidZone(
            "Time zone spans must be in increasing order.",
        ));
    }
    if spans
        .iter()
        .any(|span| span.offset_seconds.abs() > MAX_OFFSET_SECONDS)
    {
        return Err(ExportError::InvalidZone(
            "A time zone offset is outside ±14 hours.",
        ));
    }
    Ok(())
}

/// The offset in force at `instant_ms`; an instant before the first span uses
/// the first span's offset. `spans` must have passed `validate_zone`.
pub fn offset_at(spans: &[ZoneSpan], instant_ms: i64) -> i32 {
    let index = spans.partition_point(|span| span.from_ms <= instant_ms);
    spans[index.saturating_sub(1)].offset_seconds
}

/// The instant, in milliseconds, whose local time is `local_seconds` (seconds since
/// 1970-01-01T00:00 on the local clock), for imports (spec 012, research R4). A local time that
/// occurs twice takes the earlier instant; one skipped by a change uses the offset in force
/// before it. `spans` must have passed `validate_zone`.
pub fn instant_for_local(local_seconds: i64, spans: &[ZoneSpan]) -> i64 {
    let mut earliest: Option<i64> = None;
    for span in spans {
        let instant = (local_seconds - i64::from(span.offset_seconds)) * 1_000;
        if offset_at(spans, instant) == span.offset_seconds {
            earliest = Some(earliest.map_or(instant, |found| found.min(instant)));
        }
    }
    if let Some(instant) = earliest {
        return instant;
    }
    for pair in spans.windows(2) {
        let (before, after) = (
            i64::from(pair[0].offset_seconds),
            i64::from(pair[1].offset_seconds),
        );
        let change = pair[1].from_ms.div_euclid(1_000);
        if after > before && (change + before..change + after).contains(&local_seconds) {
            return (local_seconds - before) * 1_000;
        }
    }
    (local_seconds - i64::from(spans[0].offset_seconds)) * 1_000
}

/// Every completed set of every finished workout as Strong-compatible CSV.
pub fn strong_csv(
    archive: &Archive,
    unit: CsvUnit,
    zone: &[ZoneSpan],
) -> Result<String, ExportError> {
    validate_zone(zone)?;
    let mut workouts: Vec<&Workout> = archive
        .workouts
        .iter()
        .filter(|workout| workout.finished_ms.is_some())
        .collect();
    workouts.sort_by(|left, right| (left.started_ms, &left.id).cmp(&(right.started_ms, &right.id)));
    let mut csv = String::from(STRONG_HEADER);
    csv.push('\n');
    let mut rows = 0usize;
    for workout in workouts {
        let date = local_date_time(workout.started_ms, offset_at(zone, workout.started_ms));
        let name = text(&workout.routine_name);
        let duration = duration_text(workout.active_ms(workout.started_ms));
        let workout_note = text(workout.note.as_deref().unwrap_or(""));
        for exercise in &workout.exercises {
            let measure = exercise.measure;
            let exercise_name = text(&exercise.name);
            let mut working = 0u32;
            let mut first = true;
            for set in exercise.sets.iter().filter(|set| set.completed) {
                let order = match set.kind {
                    SetKind::Working => {
                        working += 1;
                        working.to_string()
                    }
                    SetKind::Warmup => "W".into(),
                    SetKind::Drop => "D".into(),
                    SetKind::Failure => "F".into(),
                };
                let weight = if measure.uses_load() {
                    decimal(display_load(set.weight_kg, unit.weight()))
                } else {
                    "0".into()
                };
                let reps = if measure.uses_reps() { set.reps } else { 0 };
                let distance = match set.distance_m {
                    Some(metres) if measure.uses_distance() => {
                        decimal(display_distance(metres, unit.distance()))
                    }
                    _ => "0".into(),
                };
                let seconds = if measure.uses_seconds() {
                    set.seconds.unwrap_or(0)
                } else {
                    0
                };
                let exercise_note = if first {
                    exercise.note.as_deref()
                } else {
                    None
                };
                first = false;
                let note = text(&notes(exercise_note, set.note.as_deref()));
                let (reps, seconds) = (reps.to_string(), seconds.to_string());
                let rpe = match set.effort {
                    Some(Effort::Rpe(value)) => trimmed(value),
                    _ => String::new(),
                };
                let fields = [
                    date.as_str(),
                    name.as_str(),
                    duration.as_str(),
                    exercise_name.as_str(),
                    order.as_str(),
                    weight.as_str(),
                    reps.as_str(),
                    distance.as_str(),
                    seconds.as_str(),
                    note.as_str(),
                    workout_note.as_str(),
                    rpe.as_str(),
                ];
                csv.push_str(&fields.join(","));
                csv.push('\n');
                rows += 1;
            }
        }
    }
    if rows == 0 {
        return Err(ExportError::NothingToExport);
    }
    Ok(csv)
}

/// The exercise note on the exercise's first row, joined to the set's own note (R3).
fn notes(exercise: Option<&str>, set: Option<&str>) -> String {
    [exercise, set]
        .into_iter()
        .flatten()
        .filter(|note| !note.is_empty())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// A text column: formula characters get a leading `'` (R4), then RFC 4180 quoting.
fn text(value: &str) -> String {
    let guarded = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    if guarded.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// A displayed number with at least one decimal, as Strong writes loads: `40.0`, `102.06`.
fn decimal(value: f64) -> String {
    let text = trimmed(value);
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

/// A displayed number without trailing zeros: `8`, `8.5`, `102.06`.
fn trimmed(value: f64) -> String {
    let text = format!("{:.2}", round_display(value));
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// `YYYY-MM-DD HH:MM:SS` for a UTC instant shifted by `offset_seconds`.
fn local_date_time(instant_ms: i64, offset_seconds: i32) -> String {
    let seconds = instant_ms.div_euclid(1_000) + i64::from(offset_seconds);
    let (days, of_day) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        of_day / 3_600,
        of_day % 3_600 / 60,
        of_day % 60
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Strong's elapsed-time tokens: `45m`, `1h 5m`, `2h`; nearest minute, at least `1m`.
fn duration_text(active_ms: i64) -> String {
    let minutes = ((active_ms + 30_000) / 60_000).max(1);
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        ARCHIVE_VERSION, MeasureType, Pause, RoutineLayout, Settings, WorkoutExercise, WorkoutSet,
    };

    /// 2026-01-01T00:00:00Z.
    const START: i64 = 1_767_225_600_000;
    const UTC: [ZoneSpan; 1] = [ZoneSpan {
        from_ms: 0,
        offset_seconds: 0,
    }];

    fn set(weight_kg: f64, reps: u32, kind: SetKind) -> WorkoutSet {
        let mut set = WorkoutSet::new(weight_kg, reps, kind);
        set.completed = true;
        set
    }

    fn row(name: &str, measure: MeasureType, sets: Vec<WorkoutSet>) -> WorkoutExercise {
        WorkoutExercise {
            id: crate::new_id(),
            template_id: crate::new_id(),
            exercise_id: crate::new_id(),
            name: name.into(),
            rest_seconds: 90,
            sets,
            note: None,
            measure,
        }
    }

    fn workout(name: &str, start: i64, rows: Vec<WorkoutExercise>) -> Workout {
        let mut workout = Workout::empty(name, start).expect("workout");
        workout.exercises = rows;
        workout.finished_ms = Some(start + 65 * 60_000);
        workout
    }

    fn archive(workouts: Vec<Workout>) -> Archive {
        Archive {
            imports: Vec::new(),
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: Vec::new(),
            routines: Vec::new(),
            workouts,
            layout: RoutineLayout::default(),
        }
    }

    /// Every measure, set kind, entered unit, note and effort scale, pauses,
    /// an edited workout, an incomplete set, and an active workout (T009).
    pub(crate) fn every_measure() -> Archive {
        let mut warmup = set(60.0, 5, SetKind::Warmup);
        warmup.generated = true;
        let mut top = set(100.0, 5, SetKind::Working);
        top.effort = Some(Effort::Rpe(8.5));
        top.note = Some("felt fast".into());
        let mut pounds = set(225.0 * crate::KG_PER_POUND, 5, SetKind::Working);
        pounds.weight_unit = Some(WeightUnit::Lb);
        pounds.effort = Some(Effort::Rir(2));
        let drop = set(80.0, 8, SetKind::Drop);
        let failure = set(70.0, 6, SetKind::Failure);
        let mut skipped = set(100.0, 5, SetKind::Working);
        skipped.completed = false;
        let mut squat = row(
            "Squat (Barbell)",
            MeasureType::WeightReps,
            vec![warmup, top, pounds, drop, failure, skipped],
        );
        squat.note = Some("belt on".into());

        let assisted = row(
            "Pull-up, assisted",
            MeasureType::BodyweightReps,
            vec![set(-20.0, 8, SetKind::Working)],
        );
        let added = row(
            "Dip",
            MeasureType::BodyweightReps,
            vec![set(10.0, 10, SetKind::Working)],
        );
        let reps = row(
            "Sit-up",
            MeasureType::Reps,
            vec![set(0.0, 20, SetKind::Working)],
        );
        let mut hold = set(0.0, 0, SetKind::Working);
        hold.seconds = Some(90);
        let plank = row("Plank", MeasureType::Duration, vec![hold]);
        let mut carry_set = set(32.0, 0, SetKind::Working);
        carry_set.distance_m = Some(40.0);
        carry_set.distance_unit = Some(DistanceUnit::M);
        let carry = row("Farmer's carry", MeasureType::Distance, vec![carry_set]);
        let mut row_set = set(0.0, 0, SetKind::Working);
        row_set.distance_m = Some(2_000.0);
        row_set.seconds = Some(480);
        let rowing = row("=Row", MeasureType::DistanceDuration, vec![row_set]);

        let mut first = workout(
            "Push, \"heavy\"",
            START,
            vec![squat, assisted, added, reps, plank, carry, rowing],
        );
        first.note = Some("Line one\nline two".into());
        first.pauses = vec![Pause {
            start_ms: START + 10 * 60_000,
            end_ms: Some(START + 15 * 60_000),
        }];
        let mut edited = workout(
            "Pull",
            START + 86_400_000,
            vec![row(
                "Row (Cable)",
                MeasureType::WeightReps,
                vec![set(50.0, 12, SetKind::Working)],
            )],
        );
        edited.edited_ms = Some(START + 2 * 86_400_000);
        let mut active = workout(
            "Legs",
            START + 3 * 86_400_000,
            vec![row(
                "Lunge",
                MeasureType::WeightReps,
                vec![set(20.0, 10, SetKind::Working)],
            )],
        );
        active.finished_ms = None;
        archive(vec![edited, active, first])
    }

    fn lines(csv: &str) -> Vec<&str> {
        csv.lines().collect()
    }

    #[test]
    fn zone_rules() {
        let span = |from_ms, offset_seconds| ZoneSpan {
            from_ms,
            offset_seconds,
        };
        assert!(validate_zone(&[]).is_err());
        assert!(validate_zone(&[span(0, 0); 2]).is_err(), "not increasing");
        assert!(validate_zone(&[span(1, 0), span(0, 0)]).is_err());
        assert!(validate_zone(&[span(0, 14 * 3_600 + 1)]).is_err());
        assert!(validate_zone(&[span(0, -14 * 3_600)]).is_ok());
        let many: Vec<_> = (0..=MAX_ZONE_SPANS as i64).map(|i| span(i, 0)).collect();
        assert!(validate_zone(&many).is_err());
        assert!(validate_zone(&many[..MAX_ZONE_SPANS]).is_ok());
    }

    #[test]
    fn offset_follows_daylight_saving_changes() {
        // Europe/Berlin around 2026-03-29T01:00:00Z, when +1 h becomes +2 h.
        let change = 1_774_746_000_000;
        let zone = [
            ZoneSpan {
                from_ms: 946_684_800_000,
                offset_seconds: 3_600,
            },
            ZoneSpan {
                from_ms: change,
                offset_seconds: 7_200,
            },
        ];
        assert_eq!(offset_at(&zone, change - 1), 3_600);
        assert_eq!(offset_at(&zone, change), 7_200);
        assert_eq!(offset_at(&zone, 0), 3_600, "before the first span");
    }

    #[test]
    fn header_and_rows_follow_strong() {
        let csv = strong_csv(&every_measure(), CsvUnit::Kilograms, &UTC).expect("csv");
        let rows = lines(&csv);
        assert_eq!(rows[0], STRONG_HEADER);
        assert!(!csv.starts_with('\u{feff}'));
        // 5 completed squat sets, 6 other first-workout sets, 1 edited-workout set;
        // the workout note's line break doesn't add a record.
        assert_eq!(csv.matches("\n2026-").count(), 12);
        assert_eq!(
            csv.matches("Squat (Barbell),").count(),
            5,
            "incomplete sets are left out"
        );
        assert!(!csv.contains("Lunge"), "active workouts are left out");
        assert!(csv.ends_with('\n'));
    }

    #[test]
    fn values_match_the_history_screens() {
        let kg = strong_csv(&every_measure(), CsvUnit::Kilograms, &UTC).expect("csv");
        let lb = strong_csv(&every_measure(), CsvUnit::Pounds, &UTC).expect("csv");
        let first = "2026-01-01 00:00:00,\"Push, \"\"heavy\"\"\",1h,";
        assert!(kg.contains(&format!("{first}Squat (Barbell),W,60.0,5,0,0,belt on,")));
        assert!(kg.contains(&format!("{first}Squat (Barbell),1,100.0,5,0,0,felt fast,")));
        assert!(kg.contains(",8.5\n"));
        assert!(
            kg.contains("Squat (Barbell),2,102.06,5,0,0,,"),
            "RIR is left out"
        );
        assert!(lb.contains("Squat (Barbell),2,225.0,5,0,0,,"));
        assert!(kg.contains("Squat (Barbell),D,80.0,8,0,0,,"));
        assert!(kg.contains("Squat (Barbell),F,70.0,6,0,0,,"));
        assert!(!kg.contains(",Pull-up, assisted,"), "a comma is quoted");
        assert!(kg.contains("\"Pull-up, assisted\",1,-20.0,8,0,0,,"));
        assert!(kg.contains("Dip,1,10.0,10,0,0,,"));
        assert!(kg.contains("Sit-up,1,0,20,0,0,,"));
        assert!(kg.contains("Plank,1,0.0,0,0,90,,"));
        let carry_km = display_distance(40.0, DistanceUnit::Km);
        assert!(kg.contains(&format!("Farmer's carry,1,32.0,0,{carry_km:.2},0,,")));
        let carry_lb = display_load(32.0, WeightUnit::Lb);
        assert!(lb.contains(&format!("Farmer's carry,1,{carry_lb},0,0.02,0,,")));
        assert!(kg.contains("'=Row,1,0,0,2.0,480,,"));
        assert!(lb.contains("'=Row,1,0,0,1.24,480,,"));
        assert!(kg.contains("2026-01-02 00:00:00,Pull,1h 5m,Row (Cable),1,50.0,12,0,0,,,\n"));
    }

    #[test]
    fn workout_notes_repeat_and_quote_line_breaks() {
        let csv = strong_csv(&every_measure(), CsvUnit::Kilograms, &UTC).expect("csv");
        assert_eq!(csv.matches("\"Line one\nline two\"").count(), 11);
    }

    #[test]
    fn formula_prefix_only_on_text() {
        let mut library = every_measure();
        library.workouts[2].note = Some("@sum".into());
        library.workouts[2].exercises[0].note = Some("+1 rep".into());
        library.workouts[2].exercises[0].sets[0].note = Some("-ish".into());
        let csv = strong_csv(&library, CsvUnit::Kilograms, &UTC).expect("csv");
        assert!(csv.contains(",W,60.0,5,0,0,'+1 rep | -ish,'@sum,\n"));
        assert!(csv.contains(",1,100.0,5,0,0,felt fast,'@sum,8.5\n"));
        assert!(csv.contains(",-20.0,"), "numbers are never prefixed");
        assert!(!csv.contains("'-20.0"));
    }

    #[test]
    fn dates_use_the_zone_and_durations_exclude_pauses() {
        let zone = [ZoneSpan {
            from_ms: 0,
            offset_seconds: -5 * 3_600,
        }];
        let csv = strong_csv(&every_measure(), CsvUnit::Kilograms, &zone).expect("csv");
        // 65 minutes with 5 paused.
        assert!(csv.contains("2025-12-31 19:00:00,\"Push, \"\"heavy\"\"\",1h,"));
        assert!(csv.contains("2026-01-01 19:00:00,Pull,1h 5m,"));
        assert_eq!(duration_text(29_999), "1m");
        assert_eq!(duration_text(45 * 60_000), "45m");
        assert_eq!(duration_text(120 * 60_000), "2h");
        assert_eq!(duration_text(158 * 60_000 + 29_000), "2h 38m");
    }

    #[test]
    fn rows_run_in_start_order() {
        let csv = strong_csv(&every_measure(), CsvUnit::Kilograms, &UTC).expect("csv");
        let push = csv.find("2026-01-01").expect("first");
        let pull = csv.find("2026-01-02").expect("second");
        assert!(push < pull);
    }

    #[test]
    fn nothing_to_export_without_a_completed_set() {
        let mut library = every_measure();
        library
            .workouts
            .retain(|workout| workout.finished_ms.is_none());
        assert_eq!(
            strong_csv(&library, CsvUnit::Kilograms, &UTC),
            Err(ExportError::NothingToExport)
        );
        assert!(strong_csv(&every_measure(), CsvUnit::Kilograms, &[]).is_err());
    }

    /// Every key a fully populated archive writes (R9).
    fn archive_keys() -> std::collections::BTreeSet<String> {
        use crate::{
            BarChoice, EffortScale, Equipment, Exercise, ExercisePlan, Muscle, Routine,
            RoutineFolder, WarmupStep,
        };
        let mut library = every_measure();
        let settings = &mut library.settings;
        settings.effort_scale = EffortScale::Rir;
        settings.auto_start_rest = false;
        settings.rest_live_activity = false;
        settings.lock_screen_detail = true;
        settings.rest_defaults.insert("rook:plank".into(), 60);
        settings.plates.bar_choices.insert(
            "rook:barbell-back-squat".into(),
            BarChoice {
                kg: Some("bar".into()),
                lb: Some("bar".into()),
            },
        );
        settings.warmups.steps = vec![WarmupStep {
            percent: Some(50),
            reps: 5,
        }];
        let batch = crate::new_id();
        library.imports.push(crate::ImportBatch {
            id: batch.clone(),
            source: crate::ImportSource::Strong,
            imported_ms: START,
            workouts: vec![crate::ImportedWorkout {
                key: "synthetic".into(),
                digest: "0".repeat(64),
            }],
        });
        library.workouts[0].import_batch = Some(batch.clone());
        library.exercises.push(Exercise {
            import_batch: Some(batch),
            id: crate::new_id(),
            name: "Synthetic".into(),
            measure: MeasureType::Distance,
            equipment: Some(Equipment::Band),
            primary_muscles: vec![Muscle::Quads],
            secondary_muscles: vec![Muscle::Calves],
            archived: false,
        });
        library.routines.push(Routine {
            id: crate::new_id(),
            name: "Synthetic".into(),
            exercises: vec![ExercisePlan {
                id: crate::new_id(),
                exercise_id: "rook:plank".into(),
                sets: 1,
                reps: 0,
                weight_kg: 0.0,
                rest_seconds: 60,
                measure: MeasureType::DistanceDuration,
                target_seconds: Some(60),
                target_distance_m: Some(400.0),
                distance_unit: Some(DistanceUnit::M),
            }],
        });
        library.layout.folders.push(RoutineFolder {
            id: crate::new_id(),
            name: "Synthetic".into(),
            routines: vec![library.routines[0].id.clone()],
        });
        library.layout.unfiled.push(crate::new_id());
        let active = &mut library.workouts[1];
        active.routine_id = Some(crate::new_id());
        active.rest_end_ms = Some(START);
        active.rest_start_ms = Some(START);
        active.rest_set_id = Some(crate::new_id());
        active.pauses = vec![Pause {
            start_ms: START,
            end_ms: None,
        }];
        let value = serde_json::to_value(&library).expect("json");
        let mut keys = std::collections::BTreeSet::new();
        let mut stack = vec![&value];
        while let Some(value) = stack.pop() {
            match value {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        // Maps keyed by exercise ID, not field names.
                        if !key.starts_with("rook:") {
                            keys.insert(key.clone());
                        }
                        stack.push(value);
                    }
                }
                serde_json::Value::Array(items) => stack.extend(items),
                _ => {}
            }
        }
        keys
    }

    #[test]
    fn archive_documentation_lists_every_field() {
        let document = include_str!("../../../docs/archive-format.md");
        let missing: Vec<_> = archive_keys()
            .into_iter()
            .filter(|key| !document.contains(&format!("`{key}`")))
            .collect();
        assert!(
            missing.is_empty(),
            "docs/archive-format.md lacks {missing:?}"
        );
    }

    #[test]
    fn csv_documentation_lists_the_header() {
        let document = include_str!("../../../docs/csv-export.md");
        assert!(document.contains(STRONG_HEADER));
        for column in STRONG_HEADER.split(',') {
            assert!(document.contains(&format!("`{column}`")), "{column}");
        }
    }
}
