//! Backup reminders (specs/015-backup-reminders, research R2 and R3): which finished workouts are
//! waiting for a backup, and when a reminder is due. Pure rules; the app keeps the device record,
//! picks the time of day, and schedules the notifications.

use std::collections::HashMap;

use crate::Archive;

const DAY_MS: i64 = 86_400_000;

/// How often the lifter wants to be reminded (data-model.md "Cadence").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupCadence {
    Weekly,
    Fortnightly,
    Monthly,
}

impl BackupCadence {
    pub fn days(self) -> i64 {
        match self {
            Self::Weekly => 7,
            Self::Fortnightly => 14,
            Self::Monthly => 30,
        }
    }
}

/// Finished workouts that arrived after `since_ms`: an imported workout when its import was
/// confirmed, any other when it finished. The workout in progress never counts, and editing a
/// workout doesn't move it. With no backup (`None`), every finished workout counts (research R2).
pub fn workouts_since(archive: &Archive, since_ms: Option<i64>) -> u32 {
    let imported: HashMap<&str, i64> = archive
        .imports
        .iter()
        .map(|batch| (batch.id.as_str(), batch.imported_ms))
        .collect();
    let count = archive
        .workouts
        .iter()
        .filter(|workout| {
            let Some(finished) = workout.finished_ms else {
                return false;
            };
            let Some(since) = since_ms else {
                return true;
            };
            let arrived = workout
                .import_batch
                .as_deref()
                .and_then(|id| imported.get(id).copied())
                .unwrap_or(finished);
            arrived > since
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// When a reminder may first be due: nothing when no workout is waiting, else a cadence after
/// the anchor (the last backup, or when reminders were turned on), and never before now
/// (research R3). The app moves it to its time of day.
pub fn backup_reminder_due(
    anchor_ms: i64,
    cadence: BackupCadence,
    waiting: u32,
    now_ms: i64,
) -> Option<i64> {
    if waiting == 0 {
        return None;
    }
    Some(
        anchor_ms
            .saturating_add(cadence.days().saturating_mul(DAY_MS))
            .max(now_ms),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ARCHIVE_VERSION, Archive, ImportBatch, ImportSource, RoutineLayout, Settings, Workout,
    };

    const DAY: i64 = 86_400_000;
    const BACKUP: i64 = 1_767_225_600_000;

    fn workout(finished_ms: Option<i64>, batch: Option<&str>) -> Workout {
        Workout {
            id: crate::new_id(),
            routine_id: None,
            routine_name: "Synthetic".into(),
            started_ms: finished_ms.unwrap_or(BACKUP) - 3_600_000,
            finished_ms,
            rest_end_ms: None,
            rest_start_ms: None,
            rest_set_id: None,
            pauses: Vec::new(),
            exercises: Vec::new(),
            note: None,
            edited_ms: None,
            import_batch: batch.map(Into::into),
        }
    }

    fn archive(workouts: Vec<Workout>, imports: Vec<ImportBatch>) -> Archive {
        Archive {
            version: ARCHIVE_VERSION,
            settings: Settings::default(),
            exercises: Vec::new(),
            routines: Vec::new(),
            workouts,
            layout: RoutineLayout::default(),
            imports,
        }
    }

    fn batch(id: &str, imported_ms: i64) -> ImportBatch {
        ImportBatch {
            id: id.into(),
            source: ImportSource::Strong,
            imported_ms,
            workouts: Vec::new(),
        }
    }

    #[test]
    fn workouts_since_count_finished_workouts_by_when_they_arrived() {
        let mut edited = workout(Some(BACKUP - DAY), None);
        edited.edited_ms = Some(BACKUP + DAY);
        let library = archive(
            vec![
                workout(Some(BACKUP - DAY), None),
                workout(Some(BACKUP + DAY), None),
                workout(Some(BACKUP + 2 * DAY), None),
                workout(None, None),
                edited,
                workout(Some(BACKUP - 400 * DAY), Some("late")),
                workout(Some(BACKUP - 400 * DAY), Some("early")),
            ],
            vec![batch("late", BACKUP + DAY), batch("early", BACKUP - DAY)],
        );
        assert_eq!(
            workouts_since(&library, Some(BACKUP)),
            3,
            "two logged after the backup and one imported after it; not the one in progress, \
             an edit, or an import from before"
        );
        assert_eq!(
            workouts_since(&library, None),
            6,
            "every finished workout without a backup"
        );
        assert_eq!(workouts_since(&archive(Vec::new(), Vec::new()), None), 0);
    }

    #[test]
    fn a_reminder_is_due_a_cadence_after_the_anchor_only_with_workouts_waiting() {
        for (cadence, days) in [
            (BackupCadence::Weekly, 7),
            (BackupCadence::Fortnightly, 14),
            (BackupCadence::Monthly, 30),
        ] {
            assert_eq!(cadence.days(), days);
            assert_eq!(backup_reminder_due(BACKUP, cadence, 0, BACKUP), None);
            assert_eq!(
                backup_reminder_due(BACKUP, cadence, 2, BACKUP + DAY),
                Some(BACKUP + days * DAY)
            );
            let late = BACKUP + (days + 5) * DAY;
            assert_eq!(
                backup_reminder_due(BACKUP, cadence, 1, late),
                Some(late),
                "never before now"
            );
        }
    }
}
