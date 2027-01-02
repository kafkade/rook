import SwiftUI
import UIKit
import RookKit

/// Unencrypted export files in `tmp/Exports/<uuid>/` (spec 011, research R7). Each export gets
/// its own folder, removed when sharing ends; a sweep removes anything left by a crash.
enum ExportFiles {
    static var root: URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("Exports", isDirectory: true)
    }

    /// Writes `data` with complete file protection. A failed write removes its folder.
    static func write(_ data: Data, named name: String, in root: URL = root) throws -> URL {
        let folder = root.appendingPathComponent(UUID().uuidString, isDirectory: true)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let file = folder.appendingPathComponent(name)
            try data.write(to: file, options: [.atomic, .completeFileProtection])
            return file
        } catch {
            try? FileManager.default.removeItem(at: folder)
            throw error
        }
    }

    /// Removes one export's folder.
    static func remove(_ file: URL) {
        try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
    }

    static func sweep(_ root: URL = root) {
        try? FileManager.default.removeItem(at: root)
    }
}

/// One export after the warning: the file exists only between `prepare` and `finish`.
@MainActor
final class ExportSession {
    private(set) var file: URL?
    private let root: URL

    init(root: URL = ExportFiles.root) {
        self.root = root
    }

    func prepare(_ data: Data, named name: String) throws -> URL {
        finish()
        let file = try ExportFiles.write(data, named: name, in: root)
        self.file = file
        return file
    }

    /// Sharing completed, was cancelled, or failed: the temporary copy goes either way.
    func finish() {
        if let file { ExportFiles.remove(file) }
        file = nil
    }
}

/// The device's time zone as spans, so Rust writes the Date column in local time (research R5).
enum ExportZone {
    static func spans(in timeZone: TimeZone = .current, now: Date = .now) -> [ZoneSpan] {
        let start = Date(timeIntervalSince1970: 946_684_800)  // 2000-01-01T00:00:00Z
        let end = now.addingTimeInterval(86_400)
        var spans = [span(from: start, in: timeZone)]
        var cursor = start
        while let change = timeZone.nextDaylightSavingTimeTransition(after: cursor), change < end,
              spans.count < 1_000 {
            spans.append(span(from: change, in: timeZone))
            cursor = change
        }
        return spans
    }

    private static func span(from date: Date, in timeZone: TimeZone) -> ZoneSpan {
        ZoneSpan(
            fromMs: Int64((date.timeIntervalSince1970 * 1_000).rounded()),
            offsetSeconds: Int32(timeZone.secondsFromGMT(for: date))
        )
    }
}

enum ExportFormat: Hashable {
    case archive
    case strongCSV
}

struct ExportDataView: View {
    @EnvironmentObject private var model: RookModel
    @State private var format = ExportFormat.strongCSV
    @State private var unit: CsvUnit?
    @State private var confirming = false
    @State private var working = false
    @State private var shared: SharedFile?
    @State private var session = ExportSession()

    var body: some View {
        Form {
            Section {
                Picker("Format", selection: $format) {
                    Text("Strong CSV").tag(ExportFormat.strongCSV)
                    Text("JSON archive").tag(ExportFormat.archive)
                }
                .pickerStyle(.inline)
                .labelsHidden()
                .accessibilityIdentifier("export-format")
            } header: {
                Text("Format").foregroundStyle(RookColor.secondary)
            } footer: {
                Text(format == .strongCSV
                     ? "Completed workouts, for other apps and spreadsheets."
                     : "Everything rook holds, for keeping or for other tools.")
                    .foregroundStyle(RookColor.secondary)
            }.listRowBackground(RookColor.surface)
            if format == .strongCSV { unitSection }
            Section {
                // An icon and text rather than a Label: at the largest text sizes the audit reports
                // a Label's single-line title in a list row as clipped although it draws whole
                // (#172); this layout passes at every size and looks the same.
                Button { confirming = true } label: {
                    HStack {
                        Image(systemName: "square.and.arrow.up")
                            .accessibilityHidden(true)
                        Text("Export")
                    }
                }
                .accessibilityIdentifier("export-start")
                if working {
                    ProgressView("Preparing file…")
                }
            } footer: {
                Text("This copy isn't encrypted. Your encrypted backup is the safer way to keep your data.")
                    .foregroundStyle(RookColor.secondary)
            }.listRowBackground(RookColor.surface)
        }
        .rookList().navigationTitle("Unencrypted copy").navigationBarTitleDisplayMode(.inline)
        .disabled(working || model.busy)
        .onAppear { ExportFiles.sweep() }
        .alert("This file isn't encrypted", isPresented: $confirming) {
            Button("Export") { Task { await export() } }
                .accessibilityIdentifier("export-confirm")
            Button("Cancel", role: .cancel) {}
                .accessibilityIdentifier("export-cancel")
        } message: {
            Text("Anyone who has it can read the workouts in it. rook deletes its own copy after you save or share it.")
        }
        .sheet(item: $shared, onDismiss: finishSharing) { file in
            ShareSheet(url: file.url) { shared = nil }
                .ignoresSafeArea()
        }
    }

    private var unitSection: some View {
        Section {
            Picker("Units", selection: Binding(
                get: { unit ?? (model.unit == .lb ? .pounds : .kilograms) },
                set: { unit = $0 }
            )) {
                Text("Kilograms and km").tag(CsvUnit.kilograms)
                Text("Pounds and miles").tag(CsvUnit.pounds)
            }
            .pickerStyle(.inline)
            .labelsHidden()
            .accessibilityIdentifier("export-unit")
        } header: {
            Text("Units").foregroundStyle(RookColor.secondary)
        } footer: {
            Text("Hevy reads only kilograms.")
                .foregroundStyle(RookColor.secondary)
        }.listRowBackground(RookColor.surface)
    }

    private var chosenUnit: CsvUnit { unit ?? (model.unit == .lb ? .pounds : .kilograms) }

    private func export() async {
        working = true
        defer { working = false }
        let request: UnencryptedExport = format == .archive ? .archive : .strongCSV(chosenUnit)
        guard let data = await model.exportUnencrypted(request) else { return }
        do {
            let file = try session.prepare(data, named: request.fileName(on: .now))
            #if DEBUG
            if TestSaves.active {
                // Instead of the share sheet (#184); sharing ends either way, as onDismiss does.
                if case .failure(let error)? = TestSaves.shared.complete(file) { model.report(error) }
                finishSharing()
                return
            }
            #endif
            shared = SharedFile(url: file)
        } catch {
            model.report(error)
        }
    }

    private func finishSharing() {
        session.finish()
        #if DEBUG
        TestSaves.shared.refresh()
        #endif
    }
}

/// What an unencrypted export produces, and its file name (contracts/export-screen.md).
enum UnencryptedExport {
    case archive
    case strongCSV(CsvUnit)

    func fileName(on date: Date) -> String {
        let day = date.formatted(
            Date.ISO8601FormatStyle(timeZone: .current).year().month().day().dateSeparator(.dash)
        )
        switch self {
        case .archive: return "rook-\(day).json"
        case .strongCSV(.kilograms): return "rook-strong-kg-\(day).csv"
        case .strongCSV(.pounds): return "rook-strong-lb-\(day).csv"
        }
    }
}

private struct SharedFile: Identifiable {
    let url: URL
    var id: URL { url }
}

/// The system share sheet for one file; `done` runs when it completes or is dismissed.
private struct ShareSheet: UIViewControllerRepresentable {
    let url: URL
    let done: () -> Void

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let controller = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        controller.completionWithItemsHandler = { _, _, _, _ in done() }
        return controller
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}
