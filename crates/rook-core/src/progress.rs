//! Per-exercise history for charts (spec 006, ADR 0007).
//!
//! Histories are derived on demand from stored sets and never stored. They
//! use the record rules (which sets count, their order, and each set's
//! value), so a chart's peak is exactly the matching record.

use std::collections::HashMap;

use crate::records::{counted, value};
use crate::{MeasureType, RecordKind, Workout, WorkoutSet};

/// What a chart shows: one value per workout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartMetric {
    EstimatedOneRepMax,
    HeaviestWeight,
    BestSetVolume,
    SessionVolume,
    MostReps,
    TotalReps,
    HeaviestAddedLoad,
    LongestTime,
    LongestDistance,
    TimeOfLongestDistance,
}

impl ChartMetric {
    /// The metrics a measure charts, in menu order; the first is the default.
    pub fn for_measure(measure: MeasureType) -> &'static [ChartMetric] {
        use ChartMetric::*;
        match measure {
            MeasureType::WeightReps => &[
                EstimatedOneRepMax,
                HeaviestWeight,
                BestSetVolume,
                SessionVolume,
            ],
            MeasureType::BodyweightReps => &[MostReps, HeaviestAddedLoad],
            MeasureType::Reps => &[MostReps, TotalReps],
            MeasureType::Duration => &[LongestTime],
            MeasureType::Distance => &[LongestDistance],
            MeasureType::DistanceDuration => &[LongestDistance, TimeOfLongestDistance],
        }
    }

    /// How a workout's counted sets make this metric's value.
    fn rule(self) -> Rule {
        match self {
            Self::EstimatedOneRepMax => Rule::Highest(RecordKind::EstimatedOneRepMax),
            Self::HeaviestWeight => Rule::Highest(RecordKind::HeaviestWeight),
            Self::BestSetVolume => Rule::Highest(RecordKind::BestSetVolume),
            Self::SessionVolume => Rule::Sum(RecordKind::BestSetVolume),
            Self::MostReps => Rule::Highest(RecordKind::MostReps),
            Self::TotalReps => Rule::Sum(RecordKind::MostReps),
            Self::HeaviestAddedLoad => Rule::Highest(RecordKind::HeaviestAddedLoad),
            Self::LongestTime => Rule::Highest(RecordKind::LongestTime),
            Self::LongestDistance => Rule::Highest(RecordKind::LongestDistance),
            Self::TimeOfLongestDistance => Rule::TimeOfLongestDistance,
        }
    }
}

enum Rule {
    Highest(RecordKind),
    Sum(RecordKind),
    TimeOfLongestDistance,
}

/// A metric's canonical value in one workout: kg, reps, seconds, or metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartValue {
    pub metric: ChartMetric,
    pub value: f64,
}

/// One finished workout with at least one counted set of the exercise.
#[derive(Debug, Clone, PartialEq)]
pub struct HistorySession {
    pub workout_id: String,
    pub started_ms: i64,
    /// Metrics without a value are left out, never zero.
    pub values: Vec<ChartValue>,
}

/// One exercise as performed with one measure, across every routine.
#[derive(Debug, Clone, PartialEq)]
pub struct ExerciseHistory {
    pub exercise_id: String,
    pub measure: MeasureType,
    pub metrics: Vec<ChartMetric>,
    /// Oldest first; never empty.
    pub sessions: Vec<HistorySession>,
}

fn metric_value(metric: ChartMetric, sets: &[&WorkoutSet]) -> Option<f64> {
    match metric.rule() {
        Rule::Highest(kind) => sets
            .iter()
            .filter_map(|set| value(kind, set))
            .reduce(f64::max),
        Rule::Sum(kind) => sets
            .iter()
            .filter_map(|set| value(kind, set))
            .reduce(|sum, value| sum + value),
        Rule::TimeOfLongestDistance => {
            let mut longest: Option<(f64, &WorkoutSet)> = None;
            for set in sets {
                if let Some(distance) = value(RecordKind::LongestDistance, set)
                    && longest.is_none_or(|(best, _)| distance > best)
                {
                    longest = Some((distance, set));
                }
            }
            longest.and_then(|(_, set)| value(RecordKind::LongestTime, set))
        }
    }
}

/// Every exercise's history over finished workouts, one per performed measure.
pub fn exercise_histories(workouts: &[Workout]) -> Vec<ExerciseHistory> {
    struct Series<'a> {
        exercise_id: &'a str,
        measure: MeasureType,
        sessions: Vec<(&'a Workout, Vec<&'a WorkoutSet>)>,
    }
    let mut index: HashMap<(&str, MeasureType), usize> = HashMap::new();
    let mut all: Vec<Series<'_>> = Vec::new();
    for item in counted(workouts) {
        if item.workout.finished_ms.is_none() {
            continue;
        }
        let at = *index
            .entry((item.exercise_id, item.measure))
            .or_insert_with(|| {
                all.push(Series {
                    exercise_id: item.exercise_id,
                    measure: item.measure,
                    sessions: Vec::new(),
                });
                all.len() - 1
            });
        // Sets arrive workout by workout, so a second row joins the same session.
        match all[at].sessions.last_mut() {
            Some((workout, sets)) if workout.id == item.workout.id => sets.push(item.set),
            _ => all[at].sessions.push((item.workout, vec![item.set])),
        }
    }
    all.into_iter()
        .map(|series| {
            let metrics = ChartMetric::for_measure(series.measure);
            ExerciseHistory {
                exercise_id: series.exercise_id.to_owned(),
                measure: series.measure,
                metrics: metrics.to_vec(),
                sessions: series
                    .sessions
                    .into_iter()
                    .map(|(workout, sets)| HistorySession {
                        workout_id: workout.id.clone(),
                        started_ms: workout.started_ms,
                        values: metrics
                            .iter()
                            .filter_map(|&metric| {
                                metric_value(metric, &sets)
                                    .map(|value| ChartValue { metric, value })
                            })
                            .collect(),
                    })
                    .collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DistanceUnit, KG_PER_POUND, RecordBook, SetKind, WeightUnit, WorkoutExercise};
    use ChartMetric::*;
    use MeasureType::{
        BodyweightReps as B, Distance as M, DistanceDuration as X, Duration as D, Reps as R,
        WeightReps as W,
    };
    use SetKind::{Drop, Failure, Warmup, Working};

    const START: i64 = 1_700_000_000_000;
    const DAY: i64 = 86_400_000;

    fn load(weight: f64, reps: u32) -> WorkoutSet {
        WorkoutSet {
            completed: true,
            weight_unit: Some(WeightUnit::Kg),
            ..WorkoutSet::new(weight, reps, Working)
        }
    }

    fn of_kind(kind: SetKind, weight: f64, reps: u32) -> WorkoutSet {
        WorkoutSet {
            kind,
            ..load(weight, reps)
        }
    }

    fn timed(seconds: Option<u32>, metres: Option<f64>) -> WorkoutSet {
        WorkoutSet {
            seconds,
            distance_m: metres,
            distance_unit: metres.map(|_| DistanceUnit::M),
            ..load(0.0, 0)
        }
    }

    fn row(exercise_id: &str, measure: MeasureType, sets: Vec<WorkoutSet>) -> WorkoutExercise {
        WorkoutExercise {
            id: crate::new_id(),
            template_id: crate::new_id(),
            exercise_id: exercise_id.into(),
            name: exercise_id.into(),
            rest_seconds: 90,
            sets,
            note: None,
            measure,
        }
    }

    /// `routine` 0 is a workout started empty.
    fn workout(day: i64, routine: u8, rows: Vec<WorkoutExercise>) -> Workout {
        let mut workout = Workout::empty("Synthetic", START + day * DAY).expect("workout");
        workout.id = format!("day-{day}");
        workout.routine_id = (routine > 0).then(|| format!("routine-{routine}"));
        workout.exercises = rows;
        workout.finished_ms = Some(workout.started_ms + 1);
        workout
    }

    /// Fifteen finished workouts from two routines and two started empty, stored newest first.
    fn table() -> Vec<Workout> {
        let lb = |pounds: f64, reps| WorkoutSet {
            weight_unit: Some(WeightUnit::Lb),
            ..load(pounds * KG_PER_POUND, reps)
        };
        let mut generated = of_kind(Warmup, 200.0, 5);
        generated.generated = true;
        let mut incomplete = load(300.0, 5);
        incomplete.completed = false;
        let mut later_that_day = workout(13, 2, vec![row("squat", W, vec![load(90.0, 5)])]);
        later_that_day.id = "day-13-later".into();
        later_that_day.started_ms += 3_600_000;
        let mut workouts = vec![
            workout(
                0,
                1,
                vec![row("squat", W, vec![load(100.0, 8), load(100.0, 8)])],
            ),
            workout(1, 2, vec![row("squat", W, vec![lb(285.0, 6)])]),
            workout(2, 0, vec![row("squat", W, vec![load(80.0, 15)])]),
            workout(
                3,
                1,
                vec![row(
                    "squat",
                    W,
                    vec![
                        of_kind(Warmup, 250.0, 5),
                        generated,
                        incomplete,
                        load(140.0, 5),
                        of_kind(Drop, 145.0, 5),
                        of_kind(Failure, 140.0, 5),
                    ],
                )],
            ),
            workout(
                4,
                1,
                vec![row("squat", W, vec![load(150.0, 1), load(60.0, 12)])],
            ),
            workout(
                5,
                2,
                vec![row("squat", W, vec![load(60.0, 13), load(50.0, 12)])],
            ),
            workout(6, 2, vec![row("squat", W, vec![load(0.0, 10)])]),
            workout(7, 1, vec![row("squat", W, vec![of_kind(Warmup, 60.0, 5)])]),
            workout(
                8,
                1,
                vec![
                    row("squat", W, vec![load(100.0, 5)]),
                    row("pull-up", B, vec![load(0.0, 12), load(10.0, 5)]),
                    row("squat", W, vec![load(110.0, 3)]),
                ],
            ),
            workout(9, 2, vec![row("pull-up", B, vec![load(-20.0, 15)])]),
            workout(
                10,
                0,
                vec![
                    row("sit-up", R, vec![load(0.0, 20), load(0.0, 15)]),
                    row("squat", R, vec![load(0.0, 30)]),
                ],
            ),
            workout(
                11,
                2,
                vec![
                    row(
                        "plank",
                        D,
                        vec![timed(Some(60), None), timed(Some(90), None)],
                    ),
                    row(
                        "carry",
                        M,
                        vec![timed(None, Some(40.0)), timed(None, Some(60.0))],
                    ),
                ],
            ),
            workout(
                12,
                1,
                vec![row(
                    "row",
                    X,
                    vec![
                        timed(Some(400), Some(1_000.0)),
                        timed(Some(480), Some(2_000.0)),
                        timed(Some(450), Some(2_000.0)),
                    ],
                )],
            ),
            workout(13, 1, vec![row("squat", W, vec![load(95.0, 5)])]),
            later_that_day,
        ];
        workouts.reverse();
        workouts
    }

    fn history(all: &[ExerciseHistory], id: &str, measure: MeasureType) -> ExerciseHistory {
        all.iter()
            .find(|history| history.exercise_id == id && history.measure == measure)
            .unwrap_or_else(|| panic!("no history for {id}"))
            .clone()
    }

    /// Each session as its workout and its values in menu order.
    fn rows(history: &ExerciseHistory) -> Vec<(&str, Vec<Option<f64>>)> {
        history
            .sessions
            .iter()
            .map(|session| {
                let values = history
                    .metrics
                    .iter()
                    .map(|metric| {
                        session
                            .values
                            .iter()
                            .find(|value| value.metric == *metric)
                            .map(|value| (value.value * 100.0).round() / 100.0)
                    })
                    .collect();
                (session.workout_id.as_str(), values)
            })
            .collect()
    }

    #[test]
    fn weight_workouts_match_hand_computed_values_across_routines() {
        let all = exercise_histories(&table());
        let squat = history(&all, "squat", W);
        assert_eq!(
            squat.metrics,
            [
                EstimatedOneRepMax,
                HeaviestWeight,
                BestSetVolume,
                SessionVolume
            ]
        );
        let s = Some;
        assert_eq!(
            rows(&squat),
            [
                ("day-0", vec![s(126.67), s(100.0), s(800.0), s(1_600.0)]),
                ("day-1", vec![s(155.13), s(129.27), s(775.64), s(775.64)]),
                ("day-2", vec![None, s(80.0), s(1_200.0), s(1_200.0)]),
                ("day-3", vec![s(169.17), s(145.0), s(725.0), s(2_125.0)]),
                ("day-4", vec![s(150.0), s(150.0), s(720.0), s(870.0)]),
                ("day-5", vec![s(70.0), s(60.0), s(780.0), s(1_380.0)]),
                ("day-6", vec![None, None, None, None]),
                ("day-8", vec![s(121.0), s(110.0), s(500.0), s(830.0)]),
                ("day-13", vec![s(110.83), s(95.0), s(475.0), s(475.0)]),
                ("day-13-later", vec![s(105.0), s(90.0), s(450.0), s(450.0)]),
            ],
            "day 7 had only a warm-up; day 8's two rows are one session"
        );
    }

    #[test]
    fn other_measures_match_hand_computed_values() {
        let all = exercise_histories(&table());
        let check =
            |id, measure, metrics: &[ChartMetric], expected: &[(&str, Vec<Option<f64>>)]| {
                let history = history(&all, id, measure);
                assert_eq!(history.metrics, metrics, "{id}");
                assert_eq!(rows(&history), expected, "{id}");
            };
        check(
            "pull-up",
            B,
            &[MostReps, HeaviestAddedLoad],
            &[
                ("day-8", vec![Some(12.0), Some(10.0)]),
                ("day-9", vec![Some(15.0), None]),
            ],
        );
        check(
            "sit-up",
            R,
            &[MostReps, TotalReps],
            &[("day-10", vec![Some(20.0), Some(35.0)])],
        );
        check(
            "squat",
            R,
            &[MostReps, TotalReps],
            &[("day-10", vec![Some(30.0), Some(30.0)])],
        );
        check("plank", D, &[LongestTime], &[("day-11", vec![Some(90.0)])]);
        check(
            "carry",
            M,
            &[LongestDistance],
            &[("day-11", vec![Some(60.0)])],
        );
        // Two sets tie at 2,000 m; the earlier one's time is shown.
        check(
            "row",
            X,
            &[LongestDistance, TimeOfLongestDistance],
            &[("day-12", vec![Some(2_000.0), Some(480.0)])],
        );
    }

    #[test]
    fn peaks_equal_the_records_exactly() {
        let workouts = table();
        let book = RecordBook::build(&workouts);
        let mut compared = 0;
        for history in exercise_histories(&workouts) {
            let series = book
                .series
                .iter()
                .find(|series| {
                    series.exercise_id == history.exercise_id && series.measure == history.measure
                })
                .expect("a history has records");
            for record in &series.records {
                let metric = match record.kind {
                    RecordKind::BestSessionVolume => SessionVolume,
                    kind => *history
                        .metrics
                        .iter()
                        .find(|metric| matches!(metric.rule(), Rule::Highest(rule) if rule == kind))
                        .expect("every record kind is charted"),
                };
                let peak = history
                    .sessions
                    .iter()
                    .flat_map(|session| &session.values)
                    .filter(|value| value.metric == metric)
                    .map(|value| value.value)
                    .reduce(f64::max);
                assert_eq!(peak, Some(record.value), "{metric:?}");
                compared += 1;
            }
        }
        assert_eq!(compared, 11);
    }

    #[test]
    fn an_active_workout_is_not_charted() {
        let mut workouts = table();
        let before = exercise_histories(&workouts);
        let mut active = workout(20, 1, vec![row("squat", W, vec![load(500.0, 5)])]);
        active.finished_ms = None;
        workouts.push(active);
        assert_eq!(exercise_histories(&workouts), before);
    }

    /// SC-004: run with `cargo test --release -p rook-core progress -- --ignored`.
    #[test]
    #[ignore = "timing check; run in release"]
    fn a_thousand_workouts_chart_in_under_fifty_milliseconds() {
        let workouts: Vec<Workout> = (0..1_000)
            .map(|day| {
                let sets = |shift: u32| {
                    (0..5)
                        .map(|index| {
                            load(f64::from(60 + (day as u32 + index + shift) % 80), 5 + index)
                        })
                        .collect()
                };
                let rows = (0..4).map(|n| row(["a", "b", "c", "d"][n as usize], W, sets(n)));
                workout(day, 1, rows.collect())
            })
            .collect();
        let started = std::time::Instant::now();
        let histories = exercise_histories(&workouts);
        let elapsed = started.elapsed();
        assert_eq!(histories.len(), 4);
        assert!(
            histories
                .iter()
                .all(|history| history.sessions.len() == 1_000)
        );
        assert!(elapsed.as_millis() < 50, "{elapsed:?}");
    }
}
