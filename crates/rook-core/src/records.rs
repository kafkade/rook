//! Personal records and estimated 1RM (spec 005, ADR 0007).
//!
//! Records are derived on demand from stored sets and never stored, so
//! history edits, deletions, merges, restores, and imports update them with no
//! extra step. One chronological pass over the counted sets gives both the
//! markers (the record types each set set when it was performed) and each
//! exercise and measure's current bests.

use std::collections::HashMap;

use crate::{DistanceUnit, MeasureType, WeightUnit, Workout, WorkoutSet};

/// What a record compares, in the order records are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RecordKind {
    HeaviestWeight,
    EstimatedOneRepMax,
    BestSetVolume,
    MostRepsAtWeight,
    BestSessionVolume,
    MostReps,
    HeaviestAddedLoad,
    LongestTime,
    LongestDistance,
}

/// Per-set record kinds a measure has (spec 005, D1 = C). Weight × reps also
/// has the rep frontier (`MostRepsAtWeight`) and `BestSessionVolume`, which are
/// handled separately.
fn set_kinds(measure: MeasureType) -> &'static [RecordKind] {
    use RecordKind::*;
    match measure {
        MeasureType::WeightReps => &[HeaviestWeight, EstimatedOneRepMax, BestSetVolume],
        MeasureType::BodyweightReps => &[MostReps, HeaviestAddedLoad],
        MeasureType::Reps => &[MostReps],
        MeasureType::Duration => &[LongestTime],
        MeasureType::Distance | MeasureType::DistanceDuration => &[LongestDistance],
    }
}

/// Epley, `weight × (1 + reps / 30)`, for 1–12 reps; a single equals its
/// weight; more reps or no positive weight give none (ADR 0007).
pub fn estimated_one_rep_max(weight_kg: f64, reps: u32) -> Option<f64> {
    if !(weight_kg.is_finite() && weight_kg > 0.0) || !(1..=12).contains(&reps) {
        return None;
    }
    Some(if reps == 1 {
        weight_kg
    } else {
        weight_kg * (1.0 + f64::from(reps) / 30.0)
    })
}

/// A set's value for a per-set kind, in canonical units; `None` when the set
/// can't hold that kind.
pub(crate) fn value(kind: RecordKind, set: &WorkoutSet) -> Option<f64> {
    let positive = |value: f64| (value.is_finite() && value > 0.0).then_some(value);
    match kind {
        RecordKind::HeaviestWeight | RecordKind::HeaviestAddedLoad => positive(set.weight_kg),
        RecordKind::EstimatedOneRepMax => estimated_one_rep_max(set.weight_kg, set.reps),
        RecordKind::BestSetVolume => {
            positive(set.weight_kg).and_then(|weight| positive(weight * f64::from(set.reps)))
        }
        RecordKind::MostReps => positive(f64::from(set.reps)),
        RecordKind::LongestTime => set.seconds.and_then(|seconds| positive(f64::from(seconds))),
        RecordKind::LongestDistance => set.distance_m.and_then(positive),
        RecordKind::MostRepsAtWeight | RecordKind::BestSessionVolume => None,
    }
}

/// One current best and what holds it: the earliest set (or, for session
/// volume, workout) to reach it.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordEntry {
    pub kind: RecordKind,
    /// Canonical value: kg, reps, seconds, or metres (e1RM in kg).
    pub value: f64,
    pub workout_id: String,
    pub started_ms: i64,
    /// `None` for best session volume.
    pub set_id: Option<String>,
    pub weight_kg: Option<f64>,
    pub reps: Option<u32>,
    pub weight_unit: Option<WeightUnit>,
    pub distance_unit: Option<DistanceUnit>,
}

/// An exercise's records in one performed measure.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesRecords {
    pub exercise_id: String,
    pub measure: MeasureType,
    /// One entry per kind with a value, in `RecordKind` order, without `MostRepsAtWeight`.
    pub records: Vec<RecordEntry>,
    /// The rep-record frontier, heaviest weight first.
    pub reps_at_weight: Vec<RecordEntry>,
}

/// Every set's record kinds and every series' current records, for one archive.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordBook {
    /// Set ID → the kinds it set when performed (spec 005, D3 and D4).
    pub markers: HashMap<String, Vec<RecordKind>>,
    pub series: Vec<SeriesRecords>,
}

/// A counted set in record order (research R2).
pub(crate) struct Counted<'a> {
    pub workout: &'a Workout,
    pub exercise_id: &'a str,
    pub measure: MeasureType,
    pub set: &'a WorkoutSet,
}

/// Completed sets other than warm-ups, in record order: finished workouts by
/// start time then ID, then the active workout; within a workout by row, then
/// set position.
pub(crate) fn counted(workouts: &[Workout]) -> Vec<Counted<'_>> {
    let mut ordered: Vec<&Workout> = workouts.iter().collect();
    ordered.sort_by(|left, right| {
        (left.finished_ms.is_none(), left.started_ms, &left.id).cmp(&(
            right.finished_ms.is_none(),
            right.started_ms,
            &right.id,
        ))
    });
    ordered
        .into_iter()
        .flat_map(|workout| {
            workout.exercises.iter().flat_map(move |row| {
                row.sets
                    .iter()
                    .filter(|set| set.counts_as_work())
                    .map(move |set| Counted {
                        workout,
                        exercise_id: &row.exercise_id,
                        measure: row.measure,
                        set,
                    })
            })
        })
        .collect()
}

fn entry(kind: RecordKind, value: f64, item: &Counted<'_>) -> RecordEntry {
    RecordEntry {
        kind,
        value,
        workout_id: item.workout.id.clone(),
        started_ms: item.workout.started_ms,
        set_id: Some(item.set.id.clone()),
        weight_kg: Some(item.set.weight_kg),
        reps: Some(item.set.reps),
        weight_unit: item.set.weight_unit,
        distance_unit: item.set.distance_unit,
    }
}

/// Running state for one series.
struct Series<'a> {
    exercise_id: &'a str,
    measure: MeasureType,
    /// The first workout with a counted set: the baseline, which sets bests but no markers (D3).
    baseline: &'a str,
    bests: Vec<RecordEntry>,
    /// Rep records that still stand, none dominated by another.
    frontier: Vec<RecordEntry>,
    /// Weight × reps volume per workout, in record order.
    sessions: Vec<(&'a Workout, f64)>,
}

impl RecordBook {
    pub fn build(workouts: &[Workout]) -> Self {
        let mut markers: HashMap<String, Vec<RecordKind>> = HashMap::new();
        let mut index: HashMap<(&str, MeasureType), usize> = HashMap::new();
        let mut all: Vec<Series<'_>> = Vec::new();
        for item in counted(workouts) {
            let at = *index
                .entry((item.exercise_id, item.measure))
                .or_insert_with(|| {
                    all.push(Series {
                        exercise_id: item.exercise_id,
                        measure: item.measure,
                        baseline: &item.workout.id,
                        bests: Vec::new(),
                        frontier: Vec::new(),
                        sessions: Vec::new(),
                    });
                    all.len() - 1
                });
            let series = &mut all[at];
            let mut set: Vec<RecordKind> = Vec::new();
            for &kind in set_kinds(item.measure) {
                let Some(value) = value(kind, item.set) else {
                    continue;
                };
                match series.bests.iter_mut().find(|best| best.kind == kind) {
                    Some(best) if value <= best.value => {}
                    Some(best) => {
                        *best = entry(kind, value, &item);
                        set.push(kind);
                    }
                    None => {
                        series.bests.push(entry(kind, value, &item));
                        set.push(kind);
                    }
                }
            }
            if item.measure == MeasureType::WeightReps {
                let (weight, reps) = (item.set.weight_kg, item.set.reps);
                if weight.is_finite() && weight > 0.0 && reps > 0 {
                    // At or above (D2): beaten only by as many reps at the same or a heavier weight.
                    let dominated = series.frontier.iter().any(|held| {
                        held.weight_kg
                            .is_some_and(|held_weight| held_weight >= weight)
                            && held.reps.is_some_and(|held_reps| held_reps >= reps)
                    });
                    if !dominated {
                        series.frontier.retain(|held| {
                            !(held
                                .weight_kg
                                .is_some_and(|held_weight| held_weight <= weight)
                                && held.reps.is_some_and(|held_reps| held_reps <= reps))
                        });
                        series.frontier.push(entry(
                            RecordKind::MostRepsAtWeight,
                            f64::from(reps),
                            &item,
                        ));
                        // A new heaviest weight is trivially a rep record; say it once (R3).
                        if !set.contains(&RecordKind::HeaviestWeight) {
                            set.push(RecordKind::MostRepsAtWeight);
                        }
                    }
                    let volume = weight * f64::from(reps);
                    match series.sessions.last_mut() {
                        Some((workout, sum)) if workout.id == item.workout.id => *sum += volume,
                        _ => series.sessions.push((item.workout, volume)),
                    }
                }
            }
            if item.workout.id != series.baseline && !set.is_empty() {
                set.sort();
                markers.insert(item.set.id.clone(), set);
            }
        }
        let series = all
            .into_iter()
            .map(|series| {
                let mut records = series.bests;
                let mut best_session: Option<(&Workout, f64)> = None;
                for &(workout, sum) in &series.sessions {
                    if best_session.is_none_or(|(_, best)| sum > best) {
                        best_session = Some((workout, sum));
                    }
                }
                if let Some((workout, sum)) = best_session {
                    records.push(RecordEntry {
                        kind: RecordKind::BestSessionVolume,
                        value: sum,
                        workout_id: workout.id.clone(),
                        started_ms: workout.started_ms,
                        set_id: None,
                        weight_kg: None,
                        reps: None,
                        weight_unit: None,
                        distance_unit: None,
                    });
                }
                records.sort_by_key(|record| record.kind);
                let mut reps_at_weight = series.frontier;
                reps_at_weight.sort_by(|left, right| {
                    right
                        .weight_kg
                        .unwrap_or(0.0)
                        .total_cmp(&left.weight_kg.unwrap_or(0.0))
                });
                SeriesRecords {
                    exercise_id: series.exercise_id.to_owned(),
                    measure: series.measure,
                    records,
                    reps_at_weight,
                }
            })
            .collect();
        Self { markers, series }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SetKind, WorkoutExercise, new_id};
    use RecordKind::*;

    const START: i64 = 1_700_000_000_000;
    const DAY: i64 = 86_400_000;

    /// One table row: session, exercise (by measure), load, reps, seconds,
    /// metres, kind, completed, generated, and the markers expected.
    type Row = (
        usize,
        MeasureType,
        f64,
        u32,
        Option<u32>,
        Option<f64>,
        SetKind,
        bool,
        &'static [RecordKind],
    );

    fn set(row: &Row) -> WorkoutSet {
        let (_, measure, weight, reps, seconds, metres, kind, completed, _) = *row;
        WorkoutSet {
            completed,
            weight_unit: measure.uses_load().then_some(WeightUnit::Kg),
            seconds,
            distance_m: metres,
            distance_unit: metres.map(|_| DistanceUnit::M),
            ..WorkoutSet::new(weight, reps, kind)
        }
    }

    fn row(exercise_id: &str, measure: MeasureType, sets: Vec<WorkoutSet>) -> WorkoutExercise {
        WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: exercise_id.into(),
            name: exercise_id.into(),
            rest_seconds: 90,
            sets,
            note: None,
            measure,
        }
    }

    fn workout(rows: Vec<WorkoutExercise>, start: i64, finished: bool) -> Workout {
        let mut workout = Workout::empty("Synthetic", start).expect("workout");
        workout.exercises = rows;
        workout.finished_ms = finished.then_some(start + 1);
        workout
    }

    fn exercise_of(measure: MeasureType) -> &'static str {
        match measure {
            MeasureType::WeightReps => "squat",
            MeasureType::BodyweightReps => "pull-up",
            MeasureType::Reps => "sit-up",
            MeasureType::Duration => "plank",
            MeasureType::Distance => "carry",
            MeasureType::DistanceDuration => "row",
        }
    }

    /// Finished sessions from the table, one row per exercise in order of first appearance.
    fn sessions(table: &[Row]) -> (Vec<Workout>, Vec<(String, &'static [RecordKind])>) {
        let count = table.iter().map(|row| row.0).max().unwrap_or(0) + 1;
        let mut workouts = Vec::new();
        let mut expected = Vec::new();
        for session in 0..count {
            let mut rows: Vec<WorkoutExercise> = Vec::new();
            for item in table.iter().filter(|item| item.0 == session) {
                let made = set(item);
                expected.push((made.id.clone(), item.8));
                let id = exercise_of(item.1);
                match rows.iter_mut().find(|row| row.exercise_id == id) {
                    Some(existing) => existing.sets.push(made),
                    None => rows.push(row(id, item.1, vec![made])),
                }
            }
            workouts.push(workout(rows, START + session as i64 * DAY, true));
        }
        (workouts, expected)
    }

    use MeasureType::{
        BodyweightReps as B, Distance as M, DistanceDuration as X, Duration as D, Reps as R,
        WeightReps as W,
    };
    use SetKind::{Drop, Failure, Warmup, Working};

    /// SC-001: 52 sets across every measure; session 0 is each series' baseline (D3).
    const TABLE: &[Row] = &[
        (0, W, 100.0, 12, None, None, Working, true, &[]),
        (0, W, 140.0, 5, None, None, Working, true, &[]),
        (0, W, 60.0, 5, None, None, Warmup, true, &[]),
        (1, W, 140.0, 5, None, None, Working, true, &[]),
        (
            1,
            W,
            145.0,
            5,
            None,
            None,
            Working,
            true,
            &[HeaviestWeight, EstimatedOneRepMax],
        ),
        (1, W, 145.0, 5, None, None, Working, false, &[]),
        (1, W, 200.0, 5, None, None, Warmup, true, &[]),
        (1, W, 150.0, 1, None, None, Drop, true, &[HeaviestWeight]),
        (
            1,
            W,
            110.0,
            12,
            None,
            None,
            Failure,
            true,
            &[BestSetVolume, MostRepsAtWeight],
        ),
        (
            1,
            W,
            100.0,
            13,
            None,
            None,
            Working,
            true,
            &[MostRepsAtWeight],
        ),
        (1, W, 0.0, 20, None, None, Working, true, &[]),
        (2, W, 145.0, 5, None, None, Working, true, &[]),
        (
            2,
            W,
            120.0,
            10,
            None,
            None,
            Working,
            true,
            &[MostRepsAtWeight],
        ),
        (
            2,
            W,
            170.0,
            1,
            None,
            None,
            Working,
            true,
            &[HeaviestWeight, EstimatedOneRepMax],
        ),
        (2, W, 100.0, 12, None, None, Working, true, &[]),
        (0, B, 0.0, 10, None, None, Working, true, &[]),
        (1, B, 0.0, 12, None, None, Working, true, &[MostReps]),
        (
            1,
            B,
            10.0,
            8,
            None,
            None,
            Working,
            true,
            &[HeaviestAddedLoad],
        ),
        (1, B, -20.0, 15, None, None, Working, true, &[MostReps]),
        (2, B, 10.0, 8, None, None, Working, true, &[]),
        (
            2,
            B,
            15.0,
            3,
            None,
            None,
            Working,
            true,
            &[HeaviestAddedLoad],
        ),
        (2, B, 0.0, 30, None, None, Warmup, true, &[]),
        (0, R, 0.0, 20, None, None, Working, true, &[]),
        (1, R, 0.0, 25, None, None, Working, true, &[MostReps]),
        (1, R, 0.0, 25, None, None, Working, true, &[]),
        (1, R, 0.0, 30, None, None, Working, false, &[]),
        (2, R, 0.0, 26, None, None, Working, true, &[MostReps]),
        (0, D, 0.0, 0, Some(60), None, Working, true, &[]),
        (1, D, 0.0, 0, Some(90), None, Working, true, &[LongestTime]),
        (1, D, 0.0, 0, Some(90), None, Working, true, &[]),
        (1, D, 0.0, 0, Some(120), None, Warmup, true, &[]),
        (2, D, 0.0, 0, Some(30), None, Working, true, &[]),
        (2, D, 0.0, 0, Some(91), None, Working, true, &[LongestTime]),
        (0, M, 0.0, 0, None, Some(1000.0), Working, true, &[]),
        (
            1,
            M,
            0.0,
            0,
            None,
            Some(1500.0),
            Working,
            true,
            &[LongestDistance],
        ),
        (1, M, 0.0, 0, None, Some(1500.0), Working, true, &[]),
        (
            2,
            M,
            0.0,
            0,
            None,
            Some(1600.0),
            Drop,
            true,
            &[LongestDistance],
        ),
        (0, X, 0.0, 0, Some(1500), Some(5000.0), Working, true, &[]),
        (1, X, 0.0, 0, Some(1400), Some(5000.0), Working, true, &[]),
        (
            2,
            X,
            0.0,
            0,
            Some(1600),
            Some(5100.0),
            Working,
            true,
            &[LongestDistance],
        ),
        (3, W, 170.0, 1, None, None, Working, true, &[]),
        (3, W, 171.0, 1, None, None, Working, false, &[]),
        (
            3,
            W,
            160.0,
            3,
            None,
            None,
            Working,
            true,
            &[EstimatedOneRepMax, MostRepsAtWeight],
        ),
        (3, W, 60.0, 5, None, None, Warmup, true, &[]),
        (
            3,
            W,
            130.0,
            10,
            None,
            None,
            Working,
            true,
            &[MostRepsAtWeight],
        ),
        (
            3,
            W,
            50.0,
            30,
            None,
            None,
            Working,
            true,
            &[BestSetVolume, MostRepsAtWeight],
        ),
        (
            3,
            B,
            20.0,
            1,
            None,
            None,
            Working,
            true,
            &[HeaviestAddedLoad],
        ),
        (3, R, 0.0, 10, None, None, Working, true, &[]),
        (3, D, 0.0, 0, Some(92), None, Working, true, &[LongestTime]),
        (3, M, 0.0, 0, None, Some(1600.0), Working, true, &[]),
        (3, X, 0.0, 0, Some(1500), Some(5100.0), Working, true, &[]),
        (3, W, 13.0, 13, None, None, Failure, true, &[]),
    ];

    #[test]
    fn epley_covers_one_to_twelve_reps_and_nothing_else() {
        let close = |left: Option<f64>, right: f64| (left.expect("e1rm") - right).abs() < 1e-9;
        assert!(close(
            estimated_one_rep_max(145.0, 5),
            145.0 * (1.0 + 5.0 / 30.0)
        ));
        assert!(close(estimated_one_rep_max(100.0, 12), 140.0));
        assert_eq!(estimated_one_rep_max(150.0, 1), Some(150.0));
        assert_eq!(estimated_one_rep_max(100.0, 13), None);
        assert_eq!(estimated_one_rep_max(100.0, 0), None);
        assert_eq!(estimated_one_rep_max(0.0, 5), None);
        assert_eq!(estimated_one_rep_max(-20.0, 5), None);
        assert_eq!(estimated_one_rep_max(f64::NAN, 5), None);
    }

    #[test]
    fn every_set_in_the_table_gets_exactly_the_expected_markers() {
        assert!(TABLE.len() >= 50);
        let (workouts, expected) = sessions(TABLE);
        let book = RecordBook::build(&workouts);
        for (index, (id, kinds)) in expected.iter().enumerate() {
            let got = book.markers.get(id).map(Vec::as_slice).unwrap_or(&[]);
            assert_eq!(got, *kinds, "table row {index}");
        }
        // Generated warm-ups are warm-ups and never count.
        let mut generated = workouts.clone();
        let warmup = &mut generated[3].exercises[0].sets[3];
        warmup.generated = true;
        warmup.weight_kg = 500.0;
        let generated_id = warmup.id.clone();
        assert!(
            !RecordBook::build(&generated)
                .markers
                .contains_key(&generated_id)
        );
    }

    #[test]
    fn series_list_the_current_bests_with_the_earliest_holder() {
        let (workouts, _) = sessions(TABLE);
        let book = RecordBook::build(&workouts);
        let series = |measure| {
            book.series
                .iter()
                .find(|series| series.measure == measure)
                .expect("series")
        };
        let squat = series(W);
        let values: Vec<(RecordKind, f64, i64)> = squat
            .records
            .iter()
            .map(|record| {
                (
                    record.kind,
                    (record.value * 100.0).round() / 100.0,
                    (record.started_ms - START) / DAY,
                )
            })
            .collect();
        assert_eq!(
            values,
            [
                (HeaviestWeight, 170.0, 2),
                (EstimatedOneRepMax, 176.0, 3),
                (BestSetVolume, 1500.0, 3),
                (BestSessionVolume, 4195.0, 1),
            ]
        );
        let session = squat.records.last().expect("session");
        assert_eq!((session.set_id.as_ref(), session.reps), (None, None));
        assert_eq!(squat.records[0].weight_unit, Some(WeightUnit::Kg));
        // The rep frontier: no listed point is matched by a heavier or equal weight with as many reps.
        let frontier: Vec<(f64, u32)> = squat
            .reps_at_weight
            .iter()
            .map(|record| {
                (
                    record.weight_kg.expect("weight"),
                    record.reps.expect("reps"),
                )
            })
            .collect();
        assert_eq!(
            frontier,
            [
                (170.0, 1),
                (160.0, 3),
                (145.0, 5),
                (130.0, 10),
                (110.0, 12),
                (100.0, 13),
                (50.0, 30)
            ]
        );
        assert_eq!(
            squat.reps_at_weight[2].started_ms,
            START + DAY,
            "earliest 145 × 5 holds it"
        );
        let carry = series(M);
        assert_eq!(carry.records[0].kind, LongestDistance);
        assert_eq!(carry.records[0].distance_unit, Some(DistanceUnit::M));
        assert_eq!(
            series(B).records.iter().map(|r| r.kind).collect::<Vec<_>>(),
            [MostReps, HeaviestAddedLoad]
        );
        assert_eq!(book.series.len(), 6, "one series per exercise and measure");
    }

    #[test]
    fn order_is_start_then_row_then_set_and_the_active_workout_is_last() {
        let first = workout(
            vec![row(
                "squat",
                W,
                vec![set(&(0, W, 100.0, 5, None, None, Working, true, &[]))],
            )],
            START,
            true,
        );
        // An active workout that started before a finished one still counts last.
        let mut active = workout(
            vec![
                row(
                    "squat",
                    W,
                    vec![set(&(0, W, 120.0, 5, None, None, Working, true, &[]))],
                ),
                // A merge can leave a second row of the same exercise; it counts after the first.
                row(
                    "squat",
                    W,
                    vec![set(&(0, W, 125.0, 5, None, None, Working, true, &[]))],
                ),
            ],
            START + DAY,
            false,
        );
        active.started_ms = START + DAY;
        let later = workout(
            vec![row(
                "squat",
                W,
                vec![set(&(0, W, 130.0, 5, None, None, Working, true, &[]))],
            )],
            START + 2 * DAY,
            true,
        );
        let active_ids: Vec<String> = active
            .exercises
            .iter()
            .map(|row| row.sets[0].id.clone())
            .collect();
        let later_id = later.exercises[0].sets[0].id.clone();
        let book = RecordBook::build(&[active, later, first]);
        assert!(
            book.markers.contains_key(&later_id),
            "130 beats the baseline"
        );
        assert!(
            !book.markers.contains_key(&active_ids[0]),
            "120 comes after 130"
        );
        assert!(!book.markers.contains_key(&active_ids[1]));

        // An active first session is a baseline too (D3).
        let only = workout(
            vec![row(
                "squat",
                W,
                vec![
                    set(&(0, W, 100.0, 5, None, None, Working, true, &[])),
                    set(&(0, W, 110.0, 5, None, None, Working, true, &[])),
                ],
            )],
            START,
            false,
        );
        assert!(RecordBook::build(&[only]).markers.is_empty());
    }

    #[test]
    fn entered_units_and_measures_stay_separate() {
        let mut pounds = set(&(
            0,
            W,
            WeightUnit::Lb.to_kg(225.0),
            5,
            None,
            None,
            Working,
            true,
            &[],
        ));
        pounds.weight_unit = Some(WeightUnit::Lb);
        let first = workout(
            vec![row(
                "squat",
                W,
                vec![set(&(0, W, 100.0, 5, None, None, Working, true, &[]))],
            )],
            START,
            true,
        );
        let second = workout(
            vec![
                row("squat", W, vec![pounds]),
                row(
                    "squat",
                    B,
                    vec![set(&(0, B, 0.0, 30, None, None, Working, true, &[]))],
                ),
            ],
            START + DAY,
            true,
        );
        let book = RecordBook::build(&[first, second]);
        let squat = book.series.iter().find(|s| s.measure == W).expect("weight");
        assert_eq!(squat.records[0].weight_unit, Some(WeightUnit::Lb));
        assert!((squat.records[0].value - WeightUnit::Lb.to_kg(225.0)).abs() < 1e-9);
        assert!(
            book.series.iter().any(|s| s.measure == B),
            "a measure change starts its own series"
        );
    }

    /// SC-004: run with `cargo test --release -p rook-core records -- --ignored`.
    #[test]
    #[ignore = "timing check; run in release"]
    fn a_thousand_workouts_build_in_under_fifty_milliseconds() {
        let workouts: Vec<Workout> = (0..1_000)
            .map(|day| {
                let sets = (0..20)
                    .map(|index| {
                        set(&(
                            0,
                            W,
                            60.0 + f64::from(index % 7) * 10.0 + f64::from(day % 13),
                            1 + index % 12,
                            None,
                            None,
                            Working,
                            true,
                            &[],
                        ))
                    })
                    .collect();
                workout(
                    vec![row(["squat", "bench", "press"][day as usize % 3], W, sets)],
                    START + i64::from(day) * DAY,
                    true,
                )
            })
            .collect();
        let started = std::time::Instant::now();
        let book = RecordBook::build(&workouts);
        let elapsed = started.elapsed();
        assert_eq!(book.series.len(), 3);
        assert!(elapsed.as_millis() < 50, "{elapsed:?}");
    }
}
