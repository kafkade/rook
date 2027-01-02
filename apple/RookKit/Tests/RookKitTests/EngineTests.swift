import Foundation
import XCTest
@testable import RookKit

final class EngineTests: XCTestCase {
    func testDeviceKeyComesFromTheSharedCode() throws {
        let first = try newDeviceKey()
        let second = try newDeviceKey()
        XCTAssertEqual(first.count, 32)
        XCTAssertNotEqual(first, second)
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-key-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let path = directory.appendingPathComponent("rook.sqlite").path
        XCTAssertThrowsError(try RookEngine.create(path: path, key: Data(repeating: 1, count: 31)))
        XCTAssertFalse(FileManager.default.fileExists(atPath: path), "a short key touches no file")
        try RookEngine.create(path: path, key: first).close()
        XCTAssertTrue(FileManager.default.fileExists(atPath: path + ".kchk"))
        let reopened = try RookEngine.open(path: path, key: first)
        XCTAssertFalse(reopened.journalRepaired())
        try reopened.close()
    }

    func testTypedBindingsPersistAndRestoreAnActiveWorkout() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-bindings-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let engine = try RookEngine.create(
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
        XCTAssertEqual(try engine.updatePreferences(patch: PreferencesPatch(unit: .kg, restAlerts: false, effortScale: .rpe)).effortScale, .rpe)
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
        let reopened = try RookEngine.open(
            path: directory.appendingPathComponent("recovered.sqlite").path, key: Data(repeating: 9, count: 32)
        )
        XCTAssertEqual(try reopened.restoreReceipt(), receipt)
        try reopened.close()
        XCTAssertThrowsError(try RookEngine.open(
            path: directory.appendingPathComponent("missing.sqlite").path, key: Data(repeating: 9, count: 32)
        )) { error in
            guard case RookError.Library(refusal: .notFound, message: _) = error else {
                return XCTFail("Expected the shared not-found refusal, got \(error)")
            }
        }
        XCTAssertFalse(FileManager.default.fileExists(atPath: directory.appendingPathComponent("missing.sqlite").path))
        try engine.close()
        XCTAssertThrowsError(try engine.readSnapshot())
    }

    func testEmptyWorkoutsAreEditedLiveAndSavedAsRoutinesWithoutChangingHistory() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-adhoc-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let path = directory.appendingPathComponent("adhoc.sqlite").path
        let key = Data(repeating: 11, count: 32)
        let engine = try RookEngine.create(path: path, key: key)
        let empty = try XCTUnwrap(engine.startEmptyWorkout(name: "Evening workout").active)
        XCTAssertNil(empty.routineId)
        XCTAssertTrue(empty.exercises.isEmpty)
        XCTAssertThrowsError(try engine.finishWorkout())
        _ = try engine.addWorkoutExercise(exerciseId: "rook:barbell-bench-press")
        let added = try XCTUnwrap(engine.addWorkoutExercise(exerciseId: "rook:plank").active)
        XCTAssertEqual(added.exercises.map(\.exerciseId), ["rook:barbell-bench-press", "rook:plank"])
        XCTAssertEqual(added.exercises[1].measure, .duration)
        let moved = try XCTUnwrap(engine.moveWorkoutExercise(workoutExerciseId: added.exercises[1].id, toIndex: 0).active)
        XCTAssertEqual(moved.exercises.map(\.exerciseId), ["rook:plank", "rook:barbell-bench-press"])
        let press = moved.exercises[1]
        let twoSets = try XCTUnwrap(engine.addSet(exerciseId: press.id).active?.exercises[1].sets)
        let reordered = try XCTUnwrap(engine.moveSet(setId: twoSets[1].id, toIndex: 0).active?.exercises[1].sets)
        XCTAssertEqual(reordered.map(\.id), [twoSets[1].id, twoSets[0].id])
        XCTAssertThrowsError(try engine.moveSet(setId: twoSets[1].id, toIndex: 2))
        _ = try engine.updateSet(
            setId: twoSets[1].id,
            patch: SetPatch(reps: 5, seconds: nil, load: .set(value: 80, unit: .kg), distance: nil),
            completed: true
        )
        _ = try engine.removeWorkoutExercise(workoutExerciseId: moved.exercises[0].id)
        try engine.close()
        let reopened = try RookEngine.open(path: path, key: key)
        let recovered = try XCTUnwrap(reopened.readSnapshot().active)
        XCTAssertEqual(recovered.exercises.map(\.exerciseId), ["rook:barbell-bench-press"])
        XCTAssertEqual(recovered.exercises[0].sets.first?.completed, true)
        let finished = try XCTUnwrap(reopened.finishWorkout().history.first)
        XCTAssertEqual(finished.routineName, "Evening workout")
        let saved = try reopened.saveWorkoutAsRoutine(workoutId: finished.id, name: "Synthetic push")
        let routine = try XCTUnwrap(saved.routines.first { $0.name == "Synthetic push" })
        XCTAssertEqual(routine.exercises.map(\.exerciseId), ["rook:barbell-bench-press"])
        XCTAssertEqual(routine.exercises.first?.sets, 1)
        XCTAssertEqual(saved.history.first?.routineName, "Evening workout")
        XCTAssertNil(saved.history.first?.routineId)
        try reopened.close()
    }

    func testCompletedWorkoutsAreEditedThroughTheBindingsAndStaleEditsConflict() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-history-edit-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let path = directory.appendingPathComponent("history.sqlite").path
        let key = Data(repeating: 13, count: 32)
        let engine = try RookEngine.create(path: path, key: key)
        let routine = try XCTUnwrap(engine.saveRoutine(id: nil, name: "Synthetic history", exercises: [
            ExerciseDraft(
                id: nil, exerciseId: nil, name: "Synthetic squat", sets: 2, reps: 5, weightKg: 100, restSeconds: 90,
                measure: .weightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil
            )
        ]).routines.first)
        let sets = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active?.exercises.first?.sets)
        _ = try engine.updateSet(setId: sets[0].id, patch: SetPatch(reps: 5, seconds: nil, load: .set(value: 1000, unit: .kg), distance: nil), completed: true)
        _ = try engine.updateSet(setId: sets[1].id, patch: SetPatch(reps: 5, seconds: nil, load: .set(value: 100, unit: .kg), distance: nil), completed: true)
        let finished = try XCTUnwrap(engine.finishWorkout().history.first)
        XCTAssertNil(finished.editedMs)
        XCTAssertThrowsError(try engine.beginHistoryEdit(workoutId: "missing"))

        let edit = try engine.beginHistoryEdit(workoutId: finished.id)
        XCTAssertFalse(try edit.isChanged())
        var draft = try edit.updateSet(setId: sets[0].id, patch: SetPatch(reps: 5, seconds: nil, load: .set(value: 100, unit: .kg), distance: nil))
        XCTAssertEqual(draft.exercises[0].sets[0].weightKg, 100)
        XCTAssertThrowsError(try edit.updateSet(
            setId: sets[0].id, patch: SetPatch(reps: 0, seconds: nil, load: nil, distance: nil)
        ), "Invalid values are rejected like logging")
        XCTAssertThrowsError(try edit.setTiming(
            startedMs: finished.startedMs, finishedMs: finished.startedMs - 60_000, pauses: []
        )) { error in
            XCTAssertEqual(error.localizedDescription, "The finish time must be after the start time.", "People see the message, not the error type")
        }
        draft = try edit.addExercise(exerciseId: "rook:barbell-bench-press")
        XCTAssertEqual(draft.exercises.map(\.exerciseId).last, "rook:barbell-bench-press")
        XCTAssertTrue(draft.exercises.last?.sets.allSatisfy(\.completed) ?? false)
        draft = try edit.removeSet(setId: sets[1].id)
        XCTAssertEqual(draft.exercises[0].sets.count, 1)
        XCTAssertTrue(try edit.isChanged())

        let saved = try XCTUnwrap(engine.saveHistoryEdit(edit: edit).history.first)
        XCTAssertEqual(saved.exercises[0].sets.map(\.weightKg), [100])
        XCTAssertEqual(saved.exercises.count, 2)
        XCTAssertNotNil(saved.editedMs)
        XCTAssertEqual(saved.routineId, routine.id)

        let stale = try engine.beginHistoryEdit(workoutId: finished.id)
        _ = try stale.setKind(setId: sets[0].id, kind: .drop)
        _ = try engine.deleteWorkout(id: finished.id)
        XCTAssertThrowsError(try engine.saveHistoryEdit(edit: stale)) { error in
            guard case RookError.Conflict = error else { return XCTFail("Expected a conflict, got \(error)") }
        }
        try engine.close()
        let reopened = try RookEngine.open(path: path, key: key)
        XCTAssertTrue(try reopened.readSnapshot().history.isEmpty, "The delete stands and the stale edit changed nothing")
    }

    func testPlateCalculatorAndInventoriesWorkThroughTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-plates-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("plates.sqlite").path,
            key: Data(repeating: 9, count: 32)
        )
        let defaults = defaultPlateSettings()
        let snapshot = try engine.readSnapshot()
        XCTAssertEqual(snapshot.plates, defaults)

        let loading = try plateLoading(target: 140, barWeight: 20, plates: defaults.kg.plates)
        XCTAssertEqual(loading.outcome, .reachable(perSide: [25, 25, 10]))
        let missing = try plateLoading(target: 141, barWeight: 20, plates: defaults.kg.plates)
        guard case .unreachable(.noCombination, let below, let above) = missing.outcome else {
            return XCTFail("141 kg should be unreachable")
        }
        XCTAssertEqual(below?.total, 140)
        XCTAssertEqual(above?.total, 142.5)
        XCTAssertThrowsError(try plateLoading(target: -1, barWeight: 20, plates: defaults.kg.plates))

        XCTAssertTrue(offersPlateCalculator(measure: .weightReps, equipment: .barbell))
        XCTAssertTrue(offersPlateCalculator(measure: .weightReps, equipment: .smithMachine))
        XCTAssertFalse(offersPlateCalculator(measure: .weightReps, equipment: .dumbbell))
        XCTAssertFalse(offersPlateCalculator(measure: .weightReps, equipment: nil))
        XCTAssertFalse(offersPlateCalculator(measure: .bodyweightReps, equipment: .barbell))

        let technique = Bar(id: UUID().uuidString.lowercased(), name: "Technique bar", weight: 15)
        var inventory = defaults.kg
        inventory.bars.append(technique)
        var changed = try engine.replacePlateInventory(unit: .kg, inventory: inventory)
        XCTAssertEqual(changed.plates.kg.bars.count, 2)
        changed = try engine.chooseExerciseBar(exerciseId: "rook:barbell-back-squat", unit: .kg, barId: technique.id)
        XCTAssertEqual(try plateBar(plates: changed.plates, exerciseId: "rook:barbell-back-squat", unit: .kg), technique)
        XCTAssertEqual(try plateBar(plates: changed.plates, exerciseId: "rook:barbell-bench-press", unit: .kg).weight, 20)
        XCTAssertEqual(changed.plates.lb, defaults.lb)

        var invalid = inventory
        invalid.plates[0].weight = 1.125
        XCTAssertThrowsError(try engine.replacePlateInventory(unit: .kg, inventory: invalid)) { error in
            guard case RookError.Operation = error else { return XCTFail("Expected Operation, got \(error)") }
        }
        XCTAssertEqual(try engine.readSnapshot().plates, changed.plates)
        var empty = defaults
        empty.kg.bars = []
        XCTAssertThrowsError(try plateBar(plates: empty, exerciseId: "rook:barbell-back-squat", unit: .kg))
        try engine.close()
    }
    func testWarmUpsWorkThroughTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-warmups-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("warmups.sqlite").path,
            key: Data(repeating: 11, count: 32)
        )
        XCTAssertEqual(try engine.readSnapshot().warmups, defaultWarmupScheme())
        XCTAssertEqual(defaultWarmupScheme().steps.map(\.percent), [nil, 40, 60, 80])

        let sources = [
            WarmupSource(weight: 60, unit: .kg, kind: .warmup),
            WarmupSource(weight: 140, unit: .kg, kind: .working),
            WarmupSource(weight: 140, unit: .kg, kind: .working)
        ]
        XCTAssertEqual(warmupTarget(sets: sources), WarmupTarget(value: 140, unit: .kg))
        XCTAssertNil(warmupTarget(sets: [WarmupSource(weight: 0, unit: .kg, kind: .working)]))

        let plan = ExerciseDraft(
            id: nil, exerciseId: "rook:barbell-back-squat", name: "Barbell back squat",
            sets: 3, reps: 5, weightKg: 140, restSeconds: 120, measure: .weightReps,
            targetSeconds: nil, targetDistance: nil, distanceUnit: nil
        )
        let routine = try XCTUnwrap(engine.saveRoutine(id: nil, name: "Squat day", exercises: [plan]).routines.first)
        let row = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active?.exercises.first)
        let added = try XCTUnwrap(engine.addWarmups(workoutExerciseId: row.id).active?.exercises.first)
        XCTAssertEqual(added.sets.map(\.weightKg), [20, 55, 85, 112.5, 140, 140, 140])
        XCTAssertEqual(added.sets.map(\.generated), [true, true, true, true, false, false, false])
        XCTAssertTrue(added.sets.prefix(4).allSatisfy { $0.kind == .warmup && $0.previous == nil && !$0.completed })

        let custom = WarmupScheme(steps: [WarmupStep(percent: nil, reps: 5), WarmupStep(percent: 50, reps: 5)])
        XCTAssertEqual(try engine.replaceWarmupScheme(scheme: custom).warmups, custom)
        let invalid = WarmupScheme(steps: [WarmupStep(percent: 50, reps: 5), WarmupStep(percent: nil, reps: 5)])
        XCTAssertThrowsError(try engine.replaceWarmupScheme(scheme: invalid)) { error in
            guard case RookError.Operation = error else { return XCTFail("Expected Operation, got \(error)") }
        }
        XCTAssertEqual(try engine.readSnapshot().warmups, custom)
        try engine.close()
    }
    func testRecordsWorkThroughTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-records-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("records.sqlite").path,
            key: Data(repeating: 13, count: 32)
        )
        let estimate = try XCTUnwrap(estimatedOneRepMax(weightKg: 145, reps: 5))
        XCTAssertEqual(estimate, 169.17, accuracy: 0.01)
        XCTAssertNil(estimatedOneRepMax(weightKg: 100, reps: 13))

        let plan = ExerciseDraft(
            id: nil, exerciseId: "rook:barbell-back-squat", name: "Barbell back squat",
            sets: 2, reps: 5, weightKg: 140, restSeconds: 120, measure: .weightReps,
            targetSeconds: nil, targetDistance: nil, distanceUnit: nil
        )
        let routine = try XCTUnwrap(engine.saveRoutine(id: nil, name: "Squat day", exercises: [plan]).routines.first)
        let log = { (weights: [Double]) throws -> [WorkoutSet] in
            let row = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active?.exercises.first)
            var snapshot = try engine.readSnapshot()
            for (set, weight) in zip(row.sets, weights) {
                snapshot = try engine.updateSet(setId: set.id, patch: SetPatch(reps: 5, seconds: nil, load: .set(value: weight, unit: .kg), distance: nil), completed: true)
            }
            let sets = try XCTUnwrap(snapshot.active?.exercises.first?.sets)
            _ = try engine.skipRest()
            _ = try engine.finishWorkout()
            Thread.sleep(forTimeInterval: 0.01)
            return sets
        }
        let baseline = try log([140, 140])
        XCTAssertTrue(baseline.allSatisfy { $0.records.isEmpty }, "The first session is a baseline")
        let today = try log([140, 145])
        XCTAssertEqual(today[0].records, [])
        XCTAssertEqual(today[1].records, [.heaviestWeight, .estimatedOneRepMax, .bestSetVolume])

        let series = try XCTUnwrap(engine.readSnapshot().records.first { $0.exerciseId == "rook:barbell-back-squat" })
        XCTAssertEqual(series.records.map(\.kind), [.heaviestWeight, .estimatedOneRepMax, .bestSetVolume, .bestSessionVolume])
        XCTAssertEqual(series.records.first?.value, 145)
        XCTAssertEqual(series.repsAtWeight.map(\.weightKg), [145])
        try engine.close()
    }

    func testExerciseHistoriesWorkThroughTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-histories-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer {
            do { try FileManager.default.removeItem(at: directory) }
            catch { XCTFail("Could not clean the synthetic test directory: \(error)") }
        }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("histories.sqlite").path,
            key: Data(repeating: 17, count: 32)
        )
        let squat = "rook:barbell-back-squat"
        for (name, value, unit) in [("Leg day", 140.0, WeightUnit.kg), ("Full body", 285.0, WeightUnit.lb)] {
            let plan = ExerciseDraft(
                id: nil, exerciseId: squat, name: "Barbell back squat",
                sets: 3, reps: 5, weightKg: 100, restSeconds: 120, measure: .weightReps,
                targetSeconds: nil, targetDistance: nil, distanceUnit: nil
            )
            let routine = try XCTUnwrap(engine.saveRoutine(id: nil, name: name, exercises: [plan]).routines.first { $0.name == name })
            let sets = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active?.exercises.first?.sets)
            let patch = SetPatch(reps: 5, seconds: nil, load: .set(value: value, unit: unit), distance: nil)
            _ = try engine.updateSet(setId: sets[0].id, patch: patch, completed: true)
            _ = try engine.setSetKind(setId: sets[0].id, kind: .warmup)
            _ = try engine.updateSet(setId: sets[1].id, patch: patch, completed: true)
            _ = try engine.skipRest()
            _ = try engine.finishWorkout()
            Thread.sleep(forTimeInterval: 0.01)
        }

        let snapshot = try engine.readSnapshot()
        let history = try XCTUnwrap(snapshot.histories.first)
        XCTAssertEqual(snapshot.histories.count, 1, "Two routines make one history")
        XCTAssertEqual(history.exerciseId, squat)
        XCTAssertEqual(history.metrics, [.estimatedOneRepMax, .heaviestWeight, .bestSetVolume, .sessionVolume])
        let workouts = history.sessions.map { session in snapshot.history.first { $0.id == session.workoutId } }
        XCTAssertEqual(workouts.map { $0?.routineName }, ["Leg day", "Full body"], "Oldest first")
        XCTAssertEqual(history.sessions[0].values.map(\.value), [140 * (1 + 5.0 / 30), 140, 700, 700])
        let converted = try XCTUnwrap(history.sessions[1].values.first { $0.metric == .heaviestWeight })
        XCTAssertEqual(displayLoad(weightKg: converted.value, unit: .lb), 285, "lb reads back as entered")
        XCTAssertEqual(
            workouts[0]?.exercises.first?.sets.map(\.counts), [false, true, false],
            "Neither a warm-up nor an incomplete set counts"
        )
        try engine.close()
    }

    func testRoutineOrganizationWorksThroughTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-organize-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("organize.sqlite").path,
            key: Data(repeating: 7, count: 32)
        )
        let plan = ExerciseDraft(
            id: nil, exerciseId: "rook:barbell-back-squat", name: "Barbell back squat", sets: 3, reps: 5,
            weightKg: 100, restSeconds: 120, measure: .weightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil
        )
        for name in ["Upper A", "Lower A", "Full body"] {
            _ = try engine.saveRoutine(id: nil, name: name, exercises: [plan])
        }
        let routines = try engine.readSnapshot().routines
        XCTAssertEqual(routines.map(\.name), ["Upper A", "Lower A", "Full body"], "New routines go last")
        let (upper, lower, full) = (routines[0].id, routines[1].id, routines[2].id)

        var snapshot = try engine.moveRoutine(id: full, folderId: nil, toIndex: 0)
        XCTAssertEqual(snapshot.routines.map(\.id), [full, upper, lower])
        XCTAssertThrowsError(try engine.moveRoutine(id: full, folderId: nil, toIndex: 3))

        snapshot = try engine.createRoutineFolder(name: " Strength ", routineId: upper)
        let strength = try XCTUnwrap(snapshot.folders.first)
        XCTAssertEqual(strength.name, "Strength")
        snapshot = try engine.createRoutineFolder(name: "Travel", routineId: nil)
        let travel = try XCTUnwrap(snapshot.folders.last)
        XCTAssertThrowsError(try engine.createRoutineFolder(name: "strength", routineId: nil)) { error in
            XCTAssertEqual(error.localizedDescription, "Another folder already has this name.")
        }
        snapshot = try engine.moveRoutine(id: lower, folderId: strength.id, toIndex: nil)
        XCTAssertEqual(snapshot.routines.map(\.id), [upper, lower, full])
        XCTAssertEqual(snapshot.routines.map(\.folderId), [strength.id, strength.id, nil])

        snapshot = try engine.duplicateRoutine(id: upper)
        XCTAssertEqual(snapshot.routines.map(\.name), ["Upper A", "Upper A copy", "Lower A", "Full body"])
        XCTAssertEqual(snapshot.routines[1].folderId, strength.id)

        snapshot = try engine.renameRoutineFolder(id: travel.id, name: "Holiday")
        snapshot = try engine.moveRoutineFolder(id: travel.id, toIndex: 0)
        XCTAssertEqual(snapshot.folders.map(\.name), ["Holiday", "Strength"])
        XCTAssertThrowsError(try engine.moveRoutineFolder(id: travel.id, toIndex: 2))

        _ = try engine.moveRoutine(id: lower, folderId: travel.id, toIndex: 0)
        snapshot = try engine.deleteRoutineFolder(id: travel.id, deleteRoutines: false)
        XCTAssertEqual(snapshot.routines.map(\.name), ["Upper A", "Upper A copy", "Full body", "Lower A"])
        snapshot = try engine.deleteRoutineFolder(id: strength.id, deleteRoutines: true)
        XCTAssertEqual(snapshot.routines.map(\.id), [full, lower])
        XCTAssertTrue(snapshot.folders.isEmpty)
        try engine.close()
    }

    /// Unencrypted exports through the bindings, with their typed error (spec 011, T014, T025).
    func testUnencryptedExportsCrossTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-export-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("export.sqlite").path,
            key: Data(repeating: 7, count: 32)
        )
        let utc = [ZoneSpan(fromMs: 0, offsetSeconds: 0)]
        XCTAssertThrowsError(try engine.exportStrongCsv(unit: .kilograms, zone: utc)) { error in
            guard case RookError.NothingToExport = error else { return XCTFail("Unexpected error: \(error)") }
        }
        let plan = ExerciseDraft(
            id: nil, exerciseId: nil, name: "Synthetic press", sets: 1, reps: 8,
            weightKg: 40, restSeconds: 90, measure: .weightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil
        )
        let routine = try XCTUnwrap(engine.saveRoutine(id: nil, name: "Synthetic export", exercises: [plan]).routines.first)
        let set = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active?.exercises.first?.sets.first)
        _ = try engine.updateSet(
            setId: set.id,
            patch: SetPatch(reps: 8, seconds: nil, load: .set(value: 135, unit: .lb), distance: nil),
            completed: true
        )
        _ = try engine.finishWorkout()

        let csv = String(decoding: try engine.exportStrongCsv(unit: .pounds, zone: utc), as: UTF8.self)
        XCTAssertTrue(csv.hasPrefix("Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE\n"))
        XCTAssertTrue(csv.contains(",Synthetic export,1m,Synthetic press,1,135.0,8,0,0,,,\n"), csv)
        XCTAssertThrowsError(try engine.exportStrongCsv(unit: .kilograms, zone: []))

        let json = try engine.exportArchiveJson()
        let archive = try XCTUnwrap(JSONSerialization.jsonObject(with: json) as? [String: Any])
        XCTAssertEqual(archive["version"] as? Int, 13)
        XCTAssertEqual((archive["workouts"] as? [Any])?.count, 1)
        try engine.close()
    }

    /// Spec 014: a Hevy file previews and imports through the same methods, with its source and
    /// stated units and no unit choice.
    func testHevyImportsCrossTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("hevy.sqlite").path,
            key: Data(repeating: 14, count: 32)
        )
        let utc = [ZoneSpan(fromMs: 0, offsetSeconds: 0)]
        let file = Data("""
        title,start_time,end_time,description,exercise_title,superset_id,exercise_notes,set_index,set_type,weight_lbs,reps,distance_km,duration_seconds,rpe
        Synthetic Hevy,"3 Mar 2025, 07:30","3 Mar 2025, 08:15",,Mystery Lift,,Slow,0,normal,135,8,,,8

        """.utf8)
        let choices = ImportChoices(unit: nil, targets: [])
        let preview = try engine.previewImport(file: file, choices: choices, zone: utc)
        XCTAssertEqual(preview.source, .hevy)
        XCTAssertEqual(preview.newWorkouts, 1)
        XCTAssertEqual(preview.otherSource, 0)
        guard case .stated(weight: .lb, distance: .km) = preview.units else { return XCTFail("units") }
        let result = try engine.importWorkouts(
            file: file, choices: choices, zone: utc, fingerprint: preview.fingerprint
        )
        let workout = try XCTUnwrap(result.snapshot.history.first)
        XCTAssertEqual(workout.routineName, "Synthetic Hevy")
        XCTAssertEqual(try XCTUnwrap(engine.importBatches().first).source, .hevy)
        try engine.close()
    }

    /// Spec 015: counting workouts waiting for a backup, and when a reminder is due.
    /// Spec 016: removing an obsolete library through kafkade-store, from Swift.
    func testLibraryRemovalCrossesTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-removal-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let path = directory.appendingPathComponent("rook.sqlite").path
        try RookEngine.create(path: path, key: newDeviceKey()).close()
        let lease = try LibraryLease.exclusive(databasePath: path)
        let removed = try lease.removeLibrary()
        XCTAssertEqual(removed, LibraryRemoval(library: true, folderRemoved: true))
        XCTAssertFalse(FileManager.default.fileExists(atPath: directory.path), "the folder goes when empty")
        XCTAssertThrowsError(try lease.removeLibrary(), "the lease is used up")
    }

    func testBackupReminderRulesCrossTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("reminders.sqlite").path,
            key: Data(repeating: 15, count: 32)
        )
        XCTAssertEqual(try engine.workoutsSince(sinceMs: nil), 0)
        XCTAssertNil(backupReminderDue(anchorMs: 0, cadence: .monthly, waiting: 0, nowMs: 1))
        XCTAssertEqual(backupReminderDue(anchorMs: 0, cadence: .fortnightly, waiting: 2, nowMs: 1), 14 * 86_400_000)
        try engine.close()
    }

    func testStrongImportsCrossTheBindings() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let engine = try RookEngine.create(
            path: directory.appendingPathComponent("import.sqlite").path,
            key: Data(repeating: 13, count: 32)
        )
        let utc = [ZoneSpan(fromMs: 0, offsetSeconds: 0)]
        let file = Data("""
        Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE
        2025-03-03 07:30:00,Synthetic import,45m,Mystery Lift,1,135.0,8,0,0,,,8

        """.utf8)
        let choices = ImportChoices(unit: .pounds, targets: [])
        let preview = try engine.previewImport(file: file, choices: choices, zone: utc)
        XCTAssertEqual(preview.newWorkouts, 1)
        guard case .unstated = preview.units else { return XCTFail("units") }
        XCTAssertEqual(preview.matches.first?.created, true)
        let result = try engine.importWorkouts(
            file: file, choices: choices, zone: utc, fingerprint: preview.fingerprint
        )
        XCTAssertEqual(result.sets, 1)
        let workout = try XCTUnwrap(result.snapshot.history.first)
        XCTAssertEqual(workout.routineName, "Synthetic import")
        XCTAssertThrowsError(try engine.previewImport(file: Data(), choices: choices, zone: utc)) { error in
            guard case RookError.ImportRefused = error else { return XCTFail("\(error)") }
        }
        let batch = try XCTUnwrap(engine.importBatches().first)
        XCTAssertEqual(batch.source, .strong)
        XCTAssertEqual(try engine.previewBatchRemoval(batchId: batch.id).workouts, 1)
        XCTAssertTrue(try engine.removeImportBatch(batchId: batch.id).history.isEmpty)
        XCTAssertTrue(try engine.importBatches().isEmpty)
        try engine.close()
    }
}
