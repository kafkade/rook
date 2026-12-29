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

enum DeviceKey {
    private static let service = "com.kafkade.rook.database.v1"

    private static func query(_ account: String) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account
        ]
    }

    static func read(account: String) throws -> Data? {
        var request = query(account)
        request[kSecReturnData as String] = true
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(request as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess else {
            throw StorageFailure.unavailable
        }
        guard let key = result as? Data, key.count == 32 else {
            throw StorageFailure.invalidKey
        }
        return key
    }

    /// A new random key from kafkade-core's shared key code (spec 008, FR-004).
    static func generate() throws -> Data {
        let key = try Data(newDeviceKey())
        guard key.count == 32 else {
            throw StorageFailure.message("A secure device key could not be generated.")
        }
        return key
    }

    static func save(_ key: Data, account: String) throws {
        guard key.count == 32 else { throw StorageFailure.invalidKey }
        var request = query(account)
        request[kSecValueData as String] = key
        request[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        let status = SecItemAdd(request as CFDictionary, nil)
        guard status == errSecSuccess else {
            throw StorageFailure.message(
                "The device key could not be saved (Keychain \(status)). Existing keys were not replaced."
            )
        }
    }

    static func remove(account: String) throws {
        let status = SecItemDelete(query(account) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw StorageFailure.message("An obsolete device key could not be removed (Keychain \(status)).")
        }
    }

    #if DEBUG
    static func saveInvalidFixture(account: String) throws {
        guard account.hasPrefix("test-"), UUID(uuidString: String(account.dropFirst(5))) != nil else {
            throw StorageFailure.message("Refusing a non-fixture invalid-key write.")
        }
        var request = query(account)
        request[kSecValueData as String] = Data(repeating: 19, count: 16)
        request[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        guard SecItemAdd(request as CFDictionary, nil) == errSecSuccess else {
            throw StorageFailure.message("Could not create an isolated invalid-key fixture.")
        }
    }

    static func removeFixtureAccounts(base: String) throws {
        for account in try fixtureAccounts(base: base) { try remove(account: account) }
    }

    /// The Keychain accounts of one isolated test store: its first library and every generation.
    static func fixtureAccounts(base: String) throws -> [String] {
        guard base.hasPrefix("test-"), UUID(uuidString: String(base.dropFirst(5))) != nil else {
            throw StorageFailure.message("Refusing non-fixture Keychain access.")
        }
        var request = query(base)
        request.removeValue(forKey: kSecAttrAccount as String)
        request[kSecMatchLimit as String] = kSecMatchLimitAll
        request[kSecReturnAttributes as String] = true
        var result: CFTypeRef?
        let status = SecItemCopyMatching(request as CFDictionary, &result)
        if status == errSecItemNotFound { return [] }
        guard status == errSecSuccess, let items = result as? [[String: Any]] else {
            throw StorageFailure.unavailable
        }
        return items.compactMap { $0[kSecAttrAccount as String] as? String }
            .filter { $0 == base || $0.hasPrefix(base + "-generation-") }
            .sorted()
    }
    #endif
}

enum EngineCommand: Sendable {
    case saveRoutine(String?, String, [ExerciseDraft])
    case deleteRoutine(String)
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
    private var context: (directory: URL, database: URL, account: String)?
    private var testID: UUID?
    private var checkpoint: @Sendable (String) throws -> Void = { _ in }

    init() {
        #if DEBUG
        if let value = ProcessInfo.processInfo.environment["ROOK_TEST_ID"] {
            testID = UUID(uuidString: value)
            if testID != nil, let point = ProcessInfo.processInfo.environment["ROOK_RESTORE_TEST_BOUNDARY"] {
                checkpoint = { name in
                    if name == point {
                        NotificationCenter.default.post(name: .init("RookRecoveryTestBoundary"), object: name)
                        while true { Thread.sleep(forTimeInterval: 1) }
                    }
                }
            }
        }
        #endif
    }

    #if DEBUG
    init(testID: UUID, checkpoint: @escaping @Sendable (String) throws -> Void = { _ in }) {
        self.testID = testID
        self.checkpoint = checkpoint
    }
    #endif

    private func location() throws -> (directory: URL, database: URL, account: String) {
        if let context { return context }
        let support = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask,
            appropriateFor: nil, create: true
        )
        var directory = support.appendingPathComponent("Rook", isDirectory: true)
        var account = "database-key"
        #if DEBUG
        if let uuid = testID {
            directory = support.appendingPathComponent("RookUITests", isDirectory: true)
                .appendingPathComponent(uuid.uuidString.lowercased(), isDirectory: true)
            account = "test-\(uuid.uuidString.lowercased())"
        } else if ProcessInfo.processInfo.environment["ROOK_TEST_ID"] != nil {
            throw StorageFailure.message("Invalid isolated test-store identifier.")
        }
        #endif
        try FileManager.default.createDirectory(
            at: directory, withIntermediateDirectories: true,
            attributes: [.protectionKey: FileProtectionType.complete]
        )
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try directory.setResourceValues(values)
        let value = (directory, directory.appendingPathComponent("rook.sqlite"), account)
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

    private func account(_ reference: StoreReference) throws -> String {
        let base = try location().account
        return reference.keyGeneration.map { "\(base)-generation-\($0)" } ?? base
    }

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
        guard let key = try DeviceKey.read(account: account(reference)) else {
            throw StorageFailure.recovery("This encrypted database has no device key. Restore a passphrase-encrypted backup.")
        }
        let opened = try library { try RookEngine.open(path: database.path, key: key) }
        try files.protect(database)
        try files.protectKeyCheck(of: database)
        return opened
    }

    /// Turns a refusal from the shared library code into the message the person sees. A busy library
    /// is tried once more after a short wait; no refusal creates, deletes or replaces anything.
    private func library(_ body: () throws -> RookEngine) throws -> RookEngine {
        do {
            return try body()
        } catch RookError.Library(refusal: .busy, message: _) {
            Thread.sleep(forTimeInterval: 0.3)
            do { return try body() } catch let RookError.Library(refusal, _) {
                throw StorageFailure.recovery(refusal.message)
            }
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
        let reference = selector?.store ?? .legacy
        let path = try files.database(reference)
        let preparationOnly = try files.hasOnlyPreparationMetadata()
        let existingDestination = try files.exists(path)
        if selector == nil, try files.hasArtifacts(),
           operation?.selectedBefore != .legacy,
           !(operation == nil && preparationOnly && existingDestination) {
            throw StorageFailure.recovery("Recovery artifacts exist without a valid store selector. Restore a backup; existing files were retained.")
        }
        let opened: RookEngine
        if !(try files.exists(path)), selector == nil, operation == nil,
           !(try files.hasArtifacts()), allowInitialization {
            let context = try location()
            guard try DeviceKey.read(account: context.account) == nil else {
                throw StorageFailure.recovery("A device key exists without its database. Restore a backup; no blank database was created.")
            }
            // Checked before the Keychain changes: the shared create would refuse these anyway.
            guard !(try files.hasLibraryLeftovers(of: path)) else {
                throw StorageFailure.recovery("Files from an earlier library remain without its database. Restore an encrypted backup; nothing was changed.")
            }
            let key = try DeviceKey.generate()
            try DeviceKey.save(key, account: context.account)
            var created: RookEngine?
            #if DEBUG
            let fixture = testID == nil ? nil : ProcessInfo.processInfo.environment["ROOK_FIXTURE"]
            if let fixture { created = try TestFixture.library(named: fixture, path: path.path, key: key) }
            #endif
            opened = try created ?? library { try RookEngine.create(path: path.path, key: key) }
            try files.protect(path)
            try files.protectKeyCheck(of: path)
            #if DEBUG
            if let fixture { try TestFixture.seed(named: fixture, into: opened) }
            #endif
        } else {
            opened = try openSelected(reference)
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
                try cleanup(cleanupOperation, selected: reference, verified: matched)
            } catch {
                result.warnings.append("Your journal is readable, but recovery cleanup needs attention. \(error.localizedDescription)")
            }
        }
        if operation == nil, selector == nil, try files.hasArtifacts() {
            result.warnings.append("Restore stopped before its preparation intent was committed. Your original journal is open; reselect the backup to retry.")
        }
        if operation?.unknownOriginal == true {
            result.warnings.append("Unrecognized original recovery artifacts were retained; their cleanup needs reviewed provenance.")
        }
        engine = opened
        mutationBlocked = false
        return result
    }

    private func cleanup(_ operation: RestoreOperation, selected: StoreReference, verified: Bool) throws {
        let files = try files()
        guard try files.readOperation() == operation,
              (try files.readSelector()?.store ?? .legacy) == selected else {
            throw StorageFailure.recovery("Recovery cleanup was blocked by changed metadata.")
        }
        var references = operation.obsolete
        if verified && !operation.unknownOriginal {
            if let original = operation.original { references.append(original) }
            references.append(operation.selectedBefore)
        } else { references.append(operation.target) }
        var unusedAccounts: Set<String> = []
        for reference in references where reference != selected && (verified || reference != operation.original) {
            guard try files.readOperation() == operation,
                  (try files.readSelector()?.store ?? .legacy) == selected else {
                throw StorageFailure.recovery("Recovery cleanup was blocked by changed metadata.")
            }
            try files.removeStore(reference)
            // Every library has its own key (spec 008, D3), and an unknown original is never in this
            // list, so each removed library's key goes with it.
            if reference.keyGeneration != selected.keyGeneration {
                unusedAccounts.insert(try account(reference))
            }
        }
        for unused in unusedAccounts {
            guard try files.readOperation() == operation,
                  (try files.readSelector()?.store ?? .legacy) == selected else {
                throw StorageFailure.recovery("Key cleanup was blocked by changed recovery metadata.")
            }
            try checkpoint("key.beforeRemove")
            try DeviceKey.remove(account: unused)
        }
        for file in [files.selector.appendingPathExtension("pending"), files.operation.appendingPathExtension("pending")] {
            if try files.exists(file) { try files.remove(file) }
        }
        try files.remove(files.operation)
    }

    func close(expectedEpoch: UInt64? = nil) throws {
        if let expectedEpoch { try checkEpoch(expectedEpoch) }
        if let engine { try engine.close() }
        engine = nil
    }

    #if DEBUG
    func testLocation() throws -> (URL, String) {
        let context = try location()
        return (context.directory, context.account)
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
        switch command {
        case .saveRoutine(let id, let name, let exercises):
            snapshot = try engine.saveRoutine(id: id, name: name, exercises: exercises)
        case .deleteRoutine(let id): snapshot = try engine.deleteRoutine(id: id)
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
        }
        var result = update(snapshot)
        result.createdExerciseId = createdExerciseId
        return result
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
            let current = selection?.store ?? .legacy
            let id = attemptId
            // Every restore goes into a new library beside the current one, with a new key
            // (vault format "Restoring"; spec 008, D3). Nothing is written into the open library.
            try close()
            let key = try DeviceKey.generate()
            let target = StoreReference(generation: id, keyGeneration: id)
            for reference in prior?.obsolete ?? [] where reference != current && reference != prior?.original {
                try files.removeStore(reference)
                if reference.keyGeneration != nil, reference.keyGeneration != current.keyGeneration,
                   reference.keyGeneration != prior?.original?.keyGeneration {
                    try DeviceKey.remove(account: account(reference))
                }
            }
            var obsolete: [StoreReference] = []
            if let prior, prior.target != current, prior.target != prior.original {
                // The candidate was never selected; a confirmed valid retry may discard it.
                try files.removeStore(prior.target)
                if prior.target.keyGeneration != nil, prior.target.keyGeneration != current.keyGeneration,
                   prior.target.keyGeneration != prior.original?.keyGeneration {
                    try DeviceKey.remove(account: account(prior.target))
                }
            }
            if let prior, prior.target == current, current != prior.original { obsolete.append(current) }
            obsolete = obsolete.reduce(into: []) { if !$0.contains($1) { $0.append($1) } }
            guard obsolete.count <= 4 else { throw StorageFailure.recovery("Retained recovery cleanup must finish before another retry.") }
            let original: StoreReference?
            if unknown || prior?.unknownOriginal == true { original = nil }
            else if let prior { original = prior.original }
            else { original = (try files.exists(try files.database(current))) ? current : nil }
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
            try files.protect(database)
            try files.protectKeyCheck(of: database)
            try files.synchronize(database)
            try files.synchronize(database.deletingLastPathComponent())
            try files.synchronize(database.deletingLastPathComponent().deletingLastPathComponent())
            try checkpoint("restore.afterPrepare")
            operation.phase = .savingKey
            try files.write(operation, to: files.operation)
            try checkpoint("key.beforeSave")
            try DeviceKey.save(key, account: account(target))
            guard try DeviceKey.read(account: account(target)) == key else { throw StorageFailure.unavailable }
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
