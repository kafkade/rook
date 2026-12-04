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
        guard generation != nil || keyGeneration == nil else {
            throw StorageFailure.recovery("Recovery metadata has an invalid key reference.")
        }
    }
}

struct StoreSelector: Codable, Equatable, Sendable {
    var version = 1
    let store: StoreReference
}

struct RestoreOperation: Codable, Equatable, Sendable {
    enum Mode: String, Codable { case transaction, generation }
    enum Phase: String, Codable { case preparing, savingKey, activating, verified }

    var version = 1
    let id: String
    let mode: Mode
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
            "version", "id", "mode", "original", "selectedBefore", "target",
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
            guard (value.mode == .generation && value.target.generation == value.id) ||
                    (value.mode == .transaction && value.target == value.selectedBefore) else {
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

    func remove(_ url: URL) throws {
        try checkPath(url)
        try checkpoint("cleanup.beforeRemove")
        if try exists(url) {
            try FileManager.default.removeItem(at: url)
            try synchronize(url.deletingLastPathComponent())
        }
    }

    func removeStore(_ reference: StoreReference) throws {
        let database = try database(reference)
        let directory = database.deletingLastPathComponent()
        if reference.generation != nil, try exists(directory) {
            let names = try FileManager.default.contentsOfDirectory(atPath: directory.path)
            guard Set(names).isSubset(of: ["rook.sqlite", "rook.sqlite-journal", "rook.sqlite-wal", "rook.sqlite-shm"]) else {
                throw StorageFailure.recovery("An obsolete store contains unexpected files and was retained.")
            }
        }
        for suffix in ["", "-journal", "-wal", "-shm"] {
            let file = URL(fileURLWithPath: database.path + suffix)
            if try exists(file) { try remove(file) }
        }
        if reference.generation != nil, try exists(directory) { try remove(directory) }
    }

    private func posix(_ action: String, code: Int32 = errno) -> StorageFailure {
        .message("\(action) failed (system error \(code)). Unlock the device and check available storage.")
    }
}
