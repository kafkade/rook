import Foundation
import RookKit
import SwiftUI
import XCTest
@testable import Rook

private actor TestRestNotifications: RestNotifications {
    private let fails: Bool
    private var hold: Bool
    private var continuation: CheckedContinuation<Void, Never>?
    private var events: [String] = []
    private var details: [String?] = []

    init(fails: Bool = false, hold: Bool = false) {
        self.fails = fails
        self.hold = hold
    }

    func authorized() async -> Bool { true }

    func schedule(after interval: TimeInterval, detail: String?) async throws {
        events.append("attempt")
        details.append(detail)
        if hold {
            hold = false
            await withCheckedContinuation { continuation = $0 }
        }
        if fails { throw StorageFailure.message("Synthetic notification failure") }
        events.append("add")
    }

    func withdraw() async { events.append("withdraw") }
    func recorded() -> [String] { events }
    func recordedDetails() -> [String?] { details }
    func release() { continuation?.resume(); continuation = nil }
}

/// Records Live Activity requests; content never reaches a real activity.
private actor TestRestActivities: RestActivities {
    private var shown: RestSurface?
    private(set) var events: [String] = []

    func isPresenting() async -> Bool { shown != nil }

    func show(_ surface: RestSurface, allowRequest: Bool) async throws {
        guard shown != nil || allowRequest else { return }
        shown = surface
        events.append("show:\(surface.label ?? "generic")")
    }

    func endAll() async {
        shown = nil
        events.append("end")
    }

    func current() -> RestSurface? { shown }
    func recorded() -> [String] { events }
}

/// Holds one repository write until released, so a test can type while it is in flight.
private final class WriteGate: @unchecked Sendable {
    private let lock = NSLock()
    private let held = DispatchSemaphore(value: 0)
    private var armed = false
    private var reached = false

    var entered: Bool { lock.withLock { reached } }
    func arm() { lock.withLock { armed = true } }
    func release() { held.signal() }

    func pass() {
        let wait = lock.withLock { () -> Bool in
            guard armed else { return false }
            armed = false
            reached = true
            return true
        }
        if wait { held.wait() }
    }
}

/// A value a `@Sendable` checkpoint closure reads and a test sets.
private final class Shared<Value>: @unchecked Sendable {
    private let lock = NSLock()
    private var stored: Value
    init(_ value: Value) { stored = value }
    var value: Value {
        get { lock.withLock { stored } }
        set { lock.withLock { stored = newValue } }
    }
}

/// Flips one bit in page 1 of every restored candidate under `root`, so safe opening refuses it.
private func damageCandidates(under root: URL) throws {
    let stores = root.appendingPathComponent("stores", isDirectory: true)
    for name in try FileManager.default.contentsOfDirectory(atPath: stores.path) {
        let path = stores.appendingPathComponent(name).appendingPathComponent("rook.sqlite")
        var bytes = try Data(contentsOf: path)
        bytes[200] ^= 1
        try bytes.write(to: path)
    }
}

@MainActor
final class RecoveryTests: XCTestCase {
    private let phrase = "synthetic native recovery passphrase"

    private struct Fixture {
        let repository: RookRepository
        let root: URL
        let account: String
    }

    private func fixture(checkpoint: @escaping @Sendable (String) throws -> Void = { _ in }) async throws -> Fixture {
        let repository = RookRepository(testID: UUID(), checkpoint: checkpoint)
        let (root, account) = try await repository.testLocation()
        addTeardownBlock {
            try await repository.close()
            try DeviceKey.removeFixtureAccounts(base: account)
            if FileManager.default.fileExists(atPath: root.path) {
                try FileManager.default.removeItem(at: root)
            }
        }
        return Fixture(repository: repository, root: root, account: account)
    }

    private func seedOriginal(_ fixture: Fixture) async throws -> StoreUpdate {
        _ = try await fixture.repository.open()
        return try await fixture.repository.perform(.saveRoutine(nil, "Synthetic original", [
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic press", sets: 2, reps: 8, weightKg: 42.5, restSeconds: 90)
        ]), expectedEpoch: 0)
    }

    private func backup(_ fixture: Fixture, alerts: Bool = false) throws -> Data {
        let path = fixture.root.appendingPathComponent("synthetic-source.sqlite")
        let engine = try RookEngine.create(path: path.path, key: Data(repeating: 83, count: 32))
        let routine = try XCTUnwrap(engine.saveRoutine(id: nil, name: "Synthetic restored", exercises: [
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic row", sets: 2, reps: 10, weightKg: 20, restSeconds: 60)
        ]).routines.first)
        let active = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active)
        let set = try XCTUnwrap(active.exercises.first?.sets.first)
        _ = try engine.updateSet(setId: set.id, patch: .weight(25, unit: .kg, reps: 9), completed: true)
        _ = try engine.finishWorkout()
        let resumed = try XCTUnwrap(engine.startWorkout(routineId: routine.id).active)
        let resumedSet = try XCTUnwrap(resumed.exercises.first?.sets.first)
        _ = try engine.setCompleted(setId: resumedSet.id, completed: true)
        _ = try engine.updatePreferences(patch: PreferencesPatch(unit: .lb, restAlerts: alerts, effortScale: .off))
        let data = try engine.exportBackup(passphrase: phrase)
        try engine.close()
        try RecoveryFiles(root: fixture.root).remove(path)
        try RecoveryFiles(root: fixture.root).remove(RecoveryFiles.keyCheck(of: path))
        return data
    }

    private func assertMatches(_ fixture: Fixture, _ data: Data) throws {
        let files = RecoveryFiles(root: fixture.root)
        let reference = try files.readSelector()?.store ?? .legacy
        let account = reference.keyGeneration.map { "\(fixture.account)-generation-\($0)" } ?? fixture.account
        let key = try XCTUnwrap(DeviceKey.read(account: account))
        let engine = try RookEngine.open(path: files.database(reference).path, key: key)
        XCTAssertTrue(try engine.matchesBackup(ciphertext: data, passphrase: phrase))
        try engine.close()
    }

    func testMetadataAtomicReplacementAndSynchronization() async throws {
        for point in ["metadata.beforeWrite", "metadata.afterWrite", "metadata.afterSync", "selector.afterRename", "metadata.afterDirectorySync"] {
            let fixture = try await fixture()
            let files = RecoveryFiles(root: fixture.root)
            try files.write(StoreSelector(store: .legacy), to: files.selector)
            let generation = UUID().uuidString.lowercased()
            let reference = StoreReference(generation: generation, keyGeneration: generation)
            let failing = RecoveryFiles(root: fixture.root, checkpoint: { name in
                if name == point { throw StorageFailure.message("Synthetic write failure") }
            })
            XCTAssertThrowsError(try failing.write(StoreSelector(store: reference), to: files.selector))
            let selected = try XCTUnwrap(files.readSelector())
            XCTAssertEqual(selected.store, point == "selector.afterRename" || point == "metadata.afterDirectorySync" ? reference : .legacy)
            #if !targetEnvironment(simulator)
            let protection = try FileManager.default.attributesOfItem(atPath: files.selector.path)[.protectionKey] as? String
            XCTAssertEqual(protection, FileProtectionType.complete.rawValue)
            #endif
            XCTAssertEqual(try files.selector.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup, true)
        }
    }

    func testMetadataRejectsUnknownOversizedAndSymlinkedState() async throws {
        let fixture = try await fixture()
        let files = RecoveryFiles(root: fixture.root)
        for text in [
            "{\"version\":1,\"store\":{},\"extra\":true}",
            "{\"version\":2,\"store\":{}}",
            "{\"version\":1,\"store\":{\"generation\":\"../outside\"}}",
            "{\"version\":1,\"store\":{\"extra\":true}}",
            "{\"version\":"
        ] {
            try Data(text.utf8).write(to: files.selector)
            XCTAssertThrowsError(try files.readSelector())
        }
        try Data(repeating: 32, count: 8193).write(to: files.selector)
        XCTAssertThrowsError(try files.readSelector())
        try files.remove(files.selector)
        try FileManager.default.createSymbolicLink(at: files.selector, withDestinationURL: fixture.root.appendingPathComponent("elsewhere"))
        XCTAssertThrowsError(try files.readSelector())
        XCTAssertThrowsError(try files.write(StoreSelector(store: .legacy), to: files.selector))
    }

    func testEveryLibraryRefusalHasAMessageWithoutAPath() {
        let refusals: [LibraryRefusal] = [
            .unsafeDatabaseCode, .notFound, .notEncrypted, .probablyWrongKey, .probablyDamaged,
            .wrongKeyOrDamaged, .needsRepair, .busy, .cantWrite, .alreadyExists, .earlierBuild,
            .newerBuild, .notRook, .failed
        ]
        for refusal in refusals {
            XCTAssertFalse(refusal.message.isEmpty, "\(refusal)")
            XCTAssertFalse(refusal.message.contains("/"), "\(refusal)")
            XCTAssertFalse(refusal.message.localizedCaseInsensitiveContains("delete"), "\(refusal)")
        }
    }

    private func libraryFiles(_ root: URL) throws -> [String: Data] {
        var files: [String: Data] = [:]
        for name in try FileManager.default.contentsOfDirectory(atPath: root.path) where name.hasPrefix("rook.sqlite") {
            files[name] = try Data(contentsOf: root.appendingPathComponent(name))
        }
        return files
    }

    func testAWrongDeviceKeyIsExplainedAndChangesNothing() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        try await fixture.repository.close()
        let other = try DeviceKey.generate()
        try DeviceKey.remove(account: fixture.account)
        try DeviceKey.save(other, account: fixture.account)
        let before = try libraryFiles(fixture.root)
        XCTAssertEqual(Set(before.keys), ["rook.sqlite", "rook.sqlite.kchk"])
        do {
            _ = try await fixture.repository.open()
            XCTFail("A wrong key opened the library")
        } catch StorageFailure.recovery(let message) {
            XCTAssertEqual(message, LibraryRefusal.probablyWrongKey.message)
        }
        XCTAssertEqual(try libraryFiles(fixture.root), before)
        XCTAssertEqual(try DeviceKey.read(account: fixture.account), other)
    }

    func testAMissingKeyCheckIsRewrittenAndProtectedOnOpen() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        try await fixture.repository.close()
        let keyCheck = fixture.root.appendingPathComponent("rook.sqlite.kchk")
        try FileManager.default.removeItem(at: keyCheck)
        let reopened = try await fixture.repository.open()
        XCTAssertEqual(reopened.snapshot.routines.count, 1)
        XCTAssertTrue(reopened.warnings.isEmpty, "a repaired key check isn't shown")
        XCTAssertTrue(FileManager.default.fileExists(atPath: keyCheck.path))
        #if !targetEnvironment(simulator)
        let protection = try FileManager.default.attributesOfItem(atPath: keyCheck.path)[.protectionKey] as? String
        XCTAssertEqual(protection, FileProtectionType.complete.rawValue)
        #endif
        XCTAssertEqual(try keyCheck.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup, true)
    }

    func testEveryRestoreMakesANewLibraryWithANewKey() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        let files = RecoveryFiles(root: fixture.root)
        var previous = StoreReference.legacy
        var previousKey = try XCTUnwrap(DeviceKey.read(account: fixture.account))
        var epoch: UInt64 = 0
        for _ in 0..<2 {
            epoch = try await fixture.repository.beginRestore(expectedEpoch: epoch)
            guard case .restored = try await fixture.repository.restore(
                data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
            ) else { return XCTFail("The restore didn't complete") }
            let current = try XCTUnwrap(files.readSelector()?.store)
            let generation = try XCTUnwrap(current.generation)
            XCTAssertNotEqual(current, previous, "a restore never writes into the open library")
            XCTAssertEqual(current.keyGeneration, generation, "each restored library has its own key")
            let key = try XCTUnwrap(DeviceKey.read(account: "\(fixture.account)-generation-\(generation)"))
            XCTAssertNotEqual(key, previousKey)
            let library = try files.database(current)
            XCTAssertTrue(FileManager.default.fileExists(atPath: library.path + ".kchk"))
            let replaced = try files.database(previous)
            for suffix in ["", "-journal", ".kchk"] {
                XCTAssertFalse(FileManager.default.fileExists(atPath: replaced.path + suffix), "replaced \(suffix)")
            }
            let replacedAccount = previous.keyGeneration.map { "\(fixture.account)-generation-\($0)" } ?? fixture.account
            XCTAssertNil(try DeviceKey.read(account: replacedAccount), "the replaced library's key is removed")
            try assertMatches(fixture, data)
            (previous, previousKey) = (current, key)
        }
    }

    func testLibraryLeftoversWithoutADatabaseChangeNeitherFilesNorKeychain() async throws {
        for leftover in ["rook.sqlite.kchk", "rook.sqlite-journal"] {
            let fixture = try await fixture()
            try FileManager.default.createDirectory(at: fixture.root, withIntermediateDirectories: true)
            try Data("synthetic leftover".utf8).write(to: fixture.root.appendingPathComponent(leftover))
            let before = try libraryFiles(fixture.root)
            do {
                _ = try await fixture.repository.open()
                XCTFail("\(leftover): a blank library was created")
            } catch StorageFailure.recovery {}
            XCTAssertEqual(try libraryFiles(fixture.root), before, leftover)
            XCTAssertNil(try DeviceKey.read(account: fixture.account), "\(leftover): no key was saved")
        }
    }

    func testCleanupRemovesFilesSharedCreateLeftInACandidate() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-cleanup-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let generation = UUID().uuidString.lowercased()
        let reference = StoreReference(generation: generation, keyGeneration: generation)
        let files = RecoveryFiles(root: root)
        let folder = try files.database(reference).deletingLastPathComponent()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for name in ["rook.sqlite.creating-a1b2", "rook.sqlite.creating-a1b2-journal", "rook.sqlite.kchk.tmp-c3"] {
            try Data("synthetic".utf8).write(to: folder.appendingPathComponent(name))
        }
        try files.removeStore(reference)
        XCTAssertFalse(FileManager.default.fileExists(atPath: folder.path))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data("synthetic".utf8).write(to: folder.appendingPathComponent("unexpected"))
        XCTAssertThrowsError(try files.removeStore(reference), "unexpected files are kept")
        try FileManager.default.removeItem(at: folder.appendingPathComponent("unexpected"))
        let lookalike = folder.appendingPathComponent("rook.sqlite.creating-folder", isDirectory: true)
        try FileManager.default.createDirectory(at: lookalike, withIntermediateDirectories: true)
        try Data("synthetic".utf8).write(to: lookalike.appendingPathComponent("kept"))
        XCTAssertThrowsError(try files.removeStore(reference), "a folder named like a shared file is kept")
        XCTAssertTrue(FileManager.default.fileExists(atPath: lookalike.appendingPathComponent("kept").path))
        try FileManager.default.removeItem(at: lookalike)
        let keyCheckFolder = folder.appendingPathComponent("rook.sqlite.kchk", isDirectory: true)
        try FileManager.default.createDirectory(at: keyCheckFolder, withIntermediateDirectories: true)
        try Data("synthetic".utf8).write(to: keyCheckFolder.appendingPathComponent("kept"))
        XCTAssertThrowsError(try files.removeStore(reference), "a folder named like a library file is kept")
        XCTAssertTrue(FileManager.default.fileExists(atPath: keyCheckFolder.appendingPathComponent("kept").path))
        XCTAssertThrowsError(try files.remove(keyCheckFolder), "remove never removes a folder")
        XCTAssertTrue(FileManager.default.fileExists(atPath: keyCheckFolder.appendingPathComponent("kept").path))
    }

    func testStoreReferencesNameOneGenerationForFilesAndKey() throws {
        let one = UUID().uuidString.lowercased(), other = UUID().uuidString.lowercased()
        XCTAssertNoThrow(try StoreReference.legacy.validate())
        XCTAssertNoThrow(try StoreReference(generation: one, keyGeneration: one).validate())
        XCTAssertThrowsError(try StoreReference(generation: one, keyGeneration: other).validate())
        XCTAssertThrowsError(try StoreReference(generation: one, keyGeneration: nil).validate())
    }

    func testAFailedRestoreAfterCorruptMetadataRemovesItsCandidatesKey() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "key.afterSave" {
                throw StorageFailure.message("Synthetic failure after the candidate's key was saved")
            }
        })
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let files = RecoveryFiles(root: fixture.root)
        try Data("{\"version\":9}".utf8).write(to: files.selector)
        try Data("broken".utf8).write(to: files.operation)
        let before = try DeviceKey.fixtureAccounts(base: fixture.account)
        XCTAssertEqual(before, [fixture.account])
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .notApplied = outcome else { return XCTFail("The interrupted restore was reported as \(outcome)") }
        XCTAssertEqual(try DeviceKey.fixtureAccounts(base: fixture.account), before, "the discarded candidate's key is removed")
        XCTAssertTrue(FileManager.default.fileExists(atPath: fixture.root.appendingPathComponent("rook.sqlite").path))
    }

    func testACandidateThatDoesntReopenIsNeverSelected() async throws {
        let root = Shared<URL?>(nil)
        let fixture = try await fixture(checkpoint: { name in
            if name == "key.afterSave", let root = root.value { try damageCandidates(under: root) }
        })
        root.value = fixture.root
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .notApplied(let update, _) = outcome else { return XCTFail("A damaged candidate was reported as \(outcome)") }
        XCTAssertEqual(update?.snapshot.routines.map(\.name), ["Synthetic original"])
        XCTAssertEqual(try RecoveryFiles(root: fixture.root).readSelector()?.store ?? .legacy, .legacy)
        XCTAssertEqual(try DeviceKey.fixtureAccounts(base: fixture.account), [fixture.account])
    }

    func testACandidateWhoseKeyIsGoneIsNeverSelected() async throws {
        let base = Shared<String?>(nil)
        let fixture = try await fixture(checkpoint: { name in
            if name == "key.afterSave", let base = base.value {
                for account in try DeviceKey.fixtureAccounts(base: base) where account != base {
                    try DeviceKey.remove(account: account)
                }
            }
        })
        base.value = fixture.account
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .notApplied(let update, _) = outcome else { return XCTFail("A keyless candidate was reported as \(outcome)") }
        XCTAssertEqual(update?.snapshot.routines.map(\.name), ["Synthetic original"])
        XCTAssertEqual(try RecoveryFiles(root: fixture.root).readSelector()?.store ?? .legacy, .legacy)
    }

    func testARetryAfterAnUnreadableCandidateRemovesThatCandidatesKey() async throws {
        let root = Shared<URL?>(nil)
        let fixture = try await fixture(checkpoint: { name in
            // Once: the first restore selects a candidate that then won't reopen.
            if name == "restore.afterActivate", let folder = root.value {
                root.value = nil
                try damageCandidates(under: folder)
            }
        })
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let files = RecoveryFiles(root: fixture.root)
        try Data("{\"version\":9}".utf8).write(to: files.selector)
        try Data("broken".utf8).write(to: files.operation)
        root.value = fixture.root
        var epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        guard case .needsRecovery = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The unreadable candidate wasn't reported") }
        XCTAssertEqual(try DeviceKey.fixtureAccounts(base: fixture.account).count, 2)
        epoch = try await fixture.repository.beginRestore(expectedEpoch: epoch)
        guard case .restored = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The retry didn't restore") }
        let selected = try XCTUnwrap(files.readSelector()?.store.keyGeneration)
        XCTAssertEqual(
            try DeviceKey.fixtureAccounts(base: fixture.account),
            [fixture.account, "\(fixture.account)-generation-\(selected)"].sorted(),
            "the unknown original's key stays; the unreadable candidate's key goes with its files"
        )
        try assertMatches(fixture, data)
    }

    func testMissingAndInvalidKeyRecoveryRetainsOriginalUntilReopen() async throws {
        for invalid in [false, true] {
            let fixture = try await fixture(checkpoint: { name in
                if name == "restore.afterReopen" { throw StorageFailure.unavailable }
            })
            _ = try await seedOriginal(fixture)
            let data = try backup(fixture)
            try await fixture.repository.close()
            try DeviceKey.remove(account: fixture.account)
            if invalid { try DeviceKey.saveInvalidFixture(account: fixture.account) }
            let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
            let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
            guard case .needsRecovery = outcome else { return XCTFail("Reopen failure was reported as success") }
            XCTAssertTrue(FileManager.default.fileExists(atPath: fixture.root.appendingPathComponent("rook.sqlite").path))
            if invalid { XCTAssertThrowsError(try DeviceKey.read(account: fixture.account)) }
            else { XCTAssertNil(try DeviceKey.read(account: fixture.account)) }
            let fresh = RookRepository(testID: try XCTUnwrap(UUID(uuidString: String(fixture.account.dropFirst(5)))))
            let reopened = try await fresh.open()
            XCTAssertEqual(reopened.recovery, .restored)
            XCTAssertFalse(FileManager.default.fileExists(atPath: fixture.root.appendingPathComponent("rook.sqlite").path))
            XCTAssertFalse(
                FileManager.default.fileExists(atPath: fixture.root.appendingPathComponent("rook.sqlite.kchk").path),
                "cleanup removes the replaced library's key check"
            )
            try assertMatches(fixture, data)
            try await fresh.close()
        }
    }

    // Split by phase and sharing one backup: each boundary costs several scrypt
    // passes, and one test over every boundary neared the per-test allowance on CI.
    func testReportedPreparationRestoreFailuresRemainRetryable() async throws {
        try await assertReportedRestoreFailuresRemainRetryable(at: [
            "metadata.beforeWrite", "metadata.afterWrite", "metadata.afterSync",
            "restore.beforePrepare", "restore.afterPrepare"
        ])
    }

    func testReportedActivationRestoreFailuresRemainRetryable() async throws {
        try await assertReportedRestoreFailuresRemainRetryable(at: [
            "key.beforeSave", "key.afterSave", "selector.beforeActivate",
            "selector.afterRename", "restore.afterActivate"
        ])
    }

    private func assertReportedRestoreFailuresRemainRetryable(at points: [String]) async throws {
        var shared: Data?
        for point in points {
            let fixture = try await fixture(checkpoint: { name in
                if name == point { throw StorageFailure.message("Synthetic restore failure") }
            })
            _ = try await seedOriginal(fixture)
            let data = try shared ?? backup(fixture)
            shared = data
            try await fixture.repository.close()
            try DeviceKey.remove(account: fixture.account)
            let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
            _ = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
            let fresh = RookRepository(testID: try XCTUnwrap(UUID(uuidString: String(fixture.account.dropFirst(5)))))
            do {
                _ = try await fresh.open()
                try assertMatches(fixture, data)
            } catch {
                XCTAssertTrue(FileManager.default.fileExists(atPath: fixture.root.appendingPathComponent("rook.sqlite").path))
                let retryEpoch = try await fresh.beginRestore(expectedEpoch: 0)
                let retried = try await fresh.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: retryEpoch)
                guard case .restored = retried else { return XCTFail("Valid backup retry failed at \(point)") }
                try assertMatches(fixture, data)
            }
            try await fresh.close()
        }
    }

    func testCleanupFailureIsWarningNotFailedRestore() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "cleanup.beforeRemove" { throw StorageFailure.message("Synthetic cleanup failure") }
        })
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .restored(let update) = outcome else { return XCTFail("Cleanup masked successful restore") }
        XCTAssertFalse(update.warnings.isEmpty)
        XCTAssertTrue(FileManager.default.fileExists(atPath: fixture.root.appendingPathComponent("rook.sqlite").path))
        try assertMatches(fixture, data)
    }

    func testClosedReadableOriginalReopensAfterPreparationFailure() async throws {
        for point in ["metadata.afterWrite", "restore.afterPrepare"] {
            let fixture = try await fixture(checkpoint: { name in
                if name == point { throw StorageFailure.message("Synthetic preparation failure") }
            })
            _ = try await seedOriginal(fixture)
            let original = try await fixture.repository.export(passphrase: phrase, expectedEpoch: 0)
            let data = try backup(fixture)
            try await fixture.repository.close()
            let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
            let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
            guard case .notApplied = outcome else { return XCTFail("Readable original was not preserved") }
            let fresh = RookRepository(testID: try XCTUnwrap(UUID(uuidString: String(fixture.account.dropFirst(5)))))
            _ = try await fresh.open()
            try assertMatches(fixture, original)
            try await fresh.close()
        }
    }

    func testPendingRestoreCannotMasqueradeAsANewRestore() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "cleanup.beforeRemove" { throw StorageFailure.message("Synthetic cleanup failure") }
        })
        _ = try await seedOriginal(fixture)
        let firstBackup = try backup(fixture)
        try await fixture.repository.close()
        let firstEpoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let first = try await fixture.repository.restore(data: firstBackup, passphrase: phrase, confirmed: true, expectedEpoch: firstEpoch)
        guard case .restored = first else { return XCTFail("First restore did not commit") }
        let selected = try RecoveryFiles(root: fixture.root).readSelector()
        let newBackup = try backup(fixture)
        for passphrase in ["wrong synthetic passphrase", phrase] {
            let nextEpoch = try await fixture.repository.beginRestore(expectedEpoch: passphrase == phrase ? firstEpoch + 1 : firstEpoch)
            let outcome = try await fixture.repository.restore(data: newBackup, passphrase: passphrase, confirmed: true, expectedEpoch: nextEpoch)
            guard case .notApplied = outcome else { return XCTFail("An earlier receipt falsely acknowledged a new backup") }
            XCTAssertEqual(try RecoveryFiles(root: fixture.root).readSelector(), selected)
            try assertMatches(fixture, firstBackup)
        }
    }

    func testRepeatedRecoveryPreservesOldestOriginalUntilVerification() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "cleanup.beforeRemove" { throw StorageFailure.message("Synthetic cleanup failure") }
        })
        _ = try await seedOriginal(fixture)
        let firstBackup = try backup(fixture)
        try await fixture.repository.close()
        try DeviceKey.remove(account: fixture.account)
        let firstEpoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let first = try await fixture.repository.restore(data: firstBackup, passphrase: phrase, confirmed: true, expectedEpoch: firstEpoch)
        guard case .restored = first else { return XCTFail("First restore failed") }
        let files = RecoveryFiles(root: fixture.root)
        let firstReference = try XCTUnwrap(files.readSelector()?.store)
        let keyGeneration = try XCTUnwrap(firstReference.keyGeneration)
        try await fixture.repository.close()
        try DeviceKey.remove(account: "\(fixture.account)-generation-\(keyGeneration)")
        let nextBackup = try backup(fixture)
        let fresh = RookRepository(testID: try XCTUnwrap(UUID(uuidString: String(fixture.account.dropFirst(5)))))
        let nextEpoch = try await fresh.beginRestore(expectedEpoch: 0)
        let next = try await fresh.restore(data: nextBackup, passphrase: phrase, confirmed: true, expectedEpoch: nextEpoch)
        guard case .restored = next else { return XCTFail("Replacement-device retry failed") }
        try assertMatches(fixture, nextBackup)
        XCTAssertFalse(try files.exists(files.database(.legacy)))
        XCTAssertFalse(try files.exists(files.database(firstReference)))
        try await fresh.close()
    }

    func testRejectedBackupAndCancelledBarrierPreserveOriginal() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        let before = try await fixture.repository.export(passphrase: phrase, expectedEpoch: 0)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: before, passphrase: "wrong synthetic passphrase", confirmed: true, expectedEpoch: epoch)
        guard case .notApplied = outcome else { return XCTFail("Invalid backup outcome is incorrect") }
        try assertMatches(fixture, before)
        let next = try await fixture.repository.beginRestore(expectedEpoch: epoch)
        _ = try await fixture.repository.cancelRestore(expectedEpoch: next)
        _ = try await fixture.repository.perform(.preferences(PreferencesPatch(unit: .lb, restAlerts: false)), expectedEpoch: next)
    }

    func testStaleEpochCannotMutateRestoredSameIDSet() async throws {
        let fixture = try await fixture()
        let original = try await seedOriginal(fixture)
        let routine = try XCTUnwrap(original.snapshot.routines.first)
        let active = try await fixture.repository.perform(.startWorkout(routine.id), expectedEpoch: 0)
        let set = try XCTUnwrap(active.snapshot.active?.exercises.first?.sets.first)
        let data = try await fixture.repository.export(passphrase: phrase, expectedEpoch: 0)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .restored = outcome else { return XCTFail("Restore failed") }
        do {
            _ = try await fixture.repository.perform(.updateSet(set.id, .weight(999, unit: .kg, reps: 99), nil), expectedEpoch: 0)
            XCTFail("Stale command wrote to a restored set")
        } catch StorageFailure.stale {}
        try assertMatches(fixture, data)
    }

    func testCorruptMetadataRecoveryPreservesUnknownArtifacts() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let files = RecoveryFiles(root: fixture.root)
        try Data("{\"version\":9}".utf8).write(to: files.selector)
        try Data("broken".utf8).write(to: files.operation)
        do { _ = try await fixture.repository.open(); XCTFail("Corrupt selector opened") }
        catch StorageFailure.recovery {}
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .restored(let update) = outcome else { return XCTFail("Valid backup could not recover corrupt metadata") }
        XCTAssertFalse(update.warnings.isEmpty)
        XCTAssertTrue(FileManager.default.fileExists(atPath: fixture.root.appendingPathComponent("rook.sqlite").path))
        try assertMatches(fixture, data)
    }

    func testRevertTypedDuringInFlightWriteStillSaves() async throws {
        let gate = WriteGate()
        let fixture = try await fixture { name in
            if name == "perform.beforeWrite" { gate.pass() }
        }
        let model = RookModel(repository: fixture.repository)
        await model.open()
        await model.addExample()
        let routine = try XCTUnwrap(model.snapshot?.routines.first)
        let started = await model.perform(.startWorkout(routine.id))
        XCTAssertTrue(started)
        let set = try XCTUnwrap(model.snapshot?.active?.exercises.first?.sets.first)
        let stored = SetFields(set: set, measure: .weightReps, settingsUnit: .kg, defaultDistanceUnit: .km)
        var raised = stored
        raised.reps = String(set.reps + 2)

        gate.arm()
        model.queueEdit(SetEdit(id: set.id, measure: .weightReps, fields: raised, baseline: stored))
        let first = Task { try await model.flushEdits() }
        for _ in 0..<250 where !gate.entered { try await Task.sleep(for: .milliseconds(20)) }
        XCTAssertTrue(gate.entered, "The first write is in flight")
        // Back to the original value while the first write is still being saved.
        model.queueEdit(SetEdit(id: set.id, measure: .weightReps, fields: stored, baseline: stored))
        gate.release()
        try await first.value
        try await model.flushEdits()

        XCTAssertTrue(model.edits.isEmpty)
        XCTAssertEqual(model.snapshot?.active?.exercises.first?.sets.first?.reps, set.reps)
    }

    func testCoveredCompletionClearsEditsButDefersSuccess() async throws {
        let fixture = try await fixture()
        let model = RookModel(repository: fixture.repository)
        await model.open()
        await model.addExample()
        let routine = try XCTUnwrap(model.snapshot?.routines.first)
        let started = await model.perform(.startWorkout(routine.id))
        XCTAssertTrue(started)
        let set = try XCTUnwrap(model.snapshot?.active?.exercises.first?.sets.first)
        model.queueEdit(SetEdit.weight(id: set.id, weight: "-", reps: "8", unit: .kg))
        let data = try backup(fixture)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .restored(let update) = outcome else { return XCTFail("Restore failed") }
        model.sceneChanged(.inactive)
        model.showsRestore = true
        await model.testCompleteRestore(update)
        XCTAssertTrue(model.edits.isEmpty)
        XCTAssertTrue(model.showsRestore)
        XCTAssertNotEqual(model.issue?.title, "Backup restored")
        model.sceneChanged(.active)
        for _ in 0..<100 where model.showsRestore {
            try await Task.sleep(for: .milliseconds(20))
        }
        XCTAssertFalse(model.showsRestore)
        XCTAssertEqual(model.issue?.title, "Backup restored")
        try assertMatches(fixture, data)
    }

    func testNotificationFailureDoesNotInvalidateRestoreAndExpiredAlertsStayOff() async throws {
        let fixture = try await fixture()
        let notifications = TestRestNotifications(fails: true)
        let model = RookModel(repository: fixture.repository, notifications: notifications)
        await model.open()
        let warning = await model.testRestAlert(end: Int64(Date().timeIntervalSince1970 * 1000) - 1000, enabled: true)
        XCTAssertNil(warning)
        let initialEvents = await notifications.recorded()
        XCTAssertFalse(initialEvents.contains("attempt"))
        let data = try backup(fixture, alerts: true)
        let file = fixture.root.appendingPathComponent("backup.rook.age")
        try data.write(to: file)
        let outcome = await model.restore(url: file, passphrase: phrase)
        guard case .restored? = outcome else { return XCTFail("Notification failure masked data success") }
        XCTAssertEqual(model.issue?.title, "Backup restored")
        XCTAssertTrue(model.issue?.message.contains("rest alert could not be scheduled") == true)
        XCTAssertEqual(try Data(contentsOf: file), data)
        try assertMatches(fixture, data)
    }

    func testRestoreDrainsOldNotificationAddsBeforeWithdrawal() async throws {
        let fixture = try await fixture()
        let original = try await seedOriginal(fixture)
        let routine = try XCTUnwrap(original.snapshot.routines.first)
        let active = try await fixture.repository.perform(.startWorkout(routine.id), expectedEpoch: 0)
        let set = try XCTUnwrap(active.snapshot.active?.exercises.first?.sets.first)
        _ = try await fixture.repository.perform(.setCompleted(set.id, true), expectedEpoch: 0)
        _ = try await fixture.repository.perform(.preferences(PreferencesPatch(unit: .kg, restAlerts: true)), expectedEpoch: 0)
        let data = try backup(fixture, alerts: true)
        let file = fixture.root.appendingPathComponent("backup.rook.age")
        try data.write(to: file)
        let notifications = TestRestNotifications(hold: true)
        let model = RookModel(repository: fixture.repository, notifications: notifications)
        let opening = Task { await model.open() }
        for _ in 0..<100 {
            if await notifications.recorded().contains("attempt") { break }
            try await Task.sleep(for: .milliseconds(10))
        }
        let restoring = Task { await model.restore(url: file, passphrase: phrase) }
        try await Task.sleep(for: .milliseconds(20))
        await notifications.release()
        let outcome = await restoring.value
        await opening.value
        guard case .restored? = outcome else { return XCTFail("Notification drain blocked restore") }
        let events = await notifications.recorded()
        XCTAssertEqual(events, ["withdraw", "attempt", "add", "withdraw", "withdraw", "attempt", "add"])
        try assertMatches(fixture, data)
    }

    func testLockScreenRestSurfacesFollowPrivacyAndEndWithTheWorkout() async throws {
        let fixture = try await fixture()
        let original = try await seedOriginal(fixture)
        let routine = try XCTUnwrap(original.snapshot.routines.first)
        let active = try await fixture.repository.perform(.startWorkout(routine.id), expectedEpoch: 0)
        let set = try XCTUnwrap(active.snapshot.active?.exercises.first?.sets.first)
        _ = try await fixture.repository.perform(.setCompleted(set.id, true), expectedEpoch: 0)
        _ = try await fixture.repository.perform(.preferences(PreferencesPatch(restAlerts: true)), expectedEpoch: 0)
        let notifications = TestRestNotifications()
        let activities = TestRestActivities()
        let model = RookModel(repository: fixture.repository, notifications: notifications, activities: activities)
        await model.open()
        var surface = await activities.current()
        XCTAssertNotNil(surface, "Resting shows the Live Activity by default")
        XCTAssertNil(surface?.label, "Default Lock Screen content names no exercise")
        XCTAssertNotNil(surface?.start)
        var details = await notifications.recordedDetails()
        XCTAssertEqual(details, [nil], "Default rest alerts name no exercise")

        var done = await model.perform(.preferences(PreferencesPatch(lockScreenDetail: true)))
        XCTAssertTrue(done)
        surface = await activities.current()
        XCTAssertEqual(surface?.label, "Synthetic press", "Opting in names the exercise")
        details = await notifications.recordedDetails()
        XCTAssertEqual(details.last, "Synthetic press")

        // Under the privacy cover, Lock Screen content may only end or turn generic.
        model.sceneChanged(.inactive)
        _ = await model.testSyncRest()
        surface = await activities.current()
        XCTAssertNotNil(surface)
        XCTAssertNil(surface?.label, "Covered updates never add the exercise name")
        model.sceneChanged(.active)
        for _ in 0..<100 {
            if await activities.current()?.label != nil { break }
            try await Task.sleep(for: .milliseconds(20))
        }
        surface = await activities.current()
        XCTAssertEqual(surface?.label, "Synthetic press", "Activation restores the opted-in name")

        done = await model.perform(.preferences(PreferencesPatch(restLiveActivity: false)))
        XCTAssertTrue(done)
        surface = await activities.current()
        XCTAssertNil(surface, "Turning the Live Activity off ends it")
        done = await model.perform(.preferences(PreferencesPatch(restLiveActivity: true)))
        XCTAssertTrue(done)
        surface = await activities.current()
        XCTAssertNotNil(surface)

        done = await model.perform(.pause)
        XCTAssertTrue(done)
        surface = await activities.current()
        XCTAssertNil(surface, "Pausing ends the Live Activity")
        done = await model.perform(.resume)
        XCTAssertTrue(done)
        done = await model.perform(.setCompleted(set.id, false))
        XCTAssertTrue(done)
        done = await model.perform(.setCompleted(set.id, true))
        XCTAssertTrue(done)
        surface = await activities.current()
        XCTAssertNotNil(surface, "A new rest shows it again")

        await model.finishWorkout()
        XCTAssertNil(model.snapshot?.active)
        surface = await activities.current()
        XCTAssertNil(surface, "No Live Activity outlives the workout")
        let events = await notifications.recorded()
        XCTAssertEqual(events.last, "withdraw", "No rest alert outlives the workout")
    }
}
