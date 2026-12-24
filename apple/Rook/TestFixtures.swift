#if DEBUG
import Foundation
import RookKit

/// Synthetic data that UI tests seed into a new isolated `ROOK_TEST_ID` store
/// with `ROOK_FIXTURE=<name>`, so tests that only need data present skip the
/// slow UI setup. Fixtures go through the Rust engine, so they follow the
/// current schema and validation. Debug builds only; never personal data.
enum TestFixture: String {
    /// One custom exercise, for flows that pick and merge it.
    case customExercise = "custom-exercise"
    /// A routine using a custom exercise and one finished workout that performed it.
    case customExerciseHistory = "custom-exercise-history"
    /// A routine with a duration exercise and a bodyweight exercise from the library.
    case measuresRoutine = "measures-routine"
    /// The example routine with RPE effort tracking turned on.
    case exampleWithRPE = "example-rpe"
    /// An active workout started empty with two library exercises and one finished set.
    case emptyStartedWorkout = "empty-started-workout"
    /// Two custom exercises, so a routine entry can link one and merge it into the other.
    /// Their names sort first, so pickers show them without a search.
    case editorMerge = "editor-merge"
    /// The example routine started with its first set completed, so rest is running.
    case restingWorkout = "resting-workout"
    /// One finished, never-edited workout with a mistyped 1000 kg × 5 squat set
    /// and a 60 kg × 8 thruster set, for correcting and deleting history.
    case historyCorrection = "history-correction"
    /// The same workout after a saved edit set it to start six hours ago and
    /// finish five hours later, for timing edits.
    case historyLongSession = "history-long-session"
    /// An active barbell back squat: a completed 60 kg warm-up and 140 kg set,
    /// then 140 kg, 141 kg (which the default plates can't make), and a set
    /// with no weight yet, with a 15 kg Technique bar added to the kg
    /// inventory. For the plate calculator.
    case plates = "plates"
    /// A workout started from the routine "Squat day": barbell back squat,
    /// three 140 kg × 5 sets, none completed. For the warm-up generator.
    case warmupWorkout = "warmup-workout"
    /// A finished baseline back squat session (140 kg × 5 and 100 kg × 12), then a
    /// workout from the same routine with 140 × 5 and 145 × 5 not completed. For records.
    case recordsHistory = "records-history"

    static func seed(named name: String, into engine: RookEngine) throws {
        guard let fixture = TestFixture(rawValue: name) else {
            throw StorageFailure.message("Unknown UI-test fixture.")
        }
        try fixture.seed(into: engine)
    }

    private func seed(into engine: RookEngine) throws {
        switch self {
        case .customExercise:
            _ = try engine.createExercise(input: Self.custom("Synthetic curl new"))
        case .editorMerge:
            _ = try engine.createExercise(input: Self.custom("0 Synthetic curl old"))
            _ = try engine.createExercise(input: Self.custom("0 Synthetic curl new"))
        case .restingWorkout:
            let routines = try engine.saveRoutine(id: nil, name: RookModel.exampleName, exercises: RookModel.exampleExercises).routines
            guard let routine = routines.first,
                  let set = try engine.startWorkout(routineId: routine.id).active?.exercises.first?.sets.first else {
                throw StorageFailure.message("The resting fixture did not start a workout.")
            }
            _ = try engine.setCompleted(setId: set.id, completed: true)
        case .customExerciseHistory:
            let created = try engine.createExercise(input: Self.custom("Synthetic sled"))
            let routines = try engine.saveRoutine(id: nil, name: "Synthetic tidy", exercises: [
                ExerciseDraft(
                    id: nil, exerciseId: created.exerciseId, name: "Synthetic sled",
                    sets: 1, reps: 8, weightKg: 40, restSeconds: 90
                )
            ]).routines
            guard let routine = routines.first,
                  let set = try engine.startWorkout(routineId: routine.id).active?.exercises.first?.sets.first else {
                throw StorageFailure.message("The history fixture did not start a workout.")
            }
            _ = try engine.setCompleted(setId: set.id, completed: true)
            _ = try engine.finishWorkout()
        case .plates:
            try Self.platesWorkout(in: engine)
        case .historyCorrection:
            _ = try Self.correctionWorkout(in: engine)
        case .historyLongSession:
            let id = try Self.correctionWorkout(in: engine)
            let edit = try engine.beginHistoryEdit(workoutId: id)
            let started = Int64(Date.now.addingTimeInterval(-6 * 3_600).timeIntervalSince1970 * 1000)
            _ = try edit.setTiming(startedMs: started, finishedMs: started + 5 * 3_600_000, pauses: [])
            _ = try engine.saveHistoryEdit(edit: edit)
        case .measuresRoutine:
            _ = try engine.saveRoutine(id: nil, name: "Synthetic measures", exercises: [
                ExerciseDraft(
                    id: nil, exerciseId: "rook:plank", name: "Plank", sets: 1, reps: 0, weightKg: 0, restSeconds: 90,
                    measure: .duration, targetSeconds: 60, targetDistance: nil, distanceUnit: nil
                ),
                ExerciseDraft(
                    id: nil, exerciseId: "rook:pull-up", name: "Pull-up", sets: 1, reps: 8, weightKg: 0, restSeconds: 90,
                    measure: .bodyweightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil
                )
            ])
        case .exampleWithRPE:
            _ = try engine.updatePreferences(patch: PreferencesPatch(effortScale: .rpe))
            _ = try engine.saveRoutine(id: nil, name: RookModel.exampleName, exercises: RookModel.exampleExercises)
        case .warmupWorkout:
            let routines = try engine.saveRoutine(id: nil, name: "Squat day", exercises: [
                ExerciseDraft(
                    id: nil, exerciseId: "rook:barbell-back-squat", name: "Barbell back squat",
                    sets: 3, reps: 5, weightKg: 140, restSeconds: 120
                )
            ]).routines
            guard let routine = routines.first else {
                throw StorageFailure.message("The warm-up fixture has no routine.")
            }
            _ = try engine.startWorkout(routineId: routine.id)
        case .recordsHistory:
            let routines = try engine.saveRoutine(id: nil, name: "Squat day", exercises: [
                ExerciseDraft(
                    id: nil, exerciseId: "rook:barbell-back-squat", name: "Barbell back squat",
                    sets: 2, reps: 5, weightKg: 140, restSeconds: 120
                )
            ]).routines
            guard let routine = routines.first,
                  let baseline = try engine.startWorkout(routineId: routine.id).active?.exercises.first,
                  baseline.sets.count == 2 else {
                throw StorageFailure.message("The records fixture did not start a workout.")
            }
            _ = try engine.updateSet(setId: baseline.sets[0].id, patch: .weight(140, unit: .kg, reps: 5), completed: true)
            _ = try engine.updateSet(setId: baseline.sets[1].id, patch: .weight(100, unit: .kg, reps: 12), completed: true)
            _ = try engine.skipRest()
            _ = try engine.finishWorkout()
            // A distinct start time keeps the record order independent of IDs.
            Thread.sleep(forTimeInterval: 0.01)
            guard let today = try engine.startWorkout(routineId: routine.id).active?.exercises.first,
                  today.sets.count == 2 else {
                throw StorageFailure.message("The records fixture did not start today's workout.")
            }
            _ = try engine.updateSet(setId: today.sets[0].id, patch: .weight(140, unit: .kg, reps: 5), completed: false)
            _ = try engine.updateSet(setId: today.sets[1].id, patch: .weight(145, unit: .kg, reps: 5), completed: false)
        case .emptyStartedWorkout:
            _ = try engine.startEmptyWorkout(name: "Evening workout")
            _ = try engine.addWorkoutExercise(exerciseId: "rook:barbell-bench-press")
            guard let press = try engine.addWorkoutExercise(exerciseId: "rook:plank").active?.exercises.first,
                  let set = press.sets.first else {
                throw StorageFailure.message("The empty-started fixture has no set.")
            }
            _ = try engine.addSet(exerciseId: press.id)
            _ = try engine.updateSet(
                setId: set.id,
                patch: SetPatch(reps: 8, seconds: nil, load: .set(value: 60, unit: .kg), distance: nil),
                completed: true
            )
            _ = try engine.skipRest()
        }
    }

    static let techniqueBarID = "6f1c2a7e-3b4d-4e5f-8a9b-0c1d2e3f4a5b"

    private static func platesWorkout(in engine: RookEngine) throws {
        var inventory = defaultPlateSettings().kg
        inventory.bars.append(Bar(id: techniqueBarID, name: "Technique bar", weight: 15))
        _ = try engine.replacePlateInventory(unit: .kg, inventory: inventory)
        _ = try engine.startEmptyWorkout(name: "Leg day")
        guard let squat = try engine.addWorkoutExercise(exerciseId: "rook:barbell-back-squat").active?.exercises.first else {
            throw StorageFailure.message("The plates fixture has no exercise.")
        }
        for _ in 0..<4 { _ = try engine.addSet(exerciseId: squat.id) }
        guard let sets = try engine.readSnapshot().active?.exercises.first?.sets, sets.count == 5 else {
            throw StorageFailure.message("The plates fixture has the wrong sets.")
        }
        for (set, (kg, completed)) in zip(sets, [(60.0, true), (140, true), (140, false), (141, false)]) {
            _ = try engine.updateSet(setId: set.id, patch: .weight(kg, unit: .kg, reps: 5), completed: completed)
        }
        _ = try engine.setSetKind(setId: sets[0].id, kind: .warmup)
        _ = try engine.skipRest()
    }

    /// Finishes the correction workout and returns its ID.
    private static func correctionWorkout(in engine: RookEngine) throws -> String {
        let routines = try engine.saveRoutine(id: nil, name: "Synthetic correction", exercises: [
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic squat", sets: 1, reps: 5, weightKg: 100, restSeconds: 90),
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic thruster", sets: 1, reps: 8, weightKg: 60, restSeconds: 90)
        ]).routines
        guard let routine = routines.first,
              let rows = try engine.startWorkout(routineId: routine.id).active?.exercises,
              rows.count == 2, let squat = rows[0].sets.first, let thruster = rows[1].sets.first else {
            throw StorageFailure.message("The correction fixture did not start a workout.")
        }
        _ = try engine.updateSet(setId: squat.id, patch: .weight(1000, unit: .kg, reps: 5), completed: true)
        _ = try engine.updateSet(setId: thruster.id, patch: .weight(60, unit: .kg, reps: 8), completed: true)
        _ = try engine.skipRest()
        guard let workout = try engine.finishWorkout().history.first else {
            throw StorageFailure.message("The correction fixture did not finish.")
        }
        return workout.id
    }

    private static func custom(_ name: String) -> ExerciseInput {
        ExerciseInput(name: name, measure: .weightReps, equipment: nil, primaryMuscles: [], secondaryMuscles: [])
    }
}
#endif
