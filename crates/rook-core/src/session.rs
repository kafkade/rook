//! Rest and pause rules for the active workout (#23, #25).
//!
//! Times are wall-clock milliseconds supplied by the caller. Every new
//! boundary is clamped to the latest boundary already stored, so a clock set
//! backwards never produces an invalid record.

use crate::{MAX_REST_SECONDS, Pause, ValidationError, Workout, require, validate_rest};

/// Paused time up to `now_ms` or `finished_ms`, an open pause included.
pub fn paused_ms(pauses: &[Pause], finished_ms: Option<i64>, now_ms: i64) -> i64 {
    let end = finished_ms.unwrap_or(now_ms);
    pauses
        .iter()
        .map(|pause| (pause.end_ms.unwrap_or(end).min(end) - pause.start_ms).max(0))
        .sum()
}

/// Workout time excluding pauses, up to `now_ms` or `finished_ms`.
pub fn active_ms(started_ms: i64, finished_ms: Option<i64>, pauses: &[Pause], now_ms: i64) -> i64 {
    let end = finished_ms.unwrap_or(now_ms);
    (end - started_ms - paused_ms(pauses, finished_ms, now_ms)).max(0)
}

impl Workout {
    pub fn is_paused(&self) -> bool {
        self.pauses
            .last()
            .is_some_and(|pause| pause.end_ms.is_none())
    }

    /// Whether a rest deadline is still ahead of `now`.
    pub fn is_resting(&self, now_ms: i64) -> bool {
        self.rest_end_ms.is_some_and(|end| end > now_ms)
    }

    /// The latest stored moment: start, a pause boundary, or the rest start.
    fn latest_boundary(&self) -> i64 {
        let pause = self
            .pauses
            .last()
            .map_or(i64::MIN, |pause| pause.end_ms.unwrap_or(pause.start_ms));
        self.started_ms
            .max(pause)
            .max(self.rest_start_ms.unwrap_or(i64::MIN))
    }

    fn clamp(&self, now_ms: i64) -> i64 {
        now_ms.max(self.latest_boundary())
    }

    /// Paused time up to `now` (or the finish), open pause included.
    pub fn paused_ms(&self, now_ms: i64) -> i64 {
        paused_ms(&self.pauses, self.finished_ms, now_ms)
    }

    /// Elapsed time excluding pauses, up to `now` or the finish.
    pub fn active_ms(&self, now_ms: i64) -> i64 {
        active_ms(self.started_ms, self.finished_ms, &self.pauses, now_ms)
    }

    fn clear_rest(&mut self) {
        self.rest_end_ms = None;
        self.rest_start_ms = None;
    }

    fn rest_row(&self) -> Option<&crate::WorkoutExercise> {
        let id = self.rest_set_id.as_deref()?;
        self.exercises
            .iter()
            .find(|row| row.sets.iter().any(|set| set.id == id))
    }

    /// The rest a manual start would use: the triggering set's exercise rest.
    pub fn manual_rest_seconds(&self) -> Option<u32> {
        self.rest_row()
            .map(|row| row.rest_seconds)
            .filter(|seconds| *seconds > 0)
    }

    fn begin_rest(&mut self, seconds: u32, now_ms: i64) {
        if seconds == 0 {
            self.clear_rest();
            return;
        }
        let start = self.clamp(now_ms);
        self.rest_start_ms = Some(start);
        self.rest_end_ms = Some(start + i64::from(seconds) * 1_000);
    }

    /// Records a set's completion change. A new completion resumes a paused
    /// workout, becomes the rest trigger, and starts rest when `auto_start`.
    /// Undoing the trigger set's completion ends its rest.
    pub fn record_completion(
        &mut self,
        set_id: &str,
        newly_completed: bool,
        undone: bool,
        auto_start: bool,
        now_ms: i64,
    ) {
        if newly_completed {
            if self.is_paused() {
                self.close_pause(now_ms);
            }
            self.rest_set_id = Some(set_id.to_owned());
            let seconds = self.rest_row().map_or(0, |row| row.rest_seconds);
            if auto_start {
                self.begin_rest(seconds, now_ms);
            } else {
                self.clear_rest();
            }
        } else if undone && self.rest_set_id.as_deref() == Some(set_id) {
            self.rest_set_id = None;
            self.clear_rest();
        }
    }

    /// Clears the rest trigger and its rest when its set or row was removed.
    pub fn forget_removed_rest_set(&mut self) {
        if self.rest_set_id.is_some() && self.rest_row().is_none() {
            self.rest_set_id = None;
            self.clear_rest();
        }
    }

    /// Starts the triggering set's rest by hand (auto-start off, or after skipping).
    pub fn start_rest(&mut self, now_ms: i64) -> Result<(), ValidationError> {
        require(!self.is_paused(), "Resume the workout to start rest.")?;
        require(!self.is_resting(now_ms), "Rest is already running.")?;
        let seconds = self
            .manual_rest_seconds()
            .ok_or_else(|| ValidationError("Complete a set to start rest.".into()))?;
        self.begin_rest(seconds, now_ms);
        Ok(())
    }

    /// Shortens or extends the running rest; rest that would end by now ends.
    pub fn adjust_rest(&mut self, delta_seconds: i32, now_ms: i64) -> Result<(), ValidationError> {
        let now = self.clamp(now_ms);
        let end = self
            .rest_end_ms
            .filter(|end| *end > now)
            .ok_or_else(|| ValidationError("Rest already finished.".into()))?;
        let adjusted = end + i64::from(delta_seconds) * 1_000;
        if adjusted <= now {
            self.clear_rest();
            return Ok(());
        }
        require(
            adjusted - now <= i64::from(MAX_REST_SECONDS) * 1_000,
            "Rest cannot exceed 60 minutes.",
        )?;
        if self.rest_start_ms.is_none_or(|start| adjusted <= start) {
            self.rest_start_ms = Some(now);
        }
        self.rest_end_ms = Some(adjusted);
        Ok(())
    }

    pub fn skip_rest(&mut self) {
        self.clear_rest();
    }

    /// Changes a row's rest for this workout; returns its catalog exercise ID.
    /// A running rest keeps its deadline.
    pub fn set_row_rest(&mut self, row_id: &str, seconds: u32) -> Result<String, ValidationError> {
        validate_rest(seconds)?;
        let row = self
            .exercises
            .iter_mut()
            .find(|row| row.id == row_id)
            .ok_or_else(|| ValidationError("The exercise no longer exists.".into()))?;
        row.rest_seconds = seconds;
        Ok(row.exercise_id.clone())
    }

    /// Pauses the workout clock and ends any rest.
    pub fn pause(&mut self, now_ms: i64) -> Result<(), ValidationError> {
        require(
            self.finished_ms.is_none(),
            "Only the active workout can be paused.",
        )?;
        require(!self.is_paused(), "The workout is already paused.")?;
        let start = self.clamp(now_ms);
        self.clear_rest();
        self.pauses.push(Pause {
            start_ms: start,
            end_ms: None,
        });
        Ok(())
    }

    pub fn resume(&mut self, now_ms: i64) -> Result<(), ValidationError> {
        require(self.is_paused(), "The workout isn't paused.")?;
        self.close_pause(now_ms);
        Ok(())
    }

    fn close_pause(&mut self, now_ms: i64) {
        let end = self.clamp(now_ms);
        if let Some(pause) = self
            .pauses
            .last_mut()
            .filter(|pause| pause.end_ms.is_none())
        {
            pause.end_ms = Some(end);
        }
    }

    /// Marks the workout finished at `now`, closing a pause and ending rest.
    pub fn finish_at(&mut self, now_ms: i64) {
        let end = self.clamp(now_ms);
        self.close_pause(end);
        self.clear_rest();
        self.rest_set_id = None;
        self.finished_ms = Some(end);
    }

    pub(crate) fn validate_session(&self) -> Result<(), ValidationError> {
        let mut previous_end = self.started_ms;
        for (index, pause) in self.pauses.iter().enumerate() {
            require(pause.start_ms >= previous_end, "Invalid workout pause.")?;
            match pause.end_ms {
                Some(end) => {
                    require(end >= pause.start_ms, "Invalid workout pause.")?;
                    previous_end = end;
                }
                None => require(
                    index + 1 == self.pauses.len() && self.finished_ms.is_none(),
                    "Only the active workout's last pause can be open.",
                )?,
            }
        }
        if let Some(finished) = self.finished_ms {
            require(previous_end <= finished, "Invalid workout pause.")?;
            require(
                self.rest_set_id.is_none() && self.rest_start_ms.is_none(),
                "A finished workout cannot be resting.",
            )?;
        }
        if self.is_paused() {
            require(
                self.rest_end_ms.is_none(),
                "A paused workout cannot be resting.",
            )?;
        }
        if let Some(start) = self.rest_start_ms {
            require(
                start >= self.started_ms && self.rest_end_ms.is_some_and(|end| start < end),
                "Invalid rest deadline.",
            )?;
        }
        if let Some(id) = &self.rest_set_id {
            require(
                self.exercises
                    .iter()
                    .flat_map(|row| &row.sets)
                    .any(|set| &set.id == id && set.completed),
                "The rest refers to a missing set.",
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{SetKind, WeightUnit, Workout, WorkoutExercise, WorkoutSet, new_id};

    const T0: i64 = 1_700_000_000_000;

    fn workout() -> Workout {
        let mut workout = Workout::empty("Synthetic", T0).expect("workout");
        workout.exercises.push(WorkoutExercise {
            id: new_id(),
            template_id: new_id(),
            exercise_id: "rook:barbell-bench-press".into(),
            name: "Bench press".into(),
            rest_seconds: 90,
            sets: (0..2)
                .map(|_| WorkoutSet {
                    weight_unit: Some(WeightUnit::Kg),
                    ..WorkoutSet::new(60.0, 8, SetKind::Working)
                })
                .collect(),
            note: None,
            measure: Default::default(),
        });
        workout
    }

    fn complete(workout: &mut Workout, index: usize, auto: bool, now: i64) -> String {
        let id = workout.exercises[0].sets[index].id.clone();
        workout.exercises[0].sets[index].completed = true;
        workout.record_completion(&id, true, false, auto, now);
        workout.validate().expect("valid");
        id
    }

    #[test]
    fn completion_starts_rest_unless_auto_start_is_off() {
        let mut workout = workout();
        complete(&mut workout, 0, true, T0 + 1_000);
        assert_eq!(workout.rest_start_ms, Some(T0 + 1_000));
        assert_eq!(workout.rest_end_ms, Some(T0 + 91_000));
        let mut manual = self::workout();
        let id = complete(&mut manual, 0, false, T0 + 1_000);
        assert_eq!(manual.rest_end_ms, None);
        assert_eq!(manual.rest_set_id.as_deref(), Some(id.as_str()));
        manual.start_rest(T0 + 5_000).expect("manual start");
        assert_eq!(manual.rest_end_ms, Some(T0 + 95_000));
        assert!(
            manual.start_rest(T0 + 6_000).is_err(),
            "no restart while resting"
        );
        manual
            .start_rest(T0 + 96_000)
            .expect("a finished rest can start again");
    }

    #[test]
    fn adjustments_shorten_extend_end_and_cap() {
        let mut workout = workout();
        complete(&mut workout, 0, true, T0);
        workout.adjust_rest(15, T0).expect("extend");
        assert_eq!(workout.rest_end_ms, Some(T0 + 105_000));
        workout.adjust_rest(-15, T0).expect("shorten");
        assert_eq!(workout.rest_end_ms, Some(T0 + 90_000));
        workout
            .adjust_rest(-15, T0 + 80_000)
            .expect("shorten past now ends rest");
        assert_eq!(workout.rest_end_ms, None);
        assert_eq!(workout.rest_start_ms, None);
        assert!(
            workout.adjust_rest(15, T0 + 80_000).is_err(),
            "no running rest"
        );
        complete(&mut workout, 1, true, T0 + 100_000);
        assert!(
            workout.adjust_rest(3_600, T0 + 100_000).is_err(),
            "capped at 60 minutes"
        );
        workout.validate().expect("valid");
    }

    #[test]
    fn undoing_only_the_trigger_set_ends_rest() {
        let mut workout = workout();
        let first = complete(&mut workout, 0, true, T0);
        let second = complete(&mut workout, 1, true, T0 + 10_000);
        workout.exercises[0].sets[0].completed = false;
        workout.record_completion(&first, false, true, true, T0 + 11_000);
        assert!(workout.rest_end_ms.is_some(), "an older set keeps the rest");
        workout.exercises[0].sets[1].completed = false;
        workout.record_completion(&second, false, true, true, T0 + 12_000);
        assert_eq!(
            (workout.rest_end_ms, workout.rest_set_id.clone()),
            (None, None)
        );
        workout.validate().expect("valid");
    }

    #[test]
    fn removing_the_trigger_row_ends_rest() {
        let mut workout = workout();
        complete(&mut workout, 0, true, T0);
        let row = workout.exercises[0].id.clone();
        workout.remove_exercise(&row).expect("remove");
        workout.forget_removed_rest_set();
        assert_eq!(
            (workout.rest_end_ms, workout.rest_set_id.clone()),
            (None, None)
        );
        workout.validate().expect("valid");
    }

    #[test]
    fn pauses_end_rest_resume_on_completion_and_leave_duration() {
        let mut workout = workout();
        complete(&mut workout, 0, true, T0 + 60_000);
        workout.pause(T0 + 70_000).expect("pause");
        assert_eq!(workout.rest_end_ms, None, "pausing ends rest");
        assert!(workout.start_rest(T0 + 71_000).is_err());
        assert!(workout.pause(T0 + 71_000).is_err());
        workout.validate().expect("paused is valid");
        assert_eq!(
            workout.active_ms(T0 + 100_000),
            70_000,
            "clock stops while paused"
        );
        complete(&mut workout, 1, true, T0 + 130_000);
        assert!(!workout.is_paused(), "completing a set resumes");
        assert_eq!(workout.active_ms(T0 + 140_000), 80_000);
        workout.pause(T0 + 150_000).expect("pause");
        workout.finish_at(T0 + 200_000);
        workout.validate().expect("finished while paused");
        assert_eq!(workout.paused_ms(T0 + 999_000), 110_000);
        assert_eq!(workout.active_ms(T0 + 999_000), 90_000);
    }

    #[test]
    fn a_clock_set_backwards_never_breaks_the_record() {
        let mut workout = workout();
        complete(&mut workout, 0, true, T0 + 60_000);
        workout
            .pause(T0 + 10_000)
            .expect("pause before the rest start");
        workout.resume(T0).expect("resume before the pause");
        complete(&mut workout, 1, true, T0 - 50_000);
        workout.adjust_rest(-15, T0 - 50_000).expect("adjust");
        workout.validate().expect("valid");
        workout.finish_at(T0 - 90_000);
        workout.validate().expect("finish is valid");
        assert!(workout.finished_ms >= Some(workout.started_ms));
    }

    #[test]
    fn validation_rejects_bad_pauses() {
        let mut workout = workout();
        workout.pauses = vec![
            crate::Pause {
                start_ms: T0 + 10,
                end_ms: None,
            },
            crate::Pause {
                start_ms: T0 + 20,
                end_ms: Some(T0 + 30),
            },
        ];
        assert!(
            workout.validate().is_err(),
            "only the last pause may be open"
        );
        workout.pauses = vec![
            crate::Pause {
                start_ms: T0 + 10,
                end_ms: Some(T0 + 40),
            },
            crate::Pause {
                start_ms: T0 + 20,
                end_ms: Some(T0 + 30),
            },
        ];
        assert!(workout.validate().is_err(), "pauses cannot overlap");
        workout.pauses = vec![crate::Pause {
            start_ms: T0 - 1,
            end_ms: Some(T0),
        }];
        assert!(
            workout.validate().is_err(),
            "pauses start after the workout"
        );
        workout.pauses = vec![crate::Pause {
            start_ms: T0 + 1,
            end_ms: None,
        }];
        workout.rest_end_ms = Some(T0 + 50);
        assert!(workout.validate().is_err(), "a paused workout cannot rest");
    }
}
