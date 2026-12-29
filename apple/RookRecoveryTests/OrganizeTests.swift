import RookKit
import SwiftUI
import XCTest
@testable import Rook

/// The drag mapping in Organize (spec 007, research R8, SC-005), checked without the interface.
final class OrganizeTests: XCTestCase {
    /// Folders and their routines in order, then the routines in no folder.
    private struct Arrangement: Equatable {
        var folders: [(id: String, routines: [String])]
        var unfiled: [String]

        static func == (lhs: Arrangement, rhs: Arrangement) -> Bool {
            lhs.unfiled == rhs.unfiled && lhs.folders.map(\.id) == rhs.folders.map(\.id)
                && lhs.folders.map(\.routines) == rhs.folders.map(\.routines)
        }

        var rows: [OrganizeRow] {
            func routine(_ id: String, _ folder: String?) -> OrganizeRow {
                .routine(Routine(id: id, name: id, folderId: folder, exercises: []))
            }
            guard !folders.isEmpty else { return unfiled.map { routine($0, nil) } }
            var rows: [OrganizeRow] = []
            for folder in folders {
                rows.append(.folder(RoutineFolder(id: folder.id, name: folder.id)))
                rows += folder.routines.map { routine($0, folder.id) }
            }
            return rows + [.noFolder] + unfiled.map { routine($0, nil) }
        }

        /// Reads a list after a drop: a routine above every heading belongs to the first folder.
        init(reading rows: [OrganizeRow]) {
            enum Target { case leading, folder(Int), unfiled }
            folders = []
            unfiled = []
            var leading: [String] = []
            var target: Target = rows.contains { if case .folder = $0 { true } else { false } } ? .leading : .unfiled
            for row in rows {
                switch row {
                case .folder(let folder):
                    folders.append((folder.id, []))
                    target = .folder(folders.count - 1)
                case .noFolder:
                    target = .unfiled
                case .routine(let routine):
                    switch target {
                    case .leading: leading.append(routine.id)
                    case .folder(let i): folders[i].routines.append(routine.id)
                    case .unfiled: unfiled.append(routine.id)
                    }
                }
            }
            if !folders.isEmpty { folders[0].routines.insert(contentsOf: leading, at: 0) }
        }

        init(folders: [(String, [String])], unfiled: [String]) {
            self.folders = folders.map { (id: $0.0, routines: $0.1) }
            self.unfiled = unfiled
        }

        /// What Rust does for each command, in its simplest form.
        func applying(_ command: OrganizeCommand) -> Arrangement {
            var result = self
            switch command {
            case .moveRoutine(let id, let folder, let index):
                result.unfiled.removeAll { $0 == id }
                for i in result.folders.indices { result.folders[i].routines.removeAll { $0 == id } }
                if let folder, let i = result.folders.firstIndex(where: { $0.id == folder }) {
                    result.folders[i].routines.insert(id, at: Int(index))
                } else {
                    result.unfiled.insert(id, at: Int(index))
                }
            case .moveFolder(let id, let index):
                guard let i = result.folders.firstIndex(where: { $0.id == id }) else { return result }
                let folder = result.folders.remove(at: i)
                result.folders.insert(folder, at: Int(index))
            }
            return result
        }
    }

    /// 20 routines: four folders, one of them empty, and five routines in no folder.
    private let arranged = Arrangement(folders: [
        ("A", (1...5).map { "a\($0)" }),
        ("B", (1...6).map { "b\($0)" }),
        ("C", []),
        ("D", (1...4).map { "d\($0)" })
    ], unfiled: (1...5).map { "n\($0)" })

    func testEveryDragMapsToTheArrangementTheDroppedListShows() {
        let rows = arranged.rows
        XCTAssertEqual(rows.count, 25)
        for source in rows.indices {
            for destination in 0...rows.count {
                let command = OrganizeRow.command(rows: rows, from: [source], to: destination)
                var dropped = rows
                dropped.move(fromOffsets: [source], toOffset: destination)
                let expected: Arrangement
                switch rows[source] {
                case .noFolder:
                    XCTAssertNil(command, "No folder never moves (\(source) → \(destination))")
                    continue
                case .folder:
                    // The folder takes its routines along; only the folder order changes.
                    let order = dropped.compactMap { if case .folder(let f) = $0 { f.id } else { nil } }
                    var reordered = arranged
                    reordered.folders = order.map { id in arranged.folders.first { $0.id == id }! }
                    expected = reordered
                case .routine:
                    expected = Arrangement(reading: dropped)
                }
                let result = command.map(arranged.applying) ?? arranged
                XCTAssertEqual(result, expected, "\(rows[source].id): \(source) → \(destination), \(String(describing: command))")
                if result == arranged { XCTAssertNil(command, "No command for a drop that changes nothing (\(source) → \(destination))") }
            }
        }
    }

    func testNamedDrops() {
        let rows = arranged.rows
        func index(_ id: String) -> Int { rows.firstIndex { $0.id == id }! }
        let c = index("folder-C"), noFolder = index("no-folder")
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [index("routine-n2")], to: c + 1),
                       .moveRoutine("n2", folder: "C", index: 0), "into the empty folder")
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [index("routine-a1")], to: noFolder),
                       .moveRoutine("a1", folder: "D", index: 4), "at the end of the last folder")
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [index("routine-n5")], to: 0),
                       .moveRoutine("n5", folder: "A", index: 0), "above the first heading")
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [index("folder-D")], to: 0),
                       .moveFolder("D", index: 0), "a folder moved up")
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [index("folder-A")], to: index("folder-D")),
                       .moveFolder("A", index: 2), "a folder moved down")
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [index("routine-b3")], to: index("routine-b3")), nil,
                       "a drop in place")
        XCTAssertNil(OrganizeRow.command(rows: rows, from: [noFolder], to: 0), "No folder")
        XCTAssertNil(OrganizeRow.command(rows: rows, from: [0, 1], to: 5), "more than one row")
    }

    func testWithoutFoldersRoutinesMoveInOneList() {
        let plain = Arrangement(folders: [], unfiled: ["w", "x", "y", "z"])
        let rows = plain.rows
        XCTAssertFalse(rows.contains(.noFolder), "no headings without folders")
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [3], to: 0), .moveRoutine("z", folder: nil, index: 0))
        XCTAssertEqual(OrganizeRow.command(rows: rows, from: [0], to: 4), .moveRoutine("w", folder: nil, index: 3))
        XCTAssertNil(OrganizeRow.command(rows: rows, from: [1], to: 2))
    }
}
