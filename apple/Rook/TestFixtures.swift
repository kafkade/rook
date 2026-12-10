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

    private static func custom(_ name: String) -> ExerciseInput {
        ExerciseInput(name: name, measure: .weightReps, equipment: nil, primaryMuscles: [], secondaryMuscles: [])
    }
}
#endif
