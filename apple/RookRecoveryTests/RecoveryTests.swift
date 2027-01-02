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

/// A Keychain that answers with fixed results, for outcomes a simulator can't produce.
private struct ScriptedKeychain: KeychainStore {
    var save: SaveResult = .failed(errSecNotAvailable)
    var read: ReadResult = .missing
    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult { save }
    func read(_ item: KeychainItem, prompt: String?) -> ReadResult { read }
    func delete(_ item: KeychainItem) -> DeleteResult { .failed(errSecNotAvailable) }
    func exists(_ item: KeychainItem) -> ExistsResult { .failed(errSecNotAvailable) }
    func list(service: String, accessGroup: String) -> ListResult { .failed(errSecNotAvailable) }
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

/// Flips one bit in page 1 of every library under `root` except `original`, so safe opening refuses
/// the restored candidates.
private func damageCandidates(under root: URL, except original: StoreReference) throws {
    let stores = root.appendingPathComponent("stores", isDirectory: true)
    for name in try FileManager.default.contentsOfDirectory(atPath: stores.path) where name != original.library {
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
        let id: UUID
        let root: URL
        /// The isolated store's Keychain service.
        let service: String
    }

    private func fixture(checkpoint: @escaping @Sendable (String) throws -> Void = { _ in }) async throws -> Fixture {
        let id = UUID()
        let repository = RookRepository(testID: id, checkpoint: checkpoint)
        let (root, service) = try await repository.testLocation()
        addTeardownBlock {
            try await repository.close()
            try DeviceKey.removeFixtureItems(service: service)
            if FileManager.default.fileExists(atPath: root.path) {
                try FileManager.default.removeItem(at: root)
            }
        }
        return Fixture(repository: repository, id: id, root: root, service: service)
    }

    /// The library the selector names.
    private func selected(_ fixture: Fixture) throws -> StoreReference {
        try XCTUnwrap(RecoveryFiles(root: fixture.root).readSelector()?.store)
    }

    private func database(_ fixture: Fixture, _ reference: StoreReference) throws -> URL {
        try RecoveryFiles(root: fixture.root).database(reference)
    }

    /// The Keychain item names of the isolated store, sorted.
    private func keys(_ fixture: Fixture) throws -> [String] {
        try DeviceKey.fixtureItems(service: fixture.service)
    }

    /// What inspecting `root` read back for each item. Storage that can't be read fails the test.
    private func inspected(_ root: URL, file: StaticString = #filePath, line: UInt = #line) -> [URL: Inspection] {
        switch FileProtector().inspect(root) {
        case .inspected(let report): return report
        case .unreadable(let reason):
            XCTFail("rook's storage couldn't be inspected: \(reason)", file: file, line: line)
            return [:]
        }
    }

    private func excludedFromBackup(_ file: URL, under root: URL) -> Bool? {
        inspected(root).first { $0.key.standardizedFileURL.path == file.standardizedFileURL.path }?
            .value.excludedFromBackup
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

    /// Checks the selected library through the repository that has it open: one process holds a
    /// library once (spec 013, research R2).
    private func assertMatches(
        _ repository: RookRepository, _ data: Data, file: StaticString = #filePath, line: UInt = #line
    ) async throws {
        let matches = try await repository.testMatches(data, passphrase: phrase)
        XCTAssertTrue(matches, "the selected library holds the backup", file: file, line: line)
    }

    func testMetadataAtomicReplacementAndSynchronization() async throws {
        for point in ["metadata.beforeWrite", "metadata.afterWrite", "metadata.afterSync", "selector.afterRename", "metadata.afterDirectorySync"] {
            let fixture = try await fixture()
            let files = RecoveryFiles(root: fixture.root)
            let first = try StoreReference.new()
            try files.write(StoreSelector(store: first), to: files.selector)
            let reference = try StoreReference.new()
            let failing = RecoveryFiles(root: fixture.root, checkpoint: { name in
                if name == point { throw StorageFailure.message("Synthetic write failure") }
            })
            XCTAssertThrowsError(try failing.write(StoreSelector(store: reference), to: files.selector))
            let selected = try XCTUnwrap(files.readSelector())
            XCTAssertEqual(selected.store, point == "selector.afterRename" || point == "metadata.afterDirectorySync" ? reference : first)
            #if !targetEnvironment(simulator)
            let protection = try FileManager.default.attributesOfItem(atPath: files.selector.path)[.protectionKey] as? String
            XCTAssertEqual(protection, FileProtectionType.complete.rawValue)
            #endif
            XCTAssertEqual(excludedFromBackup(files.selector, under: fixture.root), true)
        }
    }

    func testMetadataRejectsUnknownOversizedAndSymlinkedState() async throws {
        let fixture = try await fixture()
        let files = RecoveryFiles(root: fixture.root)
        for text in [
            "{\"version\":1,\"store\":{},\"extra\":true}",
            "{\"version\":2,\"store\":{}}",
            "{\"version\":1,\"store\":{\"generation\":\"../outside\"}}",
            "{\"version\":1,\"store\":{\"library\":\"../outside\"}}",
            "{\"version\":1,\"store\":{\"library\":\"0123456789ABCDEF0123456789ABCDEF\"}}",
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
        XCTAssertThrowsError(try files.write(StoreSelector(store: try StoreReference.new()), to: files.selector))
    }

    func testTheInfoPlistAccessGroupKeepsASharedKeychainItem() throws {
        let group = try XCTUnwrap(Bundle.main.object(forInfoDictionaryKey: "RookKeychainAccessGroup") as? String)
        XCTAssertFalse(group.isEmpty)
        XCTAssertFalse(group.contains("$("), "the build expanded the group")
        let library = try XCTUnwrap(LibraryID(bytes: Data(repeating: 7, count: 16)))
        let item = KeychainItem.databaseKey(
            library: library, service: "com.kafkade.rook.database.v1.probe-\(UUID().uuidString)",
            accessGroup: group, availability: .whileUnlocked
        )
        let keychain = SystemKeychain()
        defer { _ = keychain.delete(item) }
        XCTAssertEqual(keychain.save(Data(repeating: 9, count: 32), as: item, replacing: false), .saved)
        XCTAssertEqual(keychain.read(item, prompt: nil), .found(Data(repeating: 9, count: 32)))
        XCTAssertEqual(keychain.delete(item), .deleted)
        XCTAssertEqual(keychain.read(item, prompt: nil), .missing)
        print("RookKeychainAccessGroup expanded to a \(group.count)-character group")
    }

    func testEveryLibraryRefusalHasAMessageWithoutAPath() {
        let refusals: [LibraryRefusal] = [
            .unsafeDatabaseCode, .notFound, .notEncrypted, .probablyWrongKey, .probablyDamaged,
            .wrongKeyOrDamaged, .needsRepair, .busy, .cantWrite, .outOfSpace, .alreadyExists, .earlierBuild,
            .newerBuild, .notRook, .failed
        ]
        for refusal in refusals {
            XCTAssertFalse(refusal.message.isEmpty, "\(refusal)")
            XCTAssertFalse(refusal.message.contains("/"), "\(refusal)")
            XCTAssertFalse(refusal.message.localizedCaseInsensitiveContains("delete"), "\(refusal)")
        }
    }

    /// The selected library's files, or a folder's `rook.sqlite*` files, but kafkade-store's lease
    /// file, which taking the lease may create and which stays empty (spec 013, FR-004).
    private func libraryFiles(_ root: URL) throws -> [String: Data] {
        var files: [String: Data] = [:]
        for name in try FileManager.default.contentsOfDirectory(atPath: root.path) where name.hasPrefix("rook.sqlite") {
            let data = try Data(contentsOf: root.appendingPathComponent(name))
            if isLease(name) {
                XCTAssertTrue(data.isEmpty, "the lease file holds nothing")
                continue
            }
            files[name] = data
        }
        return files
    }

    /// kafkade-store's lease file beside a library (vault format L35).
    private func isLease(_ name: String) -> Bool { name.hasSuffix(".sqlite.lease") }

    func testAnUnreadableProtectionReportIsRefused() throws {
        // Storage that can't be read is refused, never taken as protected (spec 013, FR-004).
        for reason: Unreadable in [.missing, .notAFolder, .failed(Int(EACCES))] {
            XCTAssertThrowsError(try RecoveryFiles.verifyProtection(.unreadable(reason)), "\(reason)") { error in
                guard case StorageFailure.message(let message) = error else { return XCTFail("\(error)") }
                XCTAssertEqual(message, "rook’s storage couldn’t be checked. Unlock the device and retry.")
            }
        }
        let file = URL(fileURLWithPath: "/synthetic/stores/rook.sqlite")
        for protection: FileProtection? in [.complete, nil] {
            XCTAssertNoThrow(try RecoveryFiles.verifyProtection(.inspected([
                file: Inspection(protection: protection, excludedFromBackup: true)
            ])))
        }
        for inspection in [
            Inspection(protection: .complete, excludedFromBackup: false),
            Inspection(protection: .completeUnlessOpen, excludedFromBackup: true),
        ] {
            XCTAssertThrowsError(try RecoveryFiles.verifyProtection(.inspected([file: inspection])), "\(inspection)")
        }
    }

    func testAWrongDeviceKeyIsExplainedAndChangesNothing() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        try await fixture.repository.close()
        let other = try DeviceKey.generate()
        let library = try selected(fixture)
        try DeviceKey.remove(library, service: fixture.service)
        try DeviceKey.save(other, for: library, service: fixture.service)
        let folder = try database(fixture, library).deletingLastPathComponent()
        let before = try libraryFiles(folder)
        XCTAssertEqual(Set(before.keys), ["rook.sqlite", "rook.sqlite.kchk"])
        do {
            _ = try await fixture.repository.open()
            XCTFail("A wrong key opened the library")
        } catch StorageFailure.recovery(let message) {
            XCTAssertEqual(message, LibraryRefusal.probablyWrongKey.message)
        }
        XCTAssertEqual(try libraryFiles(folder), before)
        XCTAssertEqual(try DeviceKey.read(library, service: fixture.service), other)
    }

    func testAMissingKeyCheckIsRewrittenAndProtectedOnOpen() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        try await fixture.repository.close()
        let keyCheck = RecoveryFiles.keyCheck(of: try database(fixture, selected(fixture)))
        try FileManager.default.removeItem(at: keyCheck)
        let reopened = try await fixture.repository.open()
        XCTAssertEqual(reopened.snapshot.routines.count, 1)
        XCTAssertTrue(reopened.warnings.isEmpty, "a repaired key check isn't shown")
        XCTAssertTrue(FileManager.default.fileExists(atPath: keyCheck.path))
        #if !targetEnvironment(simulator)
        let protection = try FileManager.default.attributesOfItem(atPath: keyCheck.path)[.protectionKey] as? String
        XCTAssertEqual(protection, FileProtectionType.complete.rawValue)
        #endif
        XCTAssertEqual(excludedFromBackup(keyCheck, under: fixture.root), true)
    }

    func testEveryRestoreMakesANewLibraryWithANewKey() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        let files = RecoveryFiles(root: fixture.root)
        var previous = try selected(fixture)
        var previousKey = try XCTUnwrap(DeviceKey.read(previous, service: fixture.service))
        var epoch: UInt64 = 0
        for _ in 0..<2 {
            epoch = try await fixture.repository.beginRestore(expectedEpoch: epoch)
            guard case .restored = try await fixture.repository.restore(
                data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
            ) else { return XCTFail("The restore didn't complete") }
            let current = try selected(fixture)
            XCTAssertNotEqual(current, previous, "a restore never writes into the open library")
            let key = try XCTUnwrap(DeviceKey.read(current, service: fixture.service), "each restored library has its own key")
            XCTAssertNotEqual(key, previousKey)
            let library = try files.database(current)
            XCTAssertTrue(FileManager.default.fileExists(atPath: library.path + ".kchk"))
            let replaced = try files.database(previous)
            for suffix in ["", "-journal", ".kchk"] {
                XCTAssertFalse(FileManager.default.fileExists(atPath: replaced.path + suffix), "replaced \(suffix)")
            }
            // The replaced library's folder goes with its lease file; the selected one keeps its own
            // (spec 013, research R3).
            XCTAssertFalse(FileManager.default.fileExists(atPath: replaced.deletingLastPathComponent().path))
            XCTAssertTrue(FileManager.default.fileExists(atPath: library.path + ".lease"))
            XCTAssertNil(try DeviceKey.read(previous, service: fixture.service), "the replaced library's key is removed")
            XCTAssertEqual(try keys(fixture), ["database.\(current.library)"], "one key per library")
            try await assertMatches(fixture.repository, data)
            (previous, previousKey) = (current, key)
        }
    }

    /// Spec 016, D1 = A: a replaced library whose folder holds another file is removed through
    /// kafkade-store; the file and its folder stay, with one warning and no retry (research R4).
    func testAReplacedLibraryBesideAnotherFileIsRemovedWithOneWarning() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        let data = try backup(fixture)
        let files = RecoveryFiles(root: fixture.root)
        let previous = try selected(fixture)
        let replaced = try files.database(previous)
        let other = replaced.deletingLastPathComponent().appendingPathComponent("notes.txt")
        try Data("synthetic".utf8).write(to: other)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        guard case .restored(let update) = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The restore didn't complete") }
        XCTAssertEqual(update.warnings, [RookRepository.keptFolderNote], "one warning, without a path")
        XCTAssertFalse(RookRepository.keptFolderNote.contains(previous.library), "no library id")
        for suffix in ["", "-journal", ".kchk", ".lease"] {
            XCTAssertFalse(FileManager.default.fileExists(atPath: replaced.path + suffix), "replaced \(suffix)")
        }
        XCTAssertTrue(FileManager.default.fileExists(atPath: other.path), "the other file stays, with its folder")
        XCTAssertNil(try DeviceKey.read(previous, service: fixture.service), "the replaced library's key is removed")
        XCTAssertFalse(try files.exists(files.operation), "cleanup finished")
        try await assertMatches(fixture.repository, data)
        try await fixture.repository.close()
        let reopened = try await fixture.repository.open(expectedEpoch: epoch)
        XCTAssertEqual(reopened.warnings, [], "no warning again")
    }

    func testRootLibraryFilesFromEarlierBuildsChangeNeitherFilesNorKeychain() async throws {
        // An earlier build's library at the root is never opened, moved or replaced (spec 009, FR-003).
        for leftover in ["rook.sqlite", "rook.sqlite.kchk", "rook.sqlite-journal"] {
            let fixture = try await fixture()
            try FileManager.default.createDirectory(at: fixture.root, withIntermediateDirectories: true)
            try Data("synthetic leftover".utf8).write(to: fixture.root.appendingPathComponent(leftover))
            let before = try libraryFiles(fixture.root)
            do {
                _ = try await fixture.repository.open()
                XCTFail("\(leftover): a blank library was created")
            } catch StorageFailure.recovery {}
            XCTAssertEqual(try libraryFiles(fixture.root), before, leftover)
            XCTAssertEqual(try keys(fixture), [], "\(leftover): no key was saved")
        }
    }

    func testCleanupRemovesFilesSharedCreateLeftInACandidate() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-cleanup-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let reference = try StoreReference.new()
        let files = RecoveryFiles(root: root)
        let folder = try files.database(reference).deletingLastPathComponent()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let suffix = "0123456789abcdef"
        for name in ["rook.sqlite.creating-\(suffix)", "rook.sqlite.creating-\(suffix)-journal", "rook.sqlite.kchk.tmp-\(suffix)"] {
            try Data("synthetic".utf8).write(to: folder.appendingPathComponent(name))
        }
        let leaseFile = folder.appendingPathComponent("rook.sqlite.lease")
        try Data().write(to: leaseFile)
        XCTAssertEqual(try files.removeStore(reference), .removed)
        XCTAssertFalse(FileManager.default.fileExists(atPath: folder.path), "the lease file goes with the folder")
        // A library another holder has is busy past the lease's wait, and nothing is removed.
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data("synthetic".utf8).write(to: folder.appendingPathComponent("rook.sqlite.kchk.tmp-\(suffix)"))
        let held = try LibraryLease.exclusive(databasePath: files.database(reference).path)
        XCTAssertThrowsError(try files.removeStore(reference), "a held library is kept")
        held.release()
        XCTAssertTrue(FileManager.default.fileExists(atPath: folder.appendingPathComponent("rook.sqlite.kchk.tmp-\(suffix)").path))
        XCTAssertEqual(try files.removeStore(reference), .removed)
        XCTAssertFalse(FileManager.default.fileExists(atPath: folder.path))
        // Only kafkade-store's exact names are its own (spec 010). With anything else in the folder, the
        // store's names go and the rest stays with the folder (spec 016, D1 = A, research R5).
        for other in ["rook.sqlite.creating-a1b2", "unexpected", "rook.sqlite.creating-folder/kept"] {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try Data("synthetic".utf8).write(to: folder.appendingPathComponent("rook.sqlite.kchk.tmp-\(suffix)"))
            try Data().write(to: leaseFile)
            let kept = folder.appendingPathComponent(other)
            try FileManager.default.createDirectory(at: kept.deletingLastPathComponent(), withIntermediateDirectories: true)
            try Data("synthetic".utf8).write(to: kept)
            XCTAssertEqual(try files.removeStore(reference), .folderKept, other)
            XCTAssertTrue(FileManager.default.fileExists(atPath: kept.path), "\(other) is kept")
            XCTAssertFalse(FileManager.default.fileExists(atPath: leaseFile.path), "\(other): the lease file goes")
            XCTAssertFalse(
                FileManager.default.fileExists(atPath: folder.appendingPathComponent("rook.sqlite.kchk.tmp-\(suffix)").path),
                "\(other): the leftover goes"
            )
            try FileManager.default.removeItem(at: folder)
        }
        // A folder where the key check belongs stops the removal there, and its contents stay.
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let keyCheckFolder = folder.appendingPathComponent("rook.sqlite.kchk", isDirectory: true)
        try FileManager.default.createDirectory(at: keyCheckFolder, withIntermediateDirectories: true)
        try Data("synthetic".utf8).write(to: keyCheckFolder.appendingPathComponent("kept"))
        XCTAssertThrowsError(try files.removeStore(reference), "a folder named like a library file is kept")
        XCTAssertTrue(FileManager.default.fileExists(atPath: keyCheckFolder.appendingPathComponent("kept").path))
        XCTAssertThrowsError(try files.remove(keyCheckFolder), "remove never removes a folder")
        XCTAssertTrue(FileManager.default.fileExists(atPath: keyCheckFolder.appendingPathComponent("kept").path))
    }

    /// The folder an interrupted first launch leaves, as data-model.md "First-launch candidate" lists.
    private func firstLaunchFolder(
        _ fixture: Fixture, key: Data? = nil, leftovers: Bool = false, library: Bool = false, routine: Bool = false
    ) throws -> StoreReference {
        let reference = try StoreReference.new()
        let path = try database(fixture, reference)
        try FileManager.default.createDirectory(at: path.deletingLastPathComponent(), withIntermediateDirectories: true)
        if let key { try DeviceKey.save(key, for: reference, service: fixture.service) }
        if leftovers {
            for name in ["rook.sqlite.creating-0123456789abcdef", "rook.sqlite.kchk.tmp-0123456789abcdef"] {
                try Data("synthetic".utf8).write(to: path.deletingLastPathComponent().appendingPathComponent(name))
            }
        }
        if library, let key {
            let engine = try RookEngine.create(path: path.path, key: key)
            if routine {
                _ = try engine.saveRoutine(id: nil, name: "Synthetic kept", exercises: [
                    ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic squat", sets: 1, reps: 5, weightKg: 60, restSeconds: 90)
                ])
            }
            try engine.close()
        }
        return reference
    }

    func testAnInterruptedFirstLaunchFinishesOnTheNextLaunch() async throws {
        let cases: [(String, Bool, Bool, Bool)] = [
            ("folder only", false, false, false),
            ("folder and key", true, false, false),
            ("folder, key and leftovers", true, true, false),
            ("folder, key and a library", true, false, true),
        ]
        for (name, hasKey, leftovers, library) in cases {
            let fixture = try await fixture()
            let reference = try firstLaunchFolder(
                fixture, key: hasKey ? DeviceKey.generate() : nil, leftovers: leftovers, library: library, routine: library
            )
            let update = try await fixture.repository.open()
            XCTAssertEqual(update.snapshot.routines.count, library ? 1 : 0, "\(name): the library that was there is opened")
            XCTAssertEqual(try selected(fixture), reference, name)
            XCTAssertEqual(try keys(fixture), ["database.\(reference.library)"], "\(name): one key, for that library")
            let stores = fixture.root.appendingPathComponent("stores")
            XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: stores.path), [reference.library], name)
            let contents = try libraryFolderContents(databasePath: database(fixture, reference).path)
            XCTAssertEqual(contents.leftovers + contents.unexpected, [], "\(name): leftovers are gone")
            try await fixture.repository.close()
        }
    }

    func testAFirstLaunchFolderRookCantUseIsRefusedUnchanged() async throws {
        let cases: [(String, (Fixture) throws -> Void)] = [
            ("library files without a key", { fixture in
                let key = try DeviceKey.generate()
                let reference = try self.firstLaunchFolder(fixture, key: key, library: true)
                try DeviceKey.remove(reference, service: fixture.service)
            }),
            ("two library folders", { fixture in
                _ = try self.firstLaunchFolder(fixture, key: DeviceKey.generate())
                _ = try self.firstLaunchFolder(fixture, key: DeviceKey.generate())
            }),
            ("an unexpected file", { fixture in
                let reference = try self.firstLaunchFolder(fixture, key: DeviceKey.generate())
                try Data("synthetic".utf8).write(
                    to: self.database(fixture, reference).deletingLastPathComponent().appendingPathComponent("notes.txt")
                )
            }),
            // A folder an old library's removal kept (spec 016): still refused with none selected.
            ("a kept folder with only another file", { fixture in
                let reference = try self.firstLaunchFolder(fixture)
                try Data("synthetic".utf8).write(
                    to: self.database(fixture, reference).deletingLastPathComponent().appendingPathComponent("notes.txt")
                )
            }),
            ("a library under another key", { fixture in
                let reference = try self.firstLaunchFolder(fixture, key: DeviceKey.generate(), library: true)
                try DeviceKey.remove(reference, service: fixture.service)
                try DeviceKey.save(DeviceKey.generate(), for: reference, service: fixture.service)
            }),
        ]
        for (name, prepare) in cases {
            let fixture = try await fixture()
            try prepare(fixture)
            let before = try snapshotTree(fixture.root)
            let keysBefore = try keys(fixture)
            do {
                _ = try await fixture.repository.open()
                XCTFail("\(name): opened")
            } catch StorageFailure.recovery {}
            XCTAssertEqual(try snapshotTree(fixture.root), before, "\(name): files changed")
            XCTAssertEqual(try keys(fixture), keysBefore, "\(name): Keychain changed")
            XCTAssertNil(try RecoveryFiles(root: fixture.root).readSelector(), name)
        }

        // A locked Keychain is never a missing key: nothing is made.
        let fixture = try await fixture()
        _ = try firstLaunchFolder(fixture, key: DeviceKey.generate())
        let before = try snapshotTree(fixture.root)
        DeviceKey.useStore(ScriptedKeychain(read: .notAvailableNow))
        defer { DeviceKey.useStore(SystemKeychain()) }
        do {
            _ = try await fixture.repository.open()
            XCTFail("A locked Keychain resumed the first launch")
        } catch StorageFailure.unavailable {}
        XCTAssertEqual(try snapshotTree(fixture.root), before)
    }

    func testAMissingSelectedLibraryIsNeverRecreated() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        try await fixture.repository.close()
        let library = try selected(fixture)
        let folder = try database(fixture, library).deletingLastPathComponent()
        for name in try FileManager.default.contentsOfDirectory(atPath: folder.path) {
            try FileManager.default.removeItem(at: folder.appendingPathComponent(name))
        }
        do {
            _ = try await fixture.repository.open()
            XCTFail("A blank library replaced the missing one")
        } catch StorageFailure.recovery {}
        XCTAssertEqual(
            try FileManager.default.contentsOfDirectory(atPath: folder.path).filter { !isLease($0) }, [],
            "nothing was created but kafkade-store's empty lease file"
        )
        XCTAssertEqual(try keys(fixture), ["database.\(library.library)"], "the key item is untouched")
        XCTAssertEqual(try selected(fixture), library)
    }

    /// Every file under `root`, by relative path, with its contents; folders by name. Lease files
    /// are left out (spec 013, FR-004).
    private func snapshotTree(_ root: URL) throws -> [String: Data] {
        var tree: [String: Data] = [:]
        let enumerator = FileManager.default.enumerator(at: root, includingPropertiesForKeys: [.isDirectoryKey])
        while let url = enumerator?.nextObject() as? URL {
            let relative = String(url.path.dropFirst(root.path.count))
            let isFolder = try url.resourceValues(forKeys: [.isDirectoryKey]).isDirectory ?? false
            if !isFolder, isLease(url.lastPathComponent) {
                XCTAssertTrue(try Data(contentsOf: url).isEmpty, "the lease file holds nothing")
                continue
            }
            tree[relative] = isFolder ? Data() : try Data(contentsOf: url)
        }
        return tree
    }

    func testStoreReferencesNameALibraryByItsSixteenByteID() throws {
        let made = try StoreReference.new()
        XCTAssertNoThrow(try made.validate())
        XCTAssertNotEqual(made, try StoreReference.new())
        XCTAssertNotNil(try made.libraryID())
        for invalid in [UUID().uuidString.lowercased(), String(repeating: "A", count: 32), String(repeating: "0", count: 31), "../outside"] {
            XCTAssertThrowsError(try StoreReference(library: invalid).validate(), invalid)
        }
    }

    func testARestoredBackupBringsBackTheRoutineFoldersAndOrder() async throws {
        let fixture = try await fixture()
        let repository = fixture.repository
        _ = try await seedOriginal(fixture)
        let draft = [ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic press", sets: 2, reps: 8, weightKg: 40, restSeconds: 90)]
        for name in ["Synthetic upper", "Synthetic lower"] {
            _ = try await repository.perform(.saveRoutine(nil, name, draft), expectedEpoch: 0)
        }
        var snapshot = try await repository.perform(.createRoutineFolder("Synthetic block", moving: nil), expectedEpoch: 0).snapshot
        let block = try XCTUnwrap(snapshot.folders.first)
        _ = try await repository.perform(.createRoutineFolder("Synthetic deload", moving: nil), expectedEpoch: 0)
        for name in ["Synthetic upper", "Synthetic lower"] {
            let id = try XCTUnwrap(snapshot.routines.first { $0.name == name }?.id)
            _ = try await repository.perform(.moveRoutine(id, folder: block.id, index: 0), expectedEpoch: 0)
        }
        snapshot = try await repository.perform(.duplicateRoutine(try XCTUnwrap(snapshot.routines.first { $0.name == "Synthetic original" }?.id)), expectedEpoch: 0).snapshot
        let arranged = snapshot
        XCTAssertEqual(arranged.folders.map(\.name), ["Synthetic block", "Synthetic deload"])
        XCTAssertEqual(arranged.routines.map(\.name), ["Synthetic lower", "Synthetic upper", "Synthetic original", "Synthetic original copy"])
        let data = try await repository.export(passphrase: phrase, expectedEpoch: 0)
        _ = try await repository.perform(.deleteRoutineFolder(block.id, deletingRoutines: false), expectedEpoch: 0)
        _ = try await repository.perform(.renameRoutineFolder(arranged.folders[1].id, "Synthetic renamed"), expectedEpoch: 0)
        let epoch = try await repository.beginRestore(expectedEpoch: 0)
        guard case .restored(let update) = try await repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The restore didn't complete") }
        XCTAssertEqual(update.snapshot.folders, arranged.folders, "folders, their order and empty ones return")
        XCTAssertEqual(update.snapshot.routines.map(\.id), arranged.routines.map(\.id))
        XCTAssertEqual(update.snapshot.routines.map(\.folderId), arranged.routines.map(\.folderId))
    }

    func testTheKeyIsKeptByTheSharedKeychainUnderTheLibraryID() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        let first = try selected(fixture)
        let item = try DeviceKey.item(first, service: fixture.service)
        XCTAssertEqual(item.name, "database.\(first.library)")
        XCTAssertEqual(item.accessGroup, try DeviceKey.accessGroup())
        XCTAssertEqual(item.availability, .whileUnlocked)
        XCTAssertEqual(item.faceID, FaceID.notRequired)
        XCTAssertEqual(try keys(fixture), [item.name], "one item, named after the selected library")
        let data = try backup(fixture)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        guard case .restored = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The restore didn't complete") }
        let restored = try selected(fixture)
        XCTAssertEqual(try keys(fixture), ["database.\(restored.library)"], "the replaced library's item is gone")
    }

    func testAnExistingKeyItemIsNeverReplaced() async throws {
        let fixture = try await fixture()
        let reference = try StoreReference.new()
        let key = try DeviceKey.generate()
        try DeviceKey.save(key, for: reference, service: fixture.service)
        XCTAssertThrowsError(try DeviceKey.save(DeviceKey.generate(), for: reference, service: fixture.service)) {
            guard case StorageFailure.recovery = $0 else { return XCTFail("\($0)") }
        }
        XCTAssertEqual(try DeviceKey.read(reference, service: fixture.service), key)

        // First launch refuses when its new item already exists, and creates nothing.
        DeviceKey.useStore(ScriptedKeychain(save: .alreadyExists))
        defer { DeviceKey.useStore(SystemKeychain()) }
        do {
            _ = try await fixture.repository.open()
            XCTFail("First launch replaced or ignored an existing key item")
        } catch StorageFailure.recovery {}
        // The library's folder is made before its key (spec 010, research R6); it holds no library file.
        let files = RecoveryFiles(root: fixture.root)
        XCTAssertNil(try files.readSelector())
        let candidate = try XCTUnwrap(try files.firstLaunchCandidate())
        let contents = try libraryFolderContents(databasePath: files.database(candidate).path)
        XCTAssertEqual(contents.libraryFiles + contents.leftovers + contents.unexpected, [])
    }

    func testALockedKeychainIsNeverAMissingKey() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        try await fixture.repository.close()
        let library = try selected(fixture)
        let folder = try database(fixture, library).deletingLastPathComponent()
        let before = try libraryFiles(folder)
        let stores = try FileManager.default.contentsOfDirectory(atPath: fixture.root.appendingPathComponent("stores").path)
        DeviceKey.useStore(ScriptedKeychain(read: .notAvailableNow))
        defer { DeviceKey.useStore(SystemKeychain()) }
        do {
            _ = try await fixture.repository.open()
            XCTFail("A locked Keychain opened the library")
        } catch StorageFailure.unavailable {
            XCTAssertEqual(StorageFailure.unavailable.localizedDescription, "Protected storage is unavailable. Unlock the device and retry.")
        }
        XCTAssertEqual(try libraryFiles(folder), before)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: fixture.root.appendingPathComponent("stores").path), stores)
        XCTAssertEqual(try selected(fixture), library)
        DeviceKey.useStore(SystemKeychain())
        XCTAssertEqual(try keys(fixture), ["database.\(library.library)"], "the key item is untouched")
    }

    func testEveryLibraryFolderIsProtectedAndKeptOutOfBackups() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        try assertProtected(fixture, try selected(fixture))
        let data = try backup(fixture)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        guard case .restored = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The restore didn't complete") }
        try assertProtected(fixture, try selected(fixture))
    }

    private func assertProtected(_ fixture: Fixture, _ library: StoreReference, file: StaticString = #filePath, line: UInt = #line) throws {
        let folder = try database(fixture, library).deletingLastPathComponent()
        let entries = inspected(fixture.root, file: file, line: line)
        let inLibrary = entries.filter { $0.key.standardizedFileURL.path.hasPrefix(folder.standardizedFileURL.path) }
        XCTAssertTrue(inLibrary.keys.contains { $0.lastPathComponent == "rook.sqlite" }, "the library is inspected", file: file, line: line)
        for (url, inspection) in entries {
            XCTAssertTrue(inspection.excludedFromBackup, url.lastPathComponent, file: file, line: line)
            #if !targetEnvironment(simulator)
            XCTAssertEqual(inspection.protection, .complete, url.lastPathComponent, file: file, line: line)
            #endif
        }
    }

    func testARetryAfterCorruptMetadataRemovesTheFailedCandidatesKey() async throws {
        let fails = Shared(true)
        let fixture = try await fixture(checkpoint: { name in
            if name == "key.afterSave", fails.value {
                throw StorageFailure.message("Synthetic failure after the candidate's key was saved")
            }
        })
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let files = RecoveryFiles(root: fixture.root)
        try Data("{\"version\":9}".utf8).write(to: files.selector)
        try Data("broken".utf8).write(to: files.operation)
        XCTAssertEqual(try keys(fixture), ["database.\(original.library)"])
        var epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        // Nothing is selected once the metadata is unreadable, so there is no library to reopen.
        guard case .needsRecovery = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The interrupted restore wasn't reported") }
        XCTAssertEqual(try keys(fixture).count, 2)
        XCTAssertTrue(FileManager.default.fileExists(atPath: try database(fixture, original).path))
        fails.value = false
        epoch = try await fixture.repository.beginRestore(expectedEpoch: epoch)
        guard case .restored = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The retry didn't restore") }
        XCTAssertEqual(
            try keys(fixture),
            ["database.\(original.library)", "database.\(try selected(fixture).library)"].sorted(),
            "the unknown original's key stays; the failed candidate's key goes with its files"
        )
        XCTAssertTrue(FileManager.default.fileExists(atPath: try database(fixture, original).path))
    }

    func testACandidateThatDoesntReopenIsNeverSelected() async throws {
        let damage = Shared<(URL, StoreReference)?>(nil)
        let fixture = try await fixture(checkpoint: { name in
            if name == "key.afterSave", let (root, original) = damage.value {
                try damageCandidates(under: root, except: original)
            }
        })
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
        damage.value = (fixture.root, original)
        let data = try backup(fixture)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .notApplied(let update, _) = outcome else { return XCTFail("A damaged candidate was reported as \(outcome)") }
        XCTAssertEqual(update?.snapshot.routines.map(\.name), ["Synthetic original"])
        XCTAssertEqual(try selected(fixture), original)
        XCTAssertEqual(try keys(fixture), ["database.\(original.library)"])
    }

    func testACandidateWhoseKeyIsGoneIsNeverSelected() async throws {
        let kept = Shared<(String, StoreReference)?>(nil)
        let fixture = try await fixture(checkpoint: { name in
            if name == "key.afterSave", let (service, original) = kept.value {
                for name in try DeviceKey.fixtureItems(service: service) where name != "database.\(original.library)" {
                    try DeviceKey.remove(StoreReference(library: String(name.dropFirst("database.".count))), service: service)
                }
            }
        })
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
        kept.value = (fixture.service, original)
        let data = try backup(fixture)
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .notApplied(let update, _) = outcome else { return XCTFail("A keyless candidate was reported as \(outcome)") }
        XCTAssertEqual(update?.snapshot.routines.map(\.name), ["Synthetic original"])
        XCTAssertEqual(try selected(fixture), original)
    }

    func testARetryAfterAnUnreadableCandidateRemovesThatCandidatesKey() async throws {
        let damage = Shared<(URL, StoreReference)?>(nil)
        let fixture = try await fixture(checkpoint: { name in
            // Once: the first restore selects a candidate that then won't reopen.
            if name == "restore.afterActivate", let (folder, original) = damage.value {
                damage.value = nil
                try damageCandidates(under: folder, except: original)
            }
        })
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let files = RecoveryFiles(root: fixture.root)
        try Data("{\"version\":9}".utf8).write(to: files.selector)
        try Data("broken".utf8).write(to: files.operation)
        damage.value = (fixture.root, original)
        var epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        guard case .needsRecovery = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The unreadable candidate wasn't reported") }
        XCTAssertEqual(try keys(fixture).count, 2)
        epoch = try await fixture.repository.beginRestore(expectedEpoch: epoch)
        guard case .restored = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The retry didn't restore") }
        XCTAssertEqual(
            try keys(fixture),
            ["database.\(original.library)", "database.\(try selected(fixture).library)"].sorted(),
            "the unknown original's key stays; the unreadable candidate's key goes with its files"
        )
        try await assertMatches(fixture.repository, data)
    }

    func testMissingAndInvalidKeyRecoveryRetainsOriginalUntilReopen() async throws {
        for invalid in [false, true] {
            let fixture = try await fixture(checkpoint: { name in
                if name == "restore.afterReopen" { throw StorageFailure.unavailable }
            })
            _ = try await seedOriginal(fixture)
            let data = try backup(fixture)
            try await fixture.repository.close()
            let original = try selected(fixture)
            let originalDatabase = try database(fixture, original)
            try DeviceKey.remove(original, service: fixture.service)
            if invalid { try DeviceKey.saveInvalidFixture(original, service: fixture.service) }
            let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
            let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
            guard case .needsRecovery = outcome else { return XCTFail("Reopen failure was reported as success") }
            XCTAssertTrue(FileManager.default.fileExists(atPath: originalDatabase.path))
            if invalid { XCTAssertThrowsError(try DeviceKey.read(original, service: fixture.service)) }
            else { XCTAssertNil(try DeviceKey.read(original, service: fixture.service)) }
            let fresh = RookRepository(testID: fixture.id)
            let reopened = try await fresh.open()
            XCTAssertEqual(reopened.recovery, .restored)
            XCTAssertFalse(FileManager.default.fileExists(atPath: originalDatabase.path))
            XCTAssertFalse(
                FileManager.default.fileExists(atPath: RecoveryFiles.keyCheck(of: originalDatabase).path),
                "cleanup removes the replaced library's key check"
            )
            try await assertMatches(fresh, data)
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
            // Armed after seeding: first launch writes the selector through the same metadata points.
            let armed = Shared(false)
            let fixture = try await fixture(checkpoint: { name in
                if armed.value, name == point { throw StorageFailure.message("Synthetic restore failure") }
            })
            _ = try await seedOriginal(fixture)
            armed.value = true
            let data = try shared ?? backup(fixture)
            shared = data
            try await fixture.repository.close()
            let original = try selected(fixture)
            try DeviceKey.remove(original, service: fixture.service)
            let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
            _ = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
            // A relaunch: the first repository is gone before the next opens.
            try await fixture.repository.close()
            let fresh = RookRepository(testID: fixture.id)
            do {
                _ = try await fresh.open()
                try await assertMatches(fresh, data)
            } catch {
                XCTAssertTrue(FileManager.default.fileExists(atPath: try database(fixture, original).path))
                let retryEpoch = try await fresh.beginRestore(expectedEpoch: 0)
                let retried = try await fresh.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: retryEpoch)
                guard case .restored = retried else { return XCTFail("Valid backup retry failed at \(point)") }
                try await assertMatches(fresh, data)
            }
            try await fresh.close()
        }
    }

    /// Spec 016, US3: what a removal stopped after the database leaves never opens, keeps its key, and
    /// is finished at the next launch.
    func testAnOldLibraryHalfRemovedIsFinishedAtTheNextLaunch() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "cleanup.beforeRemove" { throw StorageFailure.message("Synthetic stop") }
        })
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        guard case .restored = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The restore didn't complete") }
        // The state a stop right after kafkade-store removed the database leaves.
        let replaced = try database(fixture, original)
        try FileManager.default.removeItem(at: replaced)
        XCTAssertNotNil(try DeviceKey.read(original, service: fixture.service), "the key waits for the removal")
        try await fixture.repository.close()
        let relaunched = RookRepository(testID: fixture.id)
        let update = try await relaunched.open()
        XCTAssertEqual(update.warnings, [], "the next launch finishes without a warning")
        XCTAssertFalse(FileManager.default.fileExists(atPath: replaced.deletingLastPathComponent().path))
        XCTAssertNil(try DeviceKey.read(original, service: fixture.service), "its key goes once it is removed")
        try await assertMatches(relaunched, data)
        try await relaunched.close()
    }

    /// Spec 016, US3: a removal that stops at a name keeps the key and the operation and warns; once the
    /// cause is gone, the next launch finishes.
    func testAnOldLibraryWhoseRemovalStopsIsFinishedOnceTheCauseIsGone() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "cleanup.beforeRemove" { throw StorageFailure.message("Synthetic stop") }
        })
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        guard case .restored = try await fixture.repository.restore(
            data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch
        ) else { return XCTFail("The restore didn't complete") }
        try await fixture.repository.close()
        let keyCheck = URL(fileURLWithPath: try database(fixture, original).path + ".kchk")
        try FileManager.default.removeItem(at: keyCheck)
        try FileManager.default.createDirectory(at: keyCheck, withIntermediateDirectories: false)
        let files = RecoveryFiles(root: fixture.root)
        let stopped = RookRepository(testID: fixture.id)
        let warned = try await stopped.open()
        XCTAssertEqual(warned.warnings.count, 1)
        XCTAssertTrue(warned.warnings.first?.contains("cleanup needs attention") == true, "\(warned.warnings)")
        XCTAssertNotNil(try DeviceKey.read(original, service: fixture.service), "the key stays")
        XCTAssertTrue(try files.exists(files.operation), "the operation stays for the next launch")
        try await stopped.close()
        try FileManager.default.removeItem(at: keyCheck)
        let finished = RookRepository(testID: fixture.id)
        let update = try await finished.open()
        XCTAssertEqual(update.warnings, [])
        XCTAssertFalse(FileManager.default.fileExists(atPath: keyCheck.deletingLastPathComponent().path))
        XCTAssertNil(try DeviceKey.read(original, service: fixture.service))
        XCTAssertFalse(try files.exists(files.operation))
        try await finished.close()
    }

    func testCleanupFailureIsWarningNotFailedRestore() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "cleanup.beforeRemove" { throw StorageFailure.message("Synthetic cleanup failure") }
        })
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
        let data = try backup(fixture)
        try await fixture.repository.close()
        let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
        guard case .restored(let update) = outcome else { return XCTFail("Cleanup masked successful restore") }
        XCTAssertFalse(update.warnings.isEmpty)
        XCTAssertTrue(FileManager.default.fileExists(atPath: try database(fixture, original).path))
        try await assertMatches(fixture.repository, data)
    }

    func testClosedReadableOriginalReopensAfterPreparationFailure() async throws {
        for point in ["metadata.afterWrite", "restore.afterPrepare"] {
            let armed = Shared(false)
            let fixture = try await fixture(checkpoint: { name in
                if armed.value, name == point { throw StorageFailure.message("Synthetic preparation failure") }
            })
            _ = try await seedOriginal(fixture)
            armed.value = true
            let original = try await fixture.repository.export(passphrase: phrase, expectedEpoch: 0)
            let data = try backup(fixture)
            try await fixture.repository.close()
            let epoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
            let outcome = try await fixture.repository.restore(data: data, passphrase: phrase, confirmed: true, expectedEpoch: epoch)
            guard case .notApplied = outcome else { return XCTFail("Readable original was not preserved") }
            // A relaunch: the original's repository is gone before the next opens.
            try await fixture.repository.close()
            let fresh = RookRepository(testID: fixture.id)
            _ = try await fresh.open()
            try await assertMatches(fresh, original)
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
            try await assertMatches(fixture.repository, firstBackup)
        }
    }

    func testRepeatedRecoveryPreservesOldestOriginalUntilVerification() async throws {
        let fixture = try await fixture(checkpoint: { name in
            if name == "cleanup.beforeRemove" { throw StorageFailure.message("Synthetic cleanup failure") }
        })
        _ = try await seedOriginal(fixture)
        let firstBackup = try backup(fixture)
        try await fixture.repository.close()
        let original = try selected(fixture)
        try DeviceKey.remove(original, service: fixture.service)
        let firstEpoch = try await fixture.repository.beginRestore(expectedEpoch: 0)
        let first = try await fixture.repository.restore(data: firstBackup, passphrase: phrase, confirmed: true, expectedEpoch: firstEpoch)
        guard case .restored = first else { return XCTFail("First restore failed") }
        let files = RecoveryFiles(root: fixture.root)
        let firstReference = try selected(fixture)
        try await fixture.repository.close()
        try DeviceKey.remove(firstReference, service: fixture.service)
        let nextBackup = try backup(fixture)
        let fresh = RookRepository(testID: fixture.id)
        let nextEpoch = try await fresh.beginRestore(expectedEpoch: 0)
        let next = try await fresh.restore(data: nextBackup, passphrase: phrase, confirmed: true, expectedEpoch: nextEpoch)
        guard case .restored = next else { return XCTFail("Replacement-device retry failed") }
        try await assertMatches(fresh, nextBackup)
        XCTAssertFalse(try files.exists(files.database(original)))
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
        try await assertMatches(fixture.repository, before)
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
        try await assertMatches(fixture.repository, data)
    }

    func testCorruptMetadataRecoveryPreservesUnknownArtifacts() async throws {
        let fixture = try await fixture()
        _ = try await seedOriginal(fixture)
        let original = try selected(fixture)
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
        XCTAssertTrue(FileManager.default.fileExists(atPath: try database(fixture, original).path))
        try await assertMatches(fixture.repository, data)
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
        try await assertMatches(fixture.repository, data)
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
        try await assertMatches(fixture.repository, data)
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
        try await assertMatches(fixture.repository, data)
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
