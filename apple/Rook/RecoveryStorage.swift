import Darwin
import Foundation

struct StoreReference: Codable, Equatable, Sendable {
    let generation: String?
    let keyGeneration: String?

    static let legacy = StoreReference(generation: nil, keyGeneration: nil)

    func validate() throws {
        for value in [generation, keyGeneration].compactMap({ $0 }) {
            guard let id = UUID(uuidString: value), id.uuidString.lowercased() == value,
                  value != "00000000-0000-0000-0000-000000000000" else {
                throw StorageFailure.recovery("Recovery metadata has an invalid reference.")
            }
        }
        // Every library has its own key (spec 008, D3), so a reference names one generation for
        // both its files and its Keychain account, and can't point at another library's key.
        guard generation == keyGeneration else {
            throw StorageFailure.recovery("Recovery metadata has an invalid key reference.")
        }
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
    let selectedBefore: StoreReference
    let target: StoreReference
    let unknownOriginal: Bool
    var obsolete: [StoreReference]
    var phase: Phase
}

struct RecoveryFiles: Sendable {
    let root: URL
    var checkpoint: @Sendable (String) throws -> Void = { _ in }

    var selector: URL { root.appendingPathComponent("active-store.json") }
    var operation: URL { root.appendingPathComponent("restore-operation.json") }

    func database(_ reference: StoreReference) throws -> URL {
        try reference.validate()
        if let id = reference.generation {
            return root.appendingPathComponent("stores", isDirectory: true)
                .appendingPathComponent(id, isDirectory: true).appendingPathComponent("rook.sqlite")
        }
        return root.appendingPathComponent("rook.sqlite")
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

    /// Gives the key check beside `database` the same protection as the database (spec 008, R8).
    func protectKeyCheck(of database: URL) throws {
        let keyCheck = Self.keyCheck(of: database)
        do {
            if try exists(keyCheck) { try protect(keyCheck) }
        } catch let failure as StorageFailure {
            throw failure
        } catch {
            throw StorageFailure.message("The library’s key check couldn’t be protected. Unlock the device and retry.")
        }
    }

    /// Files a library leaves beside its database: journals and the key check. A database that's
    /// missing while any of these remain isn't a first launch.
    func hasLibraryLeftovers(of database: URL) throws -> Bool {
        for suffix in Self.librarySuffixes.dropFirst() {
            if try exists(URL(fileURLWithPath: database.path + suffix)) { return true }
        }
        return false
    }

    func protect(_ url: URL) throws {
        try checkPath(url)
        try FileManager.default.setAttributes(
            [.protectionKey: FileProtectionType.complete], ofItemAtPath: url.path
        )
        var protected = url
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try protected.setResourceValues(values)
    }

    func directory(_ url: URL) throws {
        try checkPath(url)
        if url != root, !(try exists(url.deletingLastPathComponent())) {
            try directory(url.deletingLastPathComponent())
        }
        if !(try exists(url)) {
            try FileManager.default.createDirectory(
                at: url, withIntermediateDirectories: false,
                attributes: [.protectionKey: FileProtectionType.complete]
            )
        }
        try protect(url)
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
        guard FileManager.default.createFile(
            atPath: temporary.path, contents: nil,
            attributes: [.protectionKey: FileProtectionType.complete]
        ) else { throw StorageFailure.message("Recovery metadata could not be created. Check available storage.") }
        try protect(temporary)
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
                if let reference = object[key] as? [String: Any],
                   !Set(reference.keys).isSubset(of: ["generation", "keyGeneration"]) {
                    throw StorageFailure.recovery("Recovery metadata has unsupported references.")
                }
            }
            if let obsolete = object["obsolete"] as? [[String: Any]],
               obsolete.contains(where: { !Set($0.keys).isSubset(of: ["generation", "keyGeneration"]) }) {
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
            try value.selectedBefore.validate()
            try value.target.validate()
            try value.obsolete.forEach { try $0.validate() }
            // Every restore prepares a new library with its own key (spec 008, D3).
            guard value.target.generation == value.id, value.target.keyGeneration == value.id else {
                throw StorageFailure.recovery("Recovery operation references conflict.")
            }
        }
        return value
    }

    func hasArtifacts() throws -> Bool {
        let entries = try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)
        for entry in entries {
            if entry.lastPathComponent == "stores" {
                try checkPath(entry)
                if !(try FileManager.default.contentsOfDirectory(atPath: entry.path)).isEmpty { return true }
            } else if entry.lastPathComponent.hasPrefix("restore-") ||
                        entry.lastPathComponent.hasPrefix("active-store.") ||
                        entry.lastPathComponent.hasPrefix("preserved-") {
                return true
            }
        }
        return false
    }

    func hasOnlyPreparationMetadata() throws -> Bool {
        let entries = try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)
        for entry in entries {
            if entry.lastPathComponent == "stores" {
                try checkPath(entry)
                if !(try FileManager.default.contentsOfDirectory(atPath: entry.path)).isEmpty { return false }
            } else if entry.lastPathComponent.hasPrefix("active-store.") ||
                        entry.lastPathComponent.hasPrefix("preserved-") ||
                        (entry.lastPathComponent.hasPrefix("restore-") &&
                         entry.lastPathComponent != "restore-operation.json.pending") {
                return false
            }
        }
        return true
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

    func removeStore(_ reference: StoreReference) throws {
        let database = try database(reference)
        let directory = database.deletingLastPathComponent()
        if reference.generation != nil, try exists(directory) {
            let names = try FileManager.default.contentsOfDirectory(atPath: directory.path)
            let known = Set(Self.librarySuffixes.map { "rook.sqlite" + $0 })
            guard try names.allSatisfy({ name in
                let file = directory.appendingPathComponent(name)
                return try (known.contains(name) && isRegularFile(file)) || isSharedWriteFile(file) || !exists(file)
            }) else {
                throw StorageFailure.recovery("An obsolete store contains unexpected files and was retained.")
            }
        }
        for suffix in Self.librarySuffixes {
            let file = URL(fileURLWithPath: database.path + suffix)
            if try exists(file) { try remove(file) }
        }
        // A database or key check kafkade-store was writing when the app stopped.
        let folder = database.deletingLastPathComponent()
        if try exists(folder) {
            for name in try FileManager.default.contentsOfDirectory(atPath: folder.path) {
                let file = folder.appendingPathComponent(name)
                // unlink, not a recursive removal: a name that became a folder meanwhile stays.
                if try isSharedWriteFile(file) {
                    guard unlink(file.path) == 0 || errno == ENOENT else { throw posix("Remove a temporary library file") }
                }
            }
        }
        if reference.generation != nil, try exists(directory) {
            try checkpoint("cleanup.beforeRemove")
            // Only an empty generation folder is removed; anything left in it is kept.
            guard rmdir(directory.path) == 0 else { throw posix("Remove an obsolete store") }
            try synchronize(directory.deletingLastPathComponent())
        }
    }

    /// The files of one library: the database, its journals and its key check.
    private static let librarySuffixes = ["", "-journal", "-wal", "-shm", ".kchk"]
    /// Files kafkade-store writes under a temporary name and renames when complete: a new database
    /// (with any journal SQLite kept for it) and a replacement key check.
    private static let sharedWritePrefixes = ["rook.sqlite.creating-", "rook.sqlite.kchk.tmp-"]

    /// A regular file kafkade-store left while writing; never a folder or a link.
    private func isSharedWriteFile(_ url: URL) throws -> Bool {
        guard Self.sharedWritePrefixes.contains(where: { url.lastPathComponent.hasPrefix($0) }) else { return false }
        return try isRegularFile(url)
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
