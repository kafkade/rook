import Foundation
import XCTest
@testable import RookKit

final class EngineTests: XCTestCase {
    func testTypedBindingsPersistAndRestoreAnActiveWorkout() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-bindings-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let engine = try RookEngine(
            path: directory.appendingPathComponent("original.sqlite").path,
            key: Data(repeating: 7, count: 32)
        )
        let plan = ExerciseDraft(
            id: nil, exerciseId: nil, name: "Synthetic press", sets: 3, reps: 8,
            weightKg: 60, restSeconds: 90, measure: .weightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil
        )
        let routine = try XCTUnwrap(engine.saveRoutine(id: nil, name: "Synthetic routine", exercises: [plan]).routines.first)
        let shared = try engine.saveRoutine(id: nil, name: "Synthetic second", exercises: [
            ExerciseDraft(id: nil, exerciseId: nil, name: " synthetic PRESS ", sets: 1, reps: 5, weightKg: 20, restSeconds: 0, measure: .weightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil)
        ])
        let userExercises = shared.exercises.filter { !$0.bundled }
        let exercise = try XCTUnwrap(userExercises.first)
        XCTAssertEqual(userExercises.count, 1)
        XCTAssertEqual(exercise.name, "Synthetic press")
        XCTAssertEqual(exercise.measure, .weightReps)
        XCTAssertNil(exercise.equipment)
        XCTAssertTrue(exercise.primaryMuscles.isEmpty)
        XCTAssertEqual(Set(shared.routines.map { $0.exercises[0].exerciseId }), [exercise.id])
        XCTAssertEqual(routine.exercises.first?.name, "Synthetic press")
        XCTAssertGreaterThanOrEqual(shared.exercises.filter(\.bundled).count, 150)
        let found = try searchExercises(
            exercises: shared.exercises, query: "ohp", muscle: .frontDelts, equipment: .barbell
        )
        XCTAssertEqual(found.map(\.id), ["rook:overhead-press"])
        let carry = try searchExercises(
            exercises: shared.exercises, query: "farmer's carry", muscle: nil, equipment: nil
        ).first { $0.id == "rook:farmers-carry" }
        XCTAssertEqual(carry?.defaultDistanceUnit, .m, "Search keeps the library's distance unit")
        XCTAssertTrue(try searchExercises(
            exercises: shared.exercises, query: "synthetic", muscle: nil, equipment: nil
        ).contains { $0.id == exercise.id && !$0.bundled })
        let library = try engine.saveRoutine(id: nil, name: "Synthetic library", exercises: [
            ExerciseDraft(
                id: nil, exerciseId: "rook:overhead-press", name: "Overhead press",
                sets: 1, reps: 5, weightKg: 40, restSeconds: 60, measure: .weightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil
            )
        ])
        XCTAssertEqual(library.exercises.filter { !$0.bundled }.count, 1)
        XCTAssertEqual(
            library.routines.first { $0.name == "Synthetic library" }?.exercises.first?.exerciseId,
            "rook:overhead-press"
        )
        let created = try engine.createExercise(input: ExerciseInput(
            name: "Synthetic sled", measure: .weightReps, equipment: .other, primaryMuscles: [.quads], secondaryMuscles: [.glutes]
        ))
        XCTAssertEqual(created.snapshot.exercises.first { $0.id == created.exerciseId }?.equipment, .other)
        XCTAssertThrowsError(try engine.createExercise(input: ExerciseInput(
            name: " synthetic SLED ", measure: .weightReps, equipment: nil, primaryMuscles: [], secondaryMuscles: []
        )))
        XCTAssertThrowsError(try engine.updateExercise(id: "rook:overhead-press", input: ExerciseInput(
            name: "Mine", measure: .weightReps, equipment: nil, primaryMuscles: [], secondaryMuscles: []
        )))
        let archived = try engine.setExerciseArchived(id: created.exerciseId, archived: true)
        XCTAssertEqual(archived.exercises.first { $0.id == created.exerciseId }?.archived, true)
        _ = try engine.setExerciseArchived(id: created.exerciseId, archived: false)
        let preview = try engine.mergePreview(sourceIds: [created.exerciseId], targetId: exercise.id)
        XCTAssertEqual(preview.sourceNames, ["Synthetic sled"])
        XCTAssertEqual(preview.sources.sessions, 0)
        XCTAssertThrowsError(try engine.mergeExercises(sourceIds: [created.exerciseId], targetId: exercise.id, fingerprint: "stale"))
        let merged = try engine.mergeExercises(sourceIds: [created.exerciseId], targetId: exercise.id, fingerprint: preview.fingerprint)
        XCTAssertFalse(merged.exercises.contains { $0.id == created.exerciseId })
        let active = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active)
        XCTAssertEqual(active.exercises.first?.exerciseId, exercise.id)
        let set = try XCTUnwrap(active.exercises.first?.sets.first)
        XCTAssertEqual(set.kind, .working)
        XCTAssertEqual(try engine.updateSettings(unit: .kg, restAlerts: false, effortScale: .rpe).effortScale, .rpe)
        _ = try engine.setSetKind(setId: set.id, kind: .warmup)
        _ = try engine.setSetEffort(setId: set.id, effort: .rpe(value: 7.5))
        XCTAssertThrowsError(try engine.setSetEffort(setId: set.id, effort: .rir(value: 11)))
        XCTAssertThrowsError(try engine.setSetNote(setId: set.id, note: String(repeating: "x", count: Int(noteLimits().set) + 1)))
        _ = try engine.setSetNote(setId: set.id, note: " Synthetic grip ")
        _ = try engine.setExerciseNote(workoutExerciseId: try XCTUnwrap(active.exercises.first).id, note: "Synthetic cue")
        let noted = try engine.setWorkoutNote(note: "Synthetic session")
        let detailed = try XCTUnwrap(noted.active?.exercises.first?.sets.first)
        XCTAssertEqual(detailed.kind, .warmup)
        XCTAssertEqual(detailed.effort, .rpe(value: 7.5))
        XCTAssertEqual(detailed.note, "Synthetic grip")
        XCTAssertEqual(noted.active?.exercises.first?.note, "Synthetic cue")
        XCTAssertEqual(noted.active?.note, "Synthetic session")
        _ = try engine.setSetKind(setId: set.id, kind: .working)
        let logged = try engine.updateSet(setId: set.id, patch: SetPatch(reps: 8, seconds: nil, load: .set(value: 135, unit: .lb), distance: nil), completed: true)
        XCTAssertEqual(logged.active?.completedSets, 1)
        let loggedSet = try XCTUnwrap(logged.active?.exercises.first?.sets.first)
        XCTAssertEqual(loggedSet.weightUnit, .lb)
        XCTAssertEqual(displayLoad(weightKg: loggedSet.weightKg, unit: .lb), 135, "entered units read back exactly")
        XCTAssertEqual(try parseDuration(text: "1:30"), 90)
        XCTAssertEqual(formatDuration(seconds: 3900), "1:05:00")
        XCTAssertThrowsError(try parseDuration(text: "1:75"))
        XCTAssertThrowsError(try engine.updateSet(
            setId: set.id, patch: SetPatch(reps: nil, seconds: 60, load: nil, distance: nil), completed: nil
        ), "weight × reps sets reject time")
        XCTAssertEqual(logged.usage.first { $0.exerciseId == exercise.id }?.inActiveWorkout, true)
        XCTAssertNotNil(logged.active?.restEndMs)
        let backup = try engine.exportBackup(passphrase: "synthetic binding backup phrase")
        let receipt = UUID().uuidString.lowercased()
        let recovered = try RookEngine.createRestoredWithId(
            path: directory.appendingPathComponent("recovered.sqlite").path,
            key: Data(repeating: 9, count: 32),
            ciphertext: backup,
            passphrase: "synthetic binding backup phrase",
            operationId: receipt
        )
        XCTAssertEqual(try recovered.readSnapshot().active?.id, active.id)
        XCTAssertEqual(try recovered.readSnapshot().active?.completedSets, 1)
        XCTAssertEqual(try recovered.restoreReceipt(), receipt)
        XCTAssertTrue(try recovered.matchesBackup(ciphertext: backup, passphrase: "synthetic binding backup phrase"))
        XCTAssertEqual(try displayWeight(weightKg: 61.23496995, unit: .lb), 135, accuracy: 0.000001)
        try recovered.close()
        let reopened = try RookEngine.openExisting(
            path: directory.appendingPathComponent("recovered.sqlite").path, key: Data(repeating: 9, count: 32)
        )
        XCTAssertEqual(try reopened.restoreReceipt(), receipt)
        try reopened.close()
        XCTAssertThrowsError(try RookEngine.openExisting(
            path: directory.appendingPathComponent("missing.sqlite").path, key: Data(repeating: 9, count: 32)
        ))
        XCTAssertFalse(FileManager.default.fileExists(atPath: directory.appendingPathComponent("missing.sqlite").path))
        try engine.close()
        XCTAssertThrowsError(try engine.readSnapshot())
    }
}
