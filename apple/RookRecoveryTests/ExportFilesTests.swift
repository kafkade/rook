import RookKit
import XCTest
@testable import Rook

/// Unencrypted export files and time zone spans (spec 011, FR-002, FR-005, research R5, R7).
@MainActor
final class ExportFilesTests: XCTestCase {
    private var root: URL!

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory
            .appendingPathComponent("ExportFilesTests-\(UUID().uuidString)", isDirectory: true)
    }

    override func tearDown() async throws {
        try? FileManager.default.removeItem(at: root)
    }

    private func contents() -> [URL] {
        (try? FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)) ?? []
    }

    func testWritesAProtectedFileThenRemovesAndSweeps() throws {
        let file = try ExportFiles.write(Data("synthetic".utf8), named: "rook-2026-12-31.json", in: root)
        XCTAssertEqual(try Data(contentsOf: file), Data("synthetic".utf8))
        XCTAssertEqual(file.lastPathComponent, "rook-2026-12-31.json")
        // The simulator reports no protection class; a device does, and quickstart step 3 checks it there.
        if let protection = try FileManager.default.attributesOfItem(atPath: file.path)[.protectionKey] as? FileProtectionType {
            XCTAssertEqual(protection, .complete)
        }
        ExportFiles.remove(file)
        XCTAssertTrue(contents().isEmpty, "removing a file removes its folder")

        _ = try ExportFiles.write(Data(), named: "left.csv", in: root)
        _ = try ExportFiles.write(Data(), named: "behind.csv", in: root)
        ExportFiles.sweep(root)
        XCTAssertFalse(FileManager.default.fileExists(atPath: root.path), "the sweep removes leftovers")
    }

    func testAFailedWriteLeavesNoFolder() {
        XCTAssertThrowsError(try ExportFiles.write(Data("synthetic".utf8), named: "missing/rook.csv", in: root))
        XCTAssertTrue(contents().isEmpty, "a failed write removes its folder")
    }

    func testASessionKeepsItsFileOnlyWhileSharing() throws {
        let cancelled = ExportSession(root: root)
        cancelled.finish()
        XCTAssertTrue(contents().isEmpty, "a cancelled export writes nothing")

        for _ in ["completed", "cancelled sharing", "failed sharing"] {
            let session = ExportSession(root: root)
            let file = try session.prepare(Data("synthetic".utf8), named: "rook-strong-kg-2026-12-31.csv")
            XCTAssertTrue(FileManager.default.fileExists(atPath: file.path))
            session.finish()
            XCTAssertNil(session.file)
            XCTAssertTrue(contents().isEmpty, "sharing ending removes the copy")
        }
    }

    func testZoneSpansFollowDaylightSavingChanges() throws {
        let berlin = try XCTUnwrap(TimeZone(identifier: "Europe/Berlin"))
        let now = Date(timeIntervalSince1970: 1_798_675_200)  // 2026-12-31T00:00:00Z
        let spans = ExportZone.spans(in: berlin, now: now)
        XCTAssertEqual(spans.first, ZoneSpan(fromMs: 946_684_800_000, offsetSeconds: 3_600))
        XCTAssertTrue(spans.contains(ZoneSpan(fromMs: 1_774_746_000_000, offsetSeconds: 7_200)),
                      "summer time from 2026-03-29T01:00:00Z")
        XCTAssertTrue(zip(spans, spans.dropFirst()).allSatisfy { $0.fromMs < $1.fromMs })
        XCTAssertLessThan(spans.count, 1_000)
        XCTAssertLessThan(try XCTUnwrap(spans.last).fromMs, Int64(now.timeIntervalSince1970 * 1_000) + 86_400_000)

        let utc = ExportZone.spans(in: try XCTUnwrap(TimeZone(identifier: "UTC")), now: now)
        XCTAssertEqual(utc, [ZoneSpan(fromMs: 946_684_800_000, offsetSeconds: 0)])
    }
}
