import Darwin
import Foundation
import KafkadeKeychain
import KafkadeProtection
import RookKit

/// One library, by its kafkade-crypt library id in lowercase hexadecimal. The id names both its
/// folder, `stores/<library>/`, and its Keychain item, `database.<library>` (spec 009, D1).
struct StoreReference: Codable, Equatable, Sendable {
    let library: String

    /// A new library's reference, from 16 random bytes made by kafkade-core.
    static func new() throws -> StoreReference {
        let bytes = try newLibraryId()
        return StoreReference(library: bytes.map { String(format: "%02x", $0) }.joined())
    }

    func validate() throws {
        guard library.count == 32, library.allSatisfy({ $0.isHexDigit && !$0.isUppercase }) else {
            throw StorageFailure.recovery("Recovery metadata has an invalid reference.")
        }
    }

    func libraryID() throws -> LibraryID {
        try validate()
        var bytes = Data()
        var index = library.startIndex
        while index < library.endIndex {
            let next = library.index(index, offsetBy: 2)
            guard let byte = UInt8(library[index..<next], radix: 16) else {
                throw StorageFailure.recovery("Recovery metadata has an invalid reference.")
            }
            bytes.append(byte)
            index = next
        }
        guard let id = LibraryID(bytes: bytes) else {
            throw StorageFailure.recovery("Recovery metadata has an invalid reference.")
        }
        return id
    }
}

struct StoreSelector: Codable, Equatable, Sendable {
    var version = 1
    let store: StoreReference
}

struct RestoreOperation: Codable, Equatable, Sendable {
    enum Phase: String, Codable { case preparing, savingKey, activating, verified }

    var version = 1
    let id: String
    let original: StoreReference?
    /// The library selected when the restore began; nil when none was.
    let selectedBefore: StoreReference?
    let target: StoreReference
    let unknownOriginal: Bool
    var obsolete: [StoreReference]
    var phase: Phase
}

/// What removing an obsolete library did (spec 016, data-model.md `ObsoleteStoreRemoval`).
enum ObsoleteStoreRemoval: Equatable, Sendable {
    /// The library and its folder are gone, or were already.
    case removed
    /// The library is gone; its folder held other files and was kept.
    case folderKept
}

struct RecoveryFiles: Sendable {
    let root: URL
    var checkpoint: @Sendable (String) throws -> Void = { _ in }

    var selector: URL { root.appendingPathComponent("active-store.json") }
    var operation: URL { root.appendingPathComponent("restore-operation.json") }

    func database(_ reference: StoreReference) throws -> URL {
        try reference.validate()
        return root.appendingPathComponent("stores", isDirectory: true)
            .appendingPathComponent(reference.library, isDirectory: true).appendingPathComponent("rook.sqlite")
    }

    func checkPath(_ url: URL) throws {
        guard url.standardizedFileURL.path == root.standardizedFileURL.path ||
                url.standardizedFileURL.path.hasPrefix(root.standardizedFileURL.path + "/") else {
            throw StorageFailure.recovery("Recovery tried to access an invalid location.")
        }
        var current = url
        while current.path.hasPrefix(root.path) {
            var attributes = stat()
            if lstat(current.path, &attributes) == 0 {
                guard attributes.st_mode & S_IFMT != S_IFLNK else {
                    throw StorageFailure.recovery("A recovery location is a symbolic link. No files were removed.")
                }
            } else if errno != ENOENT {
                throw posix("Inspect protected storage")
            }
            if current == root { break }
            current.deleteLastPathComponent()
        }
    }

    func exists(_ url: URL) throws -> Bool {
        try checkPath(url)
        var attributes = stat()
        if lstat(url.path, &attributes) == 0 { return true }
        guard errno == ENOENT else { throw posix("Inspect protected storage") }
        return false
    }

    /// The key check kafkade-store keeps beside a library (vault format "Local library").
    static func keyCheck(of database: URL) -> URL {
        URL(fileURLWithPath: database.path + ".kchk")
    }

    /// Protects rook's storage folder and everything in it, every library included, with
    /// kafkade-core's `KafkadeProtection`: complete protection, excluded from device backups, and read
    /// back before anything is used (spec 009, FR-005). Files made later take the folder's class.
    func protectLibraries() throws {
        let protector = FileProtector()
        for result in [protector.protect(root, with: .complete), protector.excludeFromBackup(root)] {
            switch result {
            case .applied:
                continue
            case .notSupported:
                #if os(iOS)
                throw StorageFailure.message("rook’s storage couldn’t be protected. Unlock the device and retry.")
                #else
                continue
                #endif
            case .failed(let code):
                throw StorageFailure.message("rook’s storage couldn’t be protected (error \(code)). Unlock the device and retry.")
            }
        }
        try Self.verifyProtection(protector.inspect(root))
    }

    /// Checks what inspecting rook's storage read back: every file excluded from backups and, where
    /// the system reports a class, complete protection. Storage that couldn't be read is refused,
    /// never taken as protected (spec 013, FR-004).
    static func verifyProtection(_ inspection: FolderInspection) throws {
        switch inspection {
        case .unreadable:
            throw StorageFailure.message("rook’s storage couldn’t be checked. Unlock the device and retry.")
        case .inspected(let report):
            for (_, item) in report {
                guard item.excludedFromBackup, item.protection == nil || item.protection == .complete else {
                    throw StorageFailure.message("rook’s storage isn’t fully protected. Unlock the device and retry.")
                }
            }
        }
    }

    func directory(_ url: URL) throws {
        try checkPath(url)
        if url != root, !(try exists(url.deletingLastPathComponent())) {
            try directory(url.deletingLastPathComponent())
        }
        if !(try exists(url)) {
            try FileManager.default.createDirectory(at: url, withIntermediateDirectories: false)
        }
    }

    func synchronize(_ url: URL) throws {
        try checkPath(url)
        let descriptor = Darwin.open(url.path, O_RDONLY | O_NOFOLLOW)
        guard descriptor >= 0 else { throw posix("Open protected storage for synchronization") }
        let result = fsync(descriptor)
        let failure = errno
        let closed = Darwin.close(descriptor)
        guard result == 0 else { throw posix("Synchronize protected storage", code: failure) }
        guard closed == 0 else { throw posix("Close protected storage") }
    }

    func write<T: Encodable>(_ value: T, to url: URL) throws {
        try checkpoint("metadata.beforeWrite")
        try checkPath(url)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        let data = try encoder.encode(value)
        guard data.count <= 8192 else { throw StorageFailure.recovery("Recovery metadata exceeds its limit.") }
        let temporary = url.appendingPathExtension("pending")
        if try exists(temporary) { try remove(temporary) }
        // The file takes the protected storage folder's class (protectLibraries).
        guard FileManager.default.createFile(atPath: temporary.path, contents: nil) else {
            throw StorageFailure.message("Recovery metadata could not be created. Check available storage.")
        }
        let handle = try FileHandle(forWritingTo: temporary)
        do {
            try handle.write(contentsOf: data)
            try checkpoint("metadata.afterWrite")
            try handle.synchronize()
            try checkpoint("metadata.afterSync")
        } catch {
            let failure = error
            do { try handle.close() }
            catch { throw StorageFailure.message("Recovery metadata failed and its handle could not close.") }
            throw failure
        }
        try handle.close()
        guard rename(temporary.path, url.path) == 0 else { throw posix("Activate recovery metadata") }
        try checkpoint(url == selector ? "selector.afterRename" : "operation.afterRename")
        try synchronize(url.deletingLastPathComponent())
        try checkpoint("metadata.afterDirectorySync")
    }

    private func read<T: Decodable>(_ type: T.Type, at url: URL, allowed: Set<String>) throws -> T? {
        guard try exists(url) else { return nil }
        let handle = try FileHandle(forReadingFrom: url)
        let data: Data
        do { data = try handle.read(upToCount: 8193) ?? Data() }
        catch {
            let failure = error
            do { try handle.close() }
            catch { throw StorageFailure.message("Recovery metadata could not be read or closed.") }
            throw failure
        }
        try handle.close()
        guard data.count <= 8192 else { throw StorageFailure.recovery("Recovery metadata exceeds its limit.") }
        do {
            guard let object = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                  Set(object.keys).isSubset(of: allowed) else {
                throw StorageFailure.recovery("Recovery metadata has unsupported fields.")
            }
            for key in ["store", "original", "selectedBefore", "target"] {
                if let reference = object[key] as? [String: Any], Set(reference.keys) != ["library"] {
                    throw StorageFailure.recovery("Recovery metadata has unsupported references.")
                }
            }
            if let obsolete = object["obsolete"] as? [[String: Any]],
               obsolete.contains(where: { Set($0.keys) != ["library"] }) {
                throw StorageFailure.recovery("Recovery metadata has unsupported references.")
            }
            return try JSONDecoder().decode(type, from: data)
        } catch let failure as StorageFailure { throw failure }
        catch { throw StorageFailure.recovery("Recovery metadata is unreadable. Restore a backup; existing artifacts will be retained.") }
    }

    func readSelector() throws -> StoreSelector? {
        let value = try read(StoreSelector.self, at: selector, allowed: ["version", "store"])
        if let value {
            guard value.version == 1 else { throw StorageFailure.recovery("This store selector needs a supported rook version.") }
            try value.store.validate()
        }
        return value
    }

    func readOperation() throws -> RestoreOperation? {
        let value = try read(RestoreOperation.self, at: operation, allowed: [
            "version", "id", "original", "selectedBefore", "target",
            "unknownOriginal", "obsolete", "phase"
        ])
        if let value {
            guard value.version == 1, UUID(uuidString: value.id)?.uuidString.lowercased() == value.id,
                  value.id != "00000000-0000-0000-0000-000000000000",
                  value.obsolete.count <= 4 else {
                throw StorageFailure.recovery("This recovery operation is unsupported.")
            }
            try value.original?.validate()
            try value.selectedBefore?.validate()
            try value.target.validate()
            try value.obsolete.forEach { try $0.validate() }
            // Every restore prepares a new library with its own id and key (spec 008 D3, spec 009 D1).
            let earlier = [value.original, value.selectedBefore].compactMap { $0 } + value.obsolete
            guard !earlier.contains(value.target) else {
                throw StorageFailure.recovery("Recovery operation references conflict.")
            }
        }
        return value
    }

    /// Whether storage holds anything besides the selected library and its selector: another
    /// library, restore or preserved metadata, or files from a build before spec 009 (a library at
    /// the root). Nothing here is opened, moved or removed.
    func hasArtifacts(besides selected: StoreReference? = nil) throws -> Bool {
        let entries = try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)
        for entry in entries {
            let name = entry.lastPathComponent
            if name == "stores" {
                try checkPath(entry)
                let libraries = try FileManager.default.contentsOfDirectory(atPath: entry.path)
                for library in libraries where library != selected?.library {
                    // With a library selected, a folder an old library's removal kept isn't an
                    // interrupted restore (spec 016). With none selected, every folder counts, so rook
                    // never creates a library beside files it doesn't recognise.
                    if selected == nil { return true }
                    if try !isKeptFolder(entry.appendingPathComponent(library, isDirectory: true)) { return true }
                }
            } else if name.hasPrefix("restore-") || name.hasPrefix("preserved-") || name.hasPrefix("rook.sqlite") ||
                        (name.hasPrefix("active-store.") && (selected == nil || name != "active-store.json")) {
                return true
            }
        }
        return false
    }

    /// A folder an old library's removal kept because it held other files (spec 016, D1 = A): it holds
    /// none of kafkade-store's names, only others. An interrupted restore never leaves such a folder.
    private func isKeptFolder(_ folder: URL) throws -> Bool {
        guard try exists(folder), try !isRegularFile(folder) else { return false }
        let contents = try libraryFolderContents(databasePath: folder.appendingPathComponent("rook.sqlite").path)
        return contents.libraryFiles.isEmpty && contents.leftovers.isEmpty && !contents.lease && !contents.unexpected.isEmpty
    }

    func preserveMetadata(_ url: URL) throws {
        if try exists(url) {
            let destination = root.appendingPathComponent("preserved-\(UUID().uuidString.lowercased()).json")
            try checkPath(destination)
            guard rename(url.path, destination.path) == 0 else { throw posix("Preserve recovery metadata") }
            try synchronize(root)
        }
    }

    /// Removes one regular file. Never removes a folder or follows a link, so an unexpected entry
    /// with a library file's name is kept rather than removed with its contents.
    func remove(_ url: URL) throws {
        try checkPath(url)
        try checkpoint("cleanup.beforeRemove")
        if try exists(url) {
            guard try isRegularFile(url) else {
                throw StorageFailure.recovery("Recovery found a folder where a file was expected and kept it.")
            }
            guard unlink(url.path) == 0 || errno == ENOENT else { throw posix("Remove a recovery file") }
            try synchronize(url.deletingLastPathComponent())
        }
    }

    /// Removes an obsolete library through kafkade-store (spec 016): under its lease held exclusively,
    /// the store removes the library's files, the leftovers and, last, the lease's file, then the folder
    /// if nothing else is in it. rook deletes none of those names itself. Any other name stays, with its
    /// folder (D1 = A). A removal that stops leaves nothing that opens, and removing again finishes.
    func removeStore(_ reference: StoreReference) throws -> ObsoleteStoreRemoval {
        let database = try database(reference)
        let directory = database.deletingLastPathComponent()
        guard try exists(directory) else { return .removed }
        // Callers never pass a selected or open library (spec 013, research R3).
        let lease: LibraryLease
        do { lease = try LibraryLease.exclusive(databasePath: database.path) } catch {
            throw StorageFailure.recovery("An old library is in use and was kept; rook will try again at the next launch.")
        }
        defer { lease.release() }
        try checkpoint("cleanup.beforeRemove")
        let removal: LibraryRemoval
        do { removal = try lease.removeLibrary() } catch {
            throw StorageFailure.recovery("An old library couldn't be fully removed and was kept; rook will finish at the next launch.")
        }
        return removal.folderRemoved ? .removed : .folderKept
    }

    /// The library an interrupted first launch left (spec 010, D1): storage holds only `stores/`,
    /// and that holds exactly one folder, named by a valid library id. Nothing is opened or changed.
    func firstLaunchCandidate() throws -> StoreReference? {
        guard try FileManager.default.contentsOfDirectory(atPath: root.path) == ["stores"] else { return nil }
        let stores = root.appendingPathComponent("stores", isDirectory: true)
        guard try isFolder(stores) else { return nil }
        let libraries = try FileManager.default.contentsOfDirectory(atPath: stores.path)
        guard libraries.count == 1, let name = libraries.first else { return nil }
        let reference = StoreReference(library: name)
        guard (try? reference.validate()) != nil,
              try isFolder(stores.appendingPathComponent(name, isDirectory: true)) else { return nil }
        return reference
    }

    /// Whether `url` is a folder, not a link to one.
    private func isFolder(_ url: URL) throws -> Bool {
        try checkPath(url)
        var attributes = stat()
        guard lstat(url.path, &attributes) == 0 else {
            if errno == ENOENT { return false }
            throw posix("Inspect protected storage")
        }
        return attributes.st_mode & S_IFMT == S_IFDIR
    }

    /// Whether `url` is a regular file, not a folder or a link. A name that vanished isn't.
    private func isRegularFile(_ url: URL) throws -> Bool {
        var attributes = stat()
        guard lstat(url.path, &attributes) == 0 else {
            if errno == ENOENT { return false }
            throw posix("Inspect protected storage")
        }
        return attributes.st_mode & S_IFMT == S_IFREG
    }

    private func posix(_ action: String, code: Int32 = errno) -> StorageFailure {
        .message("\(action) failed (system error \(code)). Unlock the device and check available storage.")
    }
}
