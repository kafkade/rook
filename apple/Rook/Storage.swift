import Foundation
import Security
import RookKit

enum StorageFailure: LocalizedError {
    case message(String)
    case invalidKey
    case recovery(String)
    case unavailable
    case stale

    var errorDescription: String? {
        switch self {
        case .message(let message): message
        case .invalidKey: "The saved device key is invalid. The database has not been changed. Restore a passphrase-encrypted backup."
        case .recovery(let message): message
        case .unavailable: "Protected storage is unavailable. Unlock the device and retry."
        case .stale: "The journal session changed. Reopen rook before retrying this action."
        }
    }
}

/// The device key of each library, kept by kafkade-core's `KafkadeKeychain` as `database.<library_id>`
/// in rook's service and access group, device-only and readable while unlocked (spec 009). This is
/// only an adapter: every Keychain call goes through the shared module.
enum DeviceKey {
    static let service = "com.kafkade.rook.database.v1"

    /// The Keychain the app uses. Tests may replace it to report results a simulator can't produce.
    nonisolated(unsafe) private(set) static var store: any KeychainStore = SystemKeychain()

    /// rook's Keychain access group, as the entitlement names it (spec 009, D2).
    static func accessGroup() throws -> String {
        guard let group = Bundle.main.object(forInfoDictionaryKey: "RookKeychainAccessGroup") as? String,
              !group.isEmpty, !group.contains("$(") else {
            throw StorageFailure.message("rook’s Keychain group is missing from this build. Install an official build.")
        }
        return group
    }

    static func item(_ library: StoreReference, service: String) throws -> KeychainItem {
        try KeychainItem.databaseKey(
            library: library.libraryID(), service: service, accessGroup: accessGroup(),
            availability: .whileUnlocked
        )
    }

    /// The library's key, nil when it has none. A locked device is never reported as a missing key.
    static func read(_ library: StoreReference, service: String) throws -> Data? {
        switch store.read(try item(library, service: service), prompt: nil) {
        case .found(let key):
            guard key.count == 32 else { throw StorageFailure.invalidKey }
            return key
        case .missing:
            return nil
        case .notAvailableNow:
            throw StorageFailure.unavailable
        case .cancelled, .authenticationFailed, .noLongerUsable:
            throw StorageFailure.message("The device key couldn’t be read. Unlock the device and retry.")
        case .failed(let status):
            throw StorageFailure.message("The device key couldn’t be read (Keychain \(status)). Unlock the device and retry.")
        }
    }

    /// A new random key from kafkade-core's shared key code (spec 008, FR-004).
    static func generate() throws -> Data {
        let key = try Data(newDeviceKey())
        guard key.count == 32 else {
            throw StorageFailure.message("A secure device key could not be generated.")
        }
        return key
    }

    /// Saves a new library's key. An existing item is never replaced.
    static func save(_ key: Data, for library: StoreReference, service: String) throws {
        guard key.count == 32 else { throw StorageFailure.invalidKey }
        switch store.save(key, as: try item(library, service: service), replacing: false) {
        case .saved:
            return
        case .alreadyExists:
            throw StorageFailure.recovery("A device key already exists for this library. Nothing was replaced or created; restore a backup.")
        case .passcodeNotSet:
            throw StorageFailure.message("The device key couldn’t be saved without a device passcode. Nothing was created.")
        case .failed(let status):
            throw StorageFailure.message("The device key couldn’t be saved (Keychain \(status)). Nothing was created.")
        }
    }

    static func remove(_ library: StoreReference, service: String) throws {
        guard case .failed(let status) = store.delete(try item(library, service: service)) else { return }
        throw StorageFailure.message("An obsolete device key couldn’t be removed (Keychain \(status)).")
    }

    #if DEBUG
    static func useStore(_ replacement: any KeychainStore) { store = replacement }

    /// An isolated test store's Keychain service, so its items never mix with the app's.
    static func testService(_ id: UUID) -> String { "\(service).test-\(id.uuidString.lowercased())" }

    private static func isTestService(_ name: String) -> Bool {
        name.hasPrefix(service + ".test-") && UUID(uuidString: String(name.dropFirst(service.count + 6))) != nil
    }

    static func saveInvalidFixture(_ library: StoreReference, service: String) throws {
        guard isTestService(service) else { throw StorageFailure.message("Refusing a non-fixture invalid-key write.") }
        guard store.save(Data(repeating: 19, count: 16), as: try item(library, service: service), replacing: false) == .saved else {
            throw StorageFailure.message("Could not create an isolated invalid-key fixture.")
        }
    }

    /// The item names in one isolated test service, through `KafkadeKeychain`'s list (spec 013,
    /// research R9).
    static func fixtureItems(service: String) throws -> [String] {
        guard isTestService(service) else { throw StorageFailure.message("Refusing non-fixture Keychain access.") }
        guard case .listed(let names) = store.list(service: service, accessGroup: try accessGroup()) else {
            throw StorageFailure.unavailable
        }
        return names
    }

    static func removeFixtureItems(service: String) throws {
        guard isTestService(service) else { throw StorageFailure.message("Refusing non-fixture Keychain cleanup.") }
        let group = try accessGroup()
        for name in try fixtureItems(service: service) {
            let item = KeychainItem(service: service, name: name, accessGroup: group, availability: .whileUnlocked)
            guard case .deleted = store.delete(item) else { throw StorageFailure.unavailable }
        }
    }
    #endif
}

enum EngineCommand: Sendable {
    case saveRoutine(String?, String, [ExerciseDraft])
    case deleteRoutine(String)
    /// A routine to a folder (nil: none) at an index counted without it (nil: the end).
    case moveRoutine(String, folder: String?, index: UInt32?)
    case duplicateRoutine(String)
    case createRoutineFolder(String, moving: String?)
    case renameRoutineFolder(String, String)
    case moveRoutineFolder(String, UInt32)
    case deleteRoutineFolder(String, deletingRoutines: Bool)
    case startWorkout(String)
    case startEmptyWorkout(String)
    case addWorkoutExercise(String)
    case removeWorkoutExercise(String)
    case moveWorkoutExercise(String, UInt32)
    case moveSet(String, UInt32)
    case saveWorkoutAsRoutine(String, String)
    case updateSet(String, SetPatch, Bool?)
    case addSet(String)
    case setCompleted(String, Bool)
    case removeSet(String)
    case adjustRest(Int32)
    case skipRest
    case startRest
    case setExerciseRest(String, UInt32)
    case pause
    case resume
    case finish
    case discard
    case deleteWorkout(String)
    case preferences(PreferencesPatch)
    case setKind(String, SetKind)
    case setEffort(String, Effort?)
    case setNote(String, String?)
    case exerciseNote(String, String?)
    case workoutNote(String?)
    case createExercise(ExerciseInput)
    case updateExercise(String, ExerciseInput)
    case setExerciseArchived(String, Bool)
    case mergeExercises([String], String, String)
    case saveHistoryEdit(HistoryEdit)
    case replacePlateInventory(WeightUnit, PlateInventory)
    case chooseExerciseBar(String, WeightUnit, String)
    case addWarmups(String)
    case replaceWarmupScheme(WarmupScheme)
    case importWorkouts(Data, ImportChoices, [ZoneSpan], String)
    case removeImportBatch(String)
}

/// One change to a completed workout's in-memory edit (ADR 0015). Rust
/// validates it and returns the edited workout; nothing is stored until save.
enum HistoryEditOperation: Sendable {
    case updateSet(String, SetPatch)
    case setKind(String, SetKind)
    case setEffort(String, Effort?)
    case setNote(String, String?)
    case exerciseNote(String, String?)
    case workoutNote(String?)
    case timing(started: Int64, finished: Int64, pauses: [Pause])
    case addSet(String)
    case removeSet(String)
    case addExercise(String)
    case removeExercise(String)
    case moveExercise(String, UInt32)
    case moveSet(String, UInt32)

    func apply(to edit: HistoryEdit) throws -> Workout {
        switch self {
        case .updateSet(let id, let patch): try edit.updateSet(setId: id, patch: patch)
        case .setKind(let id, let kind): try edit.setKind(setId: id, kind: kind)
        case .setEffort(let id, let effort): try edit.setEffort(setId: id, effort: effort)
        case .setNote(let id, let note): try edit.setNote(setId: id, note: note)
        case .exerciseNote(let id, let note): try edit.setExerciseNote(workoutExerciseId: id, note: note)
        case .workoutNote(let note): try edit.setWorkoutNote(note: note)
        case .timing(let started, let finished, let pauses):
            try edit.setTiming(startedMs: started, finishedMs: finished, pauses: pauses)
        case .addSet(let id): try edit.addSet(workoutExerciseId: id)
        case .removeSet(let id): try edit.removeSet(setId: id)
        case .addExercise(let id): try edit.addExercise(exerciseId: id)
        case .removeExercise(let id): try edit.removeExercise(workoutExerciseId: id)
        case .moveExercise(let id, let index): try edit.moveExercise(workoutExerciseId: id, toIndex: index)
        case .moveSet(let id, let index): try edit.moveSet(setId: id, toIndex: index)
        }
    }
}

struct StoreUpdate: Sendable {
    enum Recovery: Sendable { case none, restored, notApplied }
    let epoch: UInt64
    let sequence: UInt64
    let snapshot: Snapshot
    var recovery: Recovery = .none
    var restoredOperationId: String?
    var warnings: [String] = []
    var createdExerciseId: String?
    /// What an import added (spec 012, spec 014).
    var imported: ImportedCounts?
}

struct ImportedCounts: Sendable {
    let workouts: UInt32
    let sets: UInt32
}

enum RestoreOutcome: Sendable {
    case restored(StoreUpdate)
    case notApplied(StoreUpdate?, String)
    case needsRecovery(String)
}

actor RookRepository {
    private var engine: RookEngine?
    private var sequence: UInt64 = 0
    private var epoch: UInt64 = 0
    private var restoring = false
    private var mutationBlocked = false
    private var context: (directory: URL, service: String)?
    private var testID: UUID?
    private var checkpoint: @Sendable (String) throws -> Void = { _ in }

    init() {
        #if DEBUG
        if let value = ProcessInfo.processInfo.environment["ROOK_TEST_ID"] {
            testID = UUID(uuidString: value)
            if testID != nil, let point = ProcessInfo.processInfo.environment["ROOK_RESTORE_TEST_BOUNDARY"] {
                checkpoint = { name in
                    if name == point, RookRepository.testBoundaryArmed {
                        NotificationCenter.default.post(name: .init("RookRecoveryTestBoundary"), object: name)
                        while true { Thread.sleep(forTimeInterval: 1) }
                    }
                }
            }
        }
        #endif
    }

    #if DEBUG
    /// Set once the UI-test restore starts, so first launch's selector write passes the boundary.
    /// Written once on the main actor before the restore's first actor hop.
    nonisolated(unsafe) static var testBoundaryArmed = false

    init(testID: UUID, checkpoint: @escaping @Sendable (String) throws -> Void = { _ in }) {
        self.testID = testID
        self.checkpoint = checkpoint
    }
    #endif

    private func location() throws -> (directory: URL, service: String) {
        if let context { return context }
        let support = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask,
            appropriateFor: nil, create: true
        )
        var directory = support.appendingPathComponent("Rook", isDirectory: true)
        var service = DeviceKey.service
        #if DEBUG
        if let uuid = testID {
            directory = support.appendingPathComponent("RookUITests", isDirectory: true)
                .appendingPathComponent(uuid.uuidString.lowercased(), isDirectory: true)
            service = DeviceKey.testService(uuid)
        } else if ProcessInfo.processInfo.environment["ROOK_TEST_ID"] != nil {
            throw StorageFailure.message("Invalid isolated test-store identifier.")
        }
        #endif
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try RecoveryFiles(root: directory).protectLibraries()
        let value = (directory, service)
        context = value
        return value
    }

    private func update(_ snapshot: Snapshot) -> StoreUpdate {
        sequence += 1
        return StoreUpdate(epoch: epoch, sequence: sequence, snapshot: snapshot)
    }

    private func files() throws -> RecoveryFiles {
        RecoveryFiles(root: try location().directory, checkpoint: checkpoint)
    }

    private func service() throws -> String { try location().service }

    private func checkEpoch(_ expected: UInt64) throws {
        guard expected == epoch else { throw StorageFailure.stale }
    }

    func beginRestore(expectedEpoch: UInt64) throws -> UInt64 {
        try checkEpoch(expectedEpoch)
        guard !restoring else { throw StorageFailure.stale }
        restoring = true
        mutationBlocked = true
        epoch += 1
        return epoch
    }

    func cancelRestore(expectedEpoch: UInt64) throws -> StoreUpdate {
        try checkEpoch(expectedEpoch)
        restoring = false
        return try reconcile(allowInitialization: false)
    }

    func open(expectedEpoch: UInt64 = 0) throws -> StoreUpdate {
        try checkEpoch(expectedEpoch)
        guard !restoring else { throw StorageFailure.stale }
        return try reconcile(allowInitialization: true)
    }

    private func openSelected(_ reference: StoreReference) throws -> RookEngine {
        let files = try files()
        let database = try files.database(reference)
        guard try files.exists(database) else {
            throw StorageFailure.recovery("The selected database is missing. Restore an encrypted backup; no blank database was created.")
        }
        guard let key = try DeviceKey.read(reference, service: service()) else {
            throw StorageFailure.recovery("This encrypted database has no device key. Restore a passphrase-encrypted backup.")
        }
        let opened = try library { try RookEngine.open(path: database.path, key: key) }
        // Opening may have written a journal or a new key check; they take the folder's protection.
        try files.protectLibraries()
        return opened
    }

    /// Finishes the first launch that left `reference`'s folder (spec 010, D1, data-model.md
    /// "First-launch candidate"). Its saved key is reused; with none, a key is made only when none of
    /// the library's files is there. Anything rook doesn't recognise is refused and kept.
    private func resumeFirstLaunch(_ reference: StoreReference, files: RecoveryFiles) throws -> RookEngine {
        let path = try files.database(reference)
        let contents = try libraryFolderContents(databasePath: path.path)
        guard contents.unexpected.isEmpty else {
            throw StorageFailure.recovery("No library is selected, and rook found files it doesn’t recognise. Restore an encrypted backup; existing files were retained.")
        }
        let key: Data
        if let saved = try DeviceKey.read(reference, service: service()) {
            key = saved
        } else if contents.libraryFiles.isEmpty {
            key = try DeviceKey.generate()
            try DeviceKey.save(key, for: reference, service: service())
        } else {
            throw StorageFailure.recovery("This encrypted database has no device key. Restore a passphrase-encrypted backup.")
        }
        return try library { try RookEngine.resume(path: path.path, key: key) }
    }

    /// Turns a refusal from the shared library code into the message the person sees. A busy library
    /// already waited for the lease and SQLite's busy timeout (spec 013, research R5); no refusal
    /// creates, deletes or replaces anything.
    private func library(_ body: () throws -> RookEngine) throws -> RookEngine {
        do {
            return try body()
        } catch let RookError.Library(refusal, _) {
            throw StorageFailure.recovery(refusal.message)
        }
    }

    private func reconcile(allowInitialization: Bool) throws -> StoreUpdate {
        mutationBlocked = true
        try close()
        let files = try files()
        let selector = try files.readSelector()
        let operation = try files.readOperation()
        let opened: RookEngine
        let reference: StoreReference
        if let selected = selector?.store {
            reference = selected
            opened = try openSelected(selected)
        } else if operation == nil, allowInitialization, let candidate = try files.firstLaunchCandidate() {
            // A first launch that stopped before its selector: finish it (spec 010, D1).
            reference = candidate
            opened = try resumeFirstLaunch(candidate, files: files)
            try files.protectLibraries()
            try files.write(StoreSelector(store: reference), to: files.selector)
        } else if operation == nil, !(try files.hasArtifacts()), allowInitialization {
            // First launch: a library id from kafkade-core and its folder, then its key, saved before
            // the library is created, and only then the selector (spec 010, research R6). A stop
            // anywhere leaves at most that one folder, which the next launch finishes.
            reference = try StoreReference.new()
            let path = try files.database(reference)
            try files.directory(path.deletingLastPathComponent())
            let key = try DeviceKey.generate()
            try DeviceKey.save(key, for: reference, service: service())
            var created: RookEngine?
            #if DEBUG
            let fixture = testID == nil ? nil : ProcessInfo.processInfo.environment["ROOK_FIXTURE"]
            if let fixture { created = try TestFixture.library(named: fixture, path: path.path, key: key) }
            #endif
            opened = try created ?? library { try RookEngine.create(path: path.path, key: key) }
            try files.protectLibraries()
            #if DEBUG
            if let fixture { try TestFixture.seed(named: fixture, into: opened) }
            #endif
            try files.write(StoreSelector(store: reference), to: files.selector)
        } else {
            throw StorageFailure.recovery("No library is selected, and rook found files it doesn’t recognise. Restore an encrypted backup; existing files were retained.")
        }
        let snapshot = try opened.readSnapshot()
        var result = update(snapshot)
        if opened.journalRepaired() { result.warnings.append(LibraryRefusal.journalRepairedNote) }
        if let operation {
            let receipt = try opened.restoreReceipt()
            let matched = reference == operation.target && receipt == operation.id
            result.recovery = matched ? .restored : .notApplied
            result.restoredOperationId = matched ? operation.id : nil
            guard matched || reference == operation.selectedBefore else {
                try opened.close()
                throw StorageFailure.recovery("Selected storage conflicts with the recovery operation. Restore a backup; evidence was retained.")
            }
            try checkpoint("restore.afterReopen")
            do {
                var cleanupOperation = operation
                if matched {
                    cleanupOperation.phase = .verified
                    try files.write(cleanupOperation, to: files.operation)
                }
                if try cleanup(cleanupOperation, selected: reference, verified: matched) == .folderKept {
                    result.warnings.append(Self.keptFolderNote)
                }
            } catch {
                result.warnings.append("Your journal is readable, but recovery cleanup needs attention. \(error.localizedDescription)")
            }
        }
        if operation == nil, try files.hasArtifacts(besides: reference) {
            result.warnings.append("Restore stopped before its preparation intent was committed. Your original journal is open; reselect the backup to retry.")
        }
        if operation?.unknownOriginal == true {
            result.warnings.append("Unrecognized original recovery artifacts were retained; their cleanup needs reviewed provenance.")
        }
        engine = opened
        mutationBlocked = false
        return result
    }

    /// Said once when an old library was removed but its folder held other files (spec 016, D1 = A).
    static let keptFolderNote = "An old library was removed, but its folder held other files and was kept."

    /// Finishes a restore's cleanup; `.folderKept` if any removed library's folder was kept.
    private func cleanup(_ operation: RestoreOperation, selected: StoreReference, verified: Bool) throws -> ObsoleteStoreRemoval {
        let files = try files()
        guard try files.readOperation() == operation, try files.readSelector()?.store == selected else {
            throw StorageFailure.recovery("Recovery cleanup was blocked by changed metadata.")
        }
        var references = operation.obsolete
        if verified && !operation.unknownOriginal {
            if let original = operation.original { references.append(original) }
            if let before = operation.selectedBefore { references.append(before) }
        } else { references.append(operation.target) }
        var unusedKeys: [StoreReference] = []
        var kept = ObsoleteStoreRemoval.removed
        for reference in references where reference != selected && (verified || reference != operation.original) {
            guard try files.readOperation() == operation, try files.readSelector()?.store == selected else {
                throw StorageFailure.recovery("Recovery cleanup was blocked by changed metadata.")
            }
            if try files.removeStore(reference) == .folderKept { kept = .folderKept }
            // Every library has its own key (spec 008, D3), and an unknown original is never in this
            // list, so each removed library's key goes with it.
            if !unusedKeys.contains(reference) { unusedKeys.append(reference) }
        }
        for unused in unusedKeys {
            guard try files.readOperation() == operation, try files.readSelector()?.store == selected else {
                throw StorageFailure.recovery("Key cleanup was blocked by changed recovery metadata.")
            }
            try checkpoint("key.beforeRemove")
            try DeviceKey.remove(unused, service: service())
        }
        for file in [files.selector.appendingPathExtension("pending"), files.operation.appendingPathExtension("pending")] {
            if try files.exists(file) { try files.remove(file) }
        }
        try files.remove(files.operation)
        return kept
    }

    func close(expectedEpoch: UInt64? = nil) throws {
        if let expectedEpoch { try checkEpoch(expectedEpoch) }
        if let engine { try engine.close() }
        engine = nil
    }

    #if DEBUG
    /// The isolated store's folder and Keychain service.
    func testLocation() throws -> (URL, String) {
        let context = try location()
        return (context.directory, context.service)
    }

    /// Whether the open library holds exactly what `backup` holds. Through the engine already open:
    /// one process holds a library once (spec 013, research R2).
    func testMatches(_ backup: Data, passphrase: String) throws -> Bool {
        guard let engine else { throw StorageFailure.stale }
        return try engine.matchesBackup(ciphertext: backup, passphrase: passphrase)
    }
    #endif

    func perform(_ command: EngineCommand, expectedEpoch: UInt64) throws -> StoreUpdate {
        try checkEpoch(expectedEpoch)
        guard !restoring, !mutationBlocked else { throw StorageFailure.stale }
        guard let engine else {
            throw StorageFailure.message("rook is locked. Unlock the device and reopen the app.")
        }
        try checkpoint("perform.beforeWrite")
        let snapshot: Snapshot
        var createdExerciseId: String?
        var imported: ImportedCounts?
        switch command {
        case .saveRoutine(let id, let name, let exercises):
            snapshot = try engine.saveRoutine(id: id, name: name, exercises: exercises)
        case .deleteRoutine(let id): snapshot = try engine.deleteRoutine(id: id)
        case .moveRoutine(let id, let folder, let index):
            snapshot = try engine.moveRoutine(id: id, folderId: folder, toIndex: index)
        case .duplicateRoutine(let id): snapshot = try engine.duplicateRoutine(id: id)
        case .createRoutineFolder(let name, let routine):
            snapshot = try engine.createRoutineFolder(name: name, routineId: routine)
        case .renameRoutineFolder(let id, let name): snapshot = try engine.renameRoutineFolder(id: id, name: name)
        case .moveRoutineFolder(let id, let index): snapshot = try engine.moveRoutineFolder(id: id, toIndex: index)
        case .deleteRoutineFolder(let id, let deleting):
            snapshot = try engine.deleteRoutineFolder(id: id, deleteRoutines: deleting)
        case .startWorkout(let id): snapshot = try engine.startWorkout(routineId: id)
        case .startEmptyWorkout(let name): snapshot = try engine.startEmptyWorkout(name: name)
        case .addWorkoutExercise(let id): snapshot = try engine.addWorkoutExercise(exerciseId: id)
        case .removeWorkoutExercise(let id): snapshot = try engine.removeWorkoutExercise(workoutExerciseId: id)
        case .moveWorkoutExercise(let id, let index):
            snapshot = try engine.moveWorkoutExercise(workoutExerciseId: id, toIndex: index)
        case .moveSet(let id, let index): snapshot = try engine.moveSet(setId: id, toIndex: index)
        case .saveWorkoutAsRoutine(let id, let name):
            snapshot = try engine.saveWorkoutAsRoutine(workoutId: id, name: name)
        case .updateSet(let id, let patch, let completed):
            snapshot = try engine.updateSet(setId: id, patch: patch, completed: completed)
        case .addSet(let id): snapshot = try engine.addSet(exerciseId: id)
        case .setCompleted(let id, let completed): snapshot = try engine.setCompleted(setId: id, completed: completed)
        case .removeSet(let id): snapshot = try engine.removeSet(setId: id)
        case .adjustRest(let seconds): snapshot = try engine.adjustRest(deltaSeconds: seconds)
        case .skipRest: snapshot = try engine.skipRest()
        case .startRest: snapshot = try engine.startRest()
        case .setExerciseRest(let id, let seconds):
            snapshot = try engine.setExerciseRest(workoutExerciseId: id, seconds: seconds)
        case .pause: snapshot = try engine.pauseWorkout()
        case .resume: snapshot = try engine.resumeWorkout()
        case .finish: snapshot = try engine.finishWorkout()
        case .discard: snapshot = try engine.discardWorkout()
        case .deleteWorkout(let id): snapshot = try engine.deleteWorkout(id: id)
        case .preferences(let patch): snapshot = try engine.updatePreferences(patch: patch)
        case .setKind(let id, let kind): snapshot = try engine.setSetKind(setId: id, kind: kind)
        case .setEffort(let id, let effort): snapshot = try engine.setSetEffort(setId: id, effort: effort)
        case .setNote(let id, let note): snapshot = try engine.setSetNote(setId: id, note: note)
        case .exerciseNote(let id, let note):
            snapshot = try engine.setExerciseNote(workoutExerciseId: id, note: note)
        case .workoutNote(let note): snapshot = try engine.setWorkoutNote(note: note)
        case .createExercise(let input):
            let created = try engine.createExercise(input: input)
            snapshot = created.snapshot
            createdExerciseId = created.exerciseId
        case .updateExercise(let id, let input): snapshot = try engine.updateExercise(id: id, input: input)
        case .setExerciseArchived(let id, let archived):
            snapshot = try engine.setExerciseArchived(id: id, archived: archived)
        case .mergeExercises(let sources, let target, let fingerprint):
            snapshot = try engine.mergeExercises(sourceIds: sources, targetId: target, fingerprint: fingerprint)
        case .saveHistoryEdit(let edit): snapshot = try engine.saveHistoryEdit(edit: edit)
        case .replacePlateInventory(let unit, let inventory):
            snapshot = try engine.replacePlateInventory(unit: unit, inventory: inventory)
        case .chooseExerciseBar(let exercise, let unit, let bar):
            snapshot = try engine.chooseExerciseBar(exerciseId: exercise, unit: unit, barId: bar)
        case .addWarmups(let row): snapshot = try engine.addWarmups(workoutExerciseId: row)
        case .replaceWarmupScheme(let scheme): snapshot = try engine.replaceWarmupScheme(scheme: scheme)
        case .importWorkouts(let file, let choices, let zone, let fingerprint):
            let result = try engine.importWorkouts(file: file, choices: choices, zone: zone, fingerprint: fingerprint)
            snapshot = result.snapshot
            imported = ImportedCounts(workouts: result.workouts, sets: result.sets)
        case .removeImportBatch(let id): snapshot = try engine.removeImportBatch(batchId: id)
        }
        var result = update(snapshot)
        result.createdExerciseId = createdExerciseId
        result.imported = imported
        return result
    }

    /// What importing a Strong or Hevy file would add; writes nothing (spec 012, spec 014).
    func previewImport(
        file: Data, choices: ImportChoices, zone: [ZoneSpan], expectedEpoch: UInt64
    ) throws -> ImportPreview {
        try checkEpoch(expectedEpoch)
        guard !restoring, !mutationBlocked else { throw StorageFailure.stale }
        guard let engine else {
            throw StorageFailure.message("rook is locked. Unlock the device and reopen the app.")
        }
        return try engine.previewImport(file: file, choices: choices, zone: zone)
    }

    /// Finished workouts that arrived after `sinceMs`, or all with none (spec 015, research R2).
    func workoutsSince(_ sinceMs: Int64?, expectedEpoch: UInt64) throws -> UInt32 {
        try checkEpoch(expectedEpoch)
        guard !restoring, let engine else { throw StorageFailure.unavailable }
        return try engine.workoutsSince(sinceMs: sinceMs)
    }

    /// The selected library's ID, which the backup record is tied to (spec 015, research R1).
    func selectedLibrary() throws -> String? {
        try files().readSelector()?.store.library
    }

    /// What removing an import would delete and keep; writes nothing (spec 012).
    func previewBatchRemoval(id: String, expectedEpoch: UInt64) throws -> BatchRemovalPreview {
        try checkEpoch(expectedEpoch)
        guard !restoring, !mutationBlocked else { throw StorageFailure.stale }
        guard let engine else {
            throw StorageFailure.message("rook is locked. Unlock the device and reopen the app.")
        }
        return try engine.previewBatchRemoval(batchId: id)
    }

    /// Reads a chosen Strong or Hevy file into memory, refusing one over 32 MB before reading it all
    /// (spec 012, research R12). rook keeps no copy.
    func readImportFile(at url: URL) throws -> Data {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let limit = 32 * 1024 * 1024
        let tooLarge = StorageFailure.message("Choose a file no larger than 32 MB.")
        if let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize, size > limit {
            throw tooLarge
        }
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        let data = try handle.read(upToCount: limit + 1) ?? Data()
        guard data.count <= limit else { throw tooLarge }
        return data
    }

    func mergePreview(sources: [String], target: String, expectedEpoch: UInt64) throws -> MergePreview {
        try checkEpoch(expectedEpoch)
        guard !restoring, !mutationBlocked else { throw StorageFailure.stale }
        guard let engine else {
            throw StorageFailure.message("rook is locked. Unlock the device and reopen the app.")
        }
        return try engine.mergePreview(sourceIds: sources, targetId: target)
    }

    /// Reads a completed workout into an in-memory edit; writes nothing.
    func beginHistoryEdit(workoutId: String, expectedEpoch: UInt64) throws -> (HistoryEdit, Workout) {
        try checkEpoch(expectedEpoch)
        guard !restoring, !mutationBlocked else { throw StorageFailure.stale }
        guard let engine else {
            throw StorageFailure.message("rook is locked. Unlock the device and reopen the app.")
        }
        let edit = try engine.beginHistoryEdit(workoutId: workoutId)
        return (edit, try edit.workout())
    }

    /// Applies one change to an edit off the main thread; the store is untouched.
    func editHistory(_ edit: HistoryEdit, _ operation: HistoryEditOperation) throws -> Workout {
        try operation.apply(to: edit)
    }

    func export(passphrase: String, expectedEpoch: UInt64) throws -> Data {
        try checkEpoch(expectedEpoch)
        guard !restoring, !mutationBlocked else { throw StorageFailure.stale }
        guard let engine else { throw StorageFailure.message("Unlock rook before creating a backup.") }
        return try engine.exportBackup(passphrase: passphrase)
    }

    /// An unencrypted export's bytes (spec 011); the caller has shown the warning.
    func exportUnencrypted(_ request: UnencryptedExport, zone: [ZoneSpan], expectedEpoch: UInt64) throws -> Data {
        try checkEpoch(expectedEpoch)
        guard !restoring, !mutationBlocked else { throw StorageFailure.stale }
        guard let engine else { throw StorageFailure.message("Unlock rook before exporting.") }
        switch request {
        case .archive: return try engine.exportArchiveJson()
        case .strongCSV(let unit): return try engine.exportStrongCsv(unit: unit, zone: zone)
        }
    }

    func readBackup(at url: URL) throws -> Data {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize
        guard let size, size <= 65 * 1024 * 1024 else {
            throw StorageFailure.message("Choose a backup no larger than 65 MiB.")
        }
        let limit = 65 * 1024 * 1024
        let handle = try FileHandle(forReadingFrom: url)
        var data = Data()
        do {
            while data.count <= limit {
                let remaining = min(1024 * 1024, limit + 1 - data.count)
                guard let chunk = try handle.read(upToCount: remaining), !chunk.isEmpty else { break }
                data.append(chunk)
            }
            guard data.count <= limit else {
                throw StorageFailure.message("The backup exceeds the 65 MiB file limit.")
            }
        } catch let readError {
            do { try handle.close() }
            catch let closeError {
                throw StorageFailure.message(
                    "Backup read failed: \(readError.localizedDescription). Closing the file also failed: \(closeError.localizedDescription)."
                )
            }
            throw readError
        }
        try handle.close()
        return data
    }

    func restore(data: Data, passphrase: String, confirmed: Bool, expectedEpoch: UInt64) throws -> RestoreOutcome {
        try checkEpoch(expectedEpoch)
        guard confirmed else { throw StorageFailure.message("Confirm replacement before restoring.") }
        guard restoring else { throw StorageFailure.stale }
        defer { restoring = false }
        let files = try files()
        var activated = false
        let attemptId = UUID().uuidString.lowercased()
        var priorRecoveryNote: String?
        do {
            // Validate before touching an earlier attempt's evidence or persisted keys.
            try validateBackup(ciphertext: data, passphrase: passphrase)
            var unknown = false
            var prior: RestoreOperation?
            var selection: StoreSelector?
            do {
                selection = try files.readSelector()
                prior = try files.readOperation()
            } catch let error as StorageFailure {
                guard case .recovery = error else { throw error }
                try close()
                try files.preserveMetadata(files.selector)
                try files.preserveMetadata(files.operation)
                selection = nil
                prior = nil
                unknown = true
            }
            if selection == nil, prior == nil, try files.hasArtifacts() { unknown = true }
            if prior != nil, !unknown {
                var usable: StoreUpdate?
                do { usable = try reconcile(allowInitialization: false) }
                catch let error as StorageFailure {
                    switch error {
                    case .invalidKey, .recovery:
                        priorRecoveryNote = "Recovery used the portable backup because the previous encrypted store could not reopen."
                    default: throw error
                    }
                } catch let error as RookError {
                    switch error {
                    case .Storage, .ExistingStore, .Operation:
                        priorRecoveryNote = "Recovery used the portable backup because the previous encrypted store could not reopen."
                    default: throw error
                    }
                }
                if usable != nil {
                    guard try files.readOperation() == nil else {
                        throw StorageFailure.recovery("The previous restore is readable, but its cleanup must finish before another replacement.")
                    }
                    prior = nil
                    selection = try files.readSelector()
                }
            }
            let current = selection?.store
            let id = attemptId
            // Every restore goes into a new library beside the current one, with a new library id
            // and key (vault format "Restoring"; specs 008 D3 and 009 D1). Nothing is written into
            // the open library.
            try close()
            let key = try DeviceKey.generate()
            let target = try StoreReference.new()
            var keptFolder = false
            for reference in prior?.obsolete ?? [] where reference != current && reference != prior?.original {
                if try files.removeStore(reference) == .folderKept { keptFolder = true }
                try DeviceKey.remove(reference, service: service())
            }
            var obsolete: [StoreReference] = []
            if let prior, prior.target != current, prior.target != prior.original {
                // The candidate was never selected; a confirmed valid retry may discard it.
                if try files.removeStore(prior.target) == .folderKept { keptFolder = true }
                try DeviceKey.remove(prior.target, service: service())
            }
            if let prior, let current, prior.target == current, current != prior.original { obsolete.append(current) }
            obsolete = obsolete.reduce(into: []) { if !$0.contains($1) { $0.append($1) } }
            guard obsolete.count <= 4 else { throw StorageFailure.recovery("Retained recovery cleanup must finish before another retry.") }
            let original: StoreReference?
            if unknown || prior?.unknownOriginal == true { original = nil }
            else if let prior { original = prior.original }
            else if let current { original = (try files.exists(try files.database(current))) ? current : nil }
            else { original = nil }
            var operation = RestoreOperation(
                id: id,
                original: original,
                selectedBefore: current, target: target, unknownOriginal: unknown || prior?.unknownOriginal == true,
                obsolete: obsolete, phase: .preparing
            )
            try files.write(operation, to: files.operation)
            try checkpoint("restore.beforePrepare")
            let database = try files.database(target)
            try files.directory(database.deletingLastPathComponent())
            let prepared = try RookEngine.createRestoredWithId(
                path: database.path, key: key, ciphertext: data, passphrase: passphrase, operationId: id
            )
            _ = try prepared.readSnapshot()
            try prepared.close()
            try files.protectLibraries()
            try files.synchronize(database)
            try files.synchronize(database.deletingLastPathComponent())
            try files.synchronize(database.deletingLastPathComponent().deletingLastPathComponent())
            try checkpoint("restore.afterPrepare")
            operation.phase = .savingKey
            try files.write(operation, to: files.operation)
            try checkpoint("key.beforeSave")
            try DeviceKey.save(key, for: target, service: service())
            guard try DeviceKey.read(target, service: service()) == key else { throw StorageFailure.unavailable }
            try checkpoint("key.afterSave")
            // The candidate must reopen as a relaunch would, through safe opening with the key read
            // back from the Keychain, before it is selected; otherwise the original stays selected
            // and the restore can retry.
            let reopened = try openSelected(target)
            guard try reopened.restoreReceipt() == id else {
                try reopened.close()
                throw StorageFailure.recovery("The restored library couldn’t be verified. Your original journal is unchanged; retry the restore.")
            }
            _ = try reopened.readSnapshot()
            try reopened.close()
            operation.phase = .activating
            try files.write(operation, to: files.operation)
            try checkpoint("selector.beforeActivate")
            try files.write(StoreSelector(store: target), to: files.selector)
            activated = true
            try checkpoint("restore.afterActivate")
            var result = try reconcile(allowInitialization: false)
            guard result.recovery == .restored, result.restoredOperationId == attemptId else {
                throw StorageFailure.recovery("Restore completion could not be verified. Retain the backup and retry deliberately.")
            }
            if let priorRecoveryNote { result.warnings.append(priorRecoveryNote) }
            if keptFolder, !result.warnings.contains(Self.keptFolderNote) { result.warnings.append(Self.keptFolderNote) }
            return .restored(result)
        } catch {
            let restoreError = error
            let failure = error.localizedDescription
            do {
                let result = try reconcile(allowInitialization: false)
                if result.recovery == .restored, result.restoredOperationId == attemptId { return .restored(result) }
                if !activated { return .notApplied(result, failure) }
                return .needsRecovery("Restore may have changed storage. \(failure) Retain your backup and reopen to verify.")
            } catch {
                mutationBlocked = true
                if !activated, case RookError.Backup = restoreError {
                    return .notApplied(nil, failure)
                }
                return .needsRecovery("Recovery could not be verified. \(failure) \(error.localizedDescription) Keep the backup and retry after unlocking.")
            }
        }
    }
}
