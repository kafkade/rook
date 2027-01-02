#if DEBUG
import SwiftUI

/// Debug-only launch hooks that let UI tests save files without the system's save dialog or
/// share sheet, and see what was written (#184). Compiled only into Debug builds, and
/// `check-apple.sh` fails if a Release binary mentions them.
///
/// - `ROOK_TEST_SAVE=save|fail|cancel`, or a comma-separated sequence used one per save (the
///   last repeats): "Encrypt and save" and the unencrypted export skip the file exporter or
///   share sheet. `save` copies the file to `tmp/rook-uitest-saved/` and completes as a
///   successful save; `fail` completes as a failed one; `cancel` as a dismissed dialog.
///   Everything after that point runs the app's own code.
/// - `ROOK_TEST_FILES=1` (implied by `ROOK_TEST_SAVE`): a 1 pt `test-files` element at the
///   root reads `saved:<files> bytes:<total> age:<yes|no> staged:<files in tmp/Exports>`, and
///   `test-files-text` holds the last saved file's text when it isn't an encrypted backup
///   (synthetic fixtures only).
@MainActor
final class TestSaves: ObservableObject {
    enum Mode: String { case save, fail, cancel }

    struct Failure: LocalizedError {
        var errorDescription: String? { "The UI test's save failed on purpose." }
    }

    static let shared = TestSaves()

    private static let modes = (ProcessInfo.processInfo.environment["ROOK_TEST_SAVE"] ?? "")
        .split(separator: ",").compactMap { Mode(rawValue: String($0)) }

    /// Whether saves skip the system's dialog and sheet.
    static var active: Bool { !modes.isEmpty }

    static var reports: Bool {
        active || ProcessInfo.processInfo.environment["ROOK_TEST_FILES"] == "1"
    }

    @Published private(set) var summary = ""
    @Published private(set) var text = ""
    private var saved: [URL] = []
    private var used = 0

    private func nextMode() -> Mode? {
        guard let last = Self.modes.last else { return nil }
        defer { used += 1 }
        return used < Self.modes.count ? Self.modes[used] : last
    }

    private static var folder: URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("rook-uitest-saved", isDirectory: true)
    }

    /// Does what the save dialog would for `file`: copies it, fails, or does nothing.
    func complete(_ file: URL) -> Result<URL, Error>? {
        switch nextMode() {
        case nil, .cancel?:
            refresh()
            return nil
        case .fail?:
            refresh()
            return .failure(Failure())
        case .save?:
            do {
                try FileManager.default.createDirectory(at: Self.folder, withIntermediateDirectories: true)
                let target = Self.folder.appendingPathComponent(UUID().uuidString + "-" + file.lastPathComponent)
                try FileManager.default.copyItem(at: file, to: target)
                saved.append(target)
                refresh()
                return .success(target)
            } catch {
                refresh()
                return .failure(error)
            }
        }
    }

    /// Writes `data` to a temporary file first, for callers that hold bytes, not a file.
    func complete(_ data: Data, named name: String) -> Result<URL, Error>? {
        let staging = FileManager.default.temporaryDirectory
            .appendingPathComponent("rook-uitest-staging-" + UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: staging) }
        do {
            try FileManager.default.createDirectory(at: staging, withIntermediateDirectories: true)
            let file = staging.appendingPathComponent(name)
            try data.write(to: file)
            return complete(file)
        } catch {
            return .failure(error)
        }
    }

    func refresh() {
        let sizes = saved.map { (try? $0.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0 }
        let last = saved.last.flatMap { try? Data(contentsOf: $0) } ?? Data()
        let age = last.starts(with: Data("age-encryption.org/v1".utf8))
        let staged = (FileManager.default.enumerator(at: ExportFiles.root, includingPropertiesForKeys: nil)?
            .allObjects.compactMap { $0 as? URL }
            .filter { (try? $0.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile) == true }.count) ?? 0
        summary = "saved:\(saved.count) bytes:\(sizes.reduce(0, +)) age:\(age ? "yes" : "no") staged:\(staged)"
        text = age ? "" : String(decoding: last.prefix(8_192), as: UTF8.self)
    }
}

/// The marker UI tests read; present only with `ROOK_TEST_SAVE` or `ROOK_TEST_FILES`.
struct TestSavesMarker: View {
    @ObservedObject private var saves = TestSaves.shared

    var body: some View {
        VStack(spacing: 0) {
            Text(saves.summary).accessibilityIdentifier("test-files")
            Text(saves.text).accessibilityIdentifier("test-files-text")
        }
        .font(.system(size: 1))
        .frame(width: 1, height: 1)
        .opacity(0.02)
        .allowsHitTesting(false)
        .onAppear { saves.refresh() }
    }
}
#endif
