import RookKit
import XCTest
@testable import Rook

/// Backup reminders and the one-time nudge (spec 015, research R1, R3, R4, R7, R10).
@MainActor
final class BackupReminderTests: XCTestCase {
    private var calendar: Calendar!

    override func setUp() async throws {
        calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try XCTUnwrap(TimeZone(identifier: "America/Los_Angeles"))
    }

    private func date(_ year: Int, _ month: Int, _ day: Int, _ hour: Int, _ minute: Int = 0) throws -> Date {
        try XCTUnwrap(calendar.date(from: DateComponents(year: year, month: month, day: day, hour: hour, minute: minute)))
    }

    private func ms(_ date: Date) -> Int64 { Int64(date.timeIntervalSince1970 * 1_000) }

    private func record(_ cadence: BackupRecord.Cadence, backup: Date?, library: String = "L") -> BackupRecord {
        var record = BackupRecord()
        record.cadence = cadence
        if let backup { record.record(.saved, library: library, at: ms(backup)) }
        return record
    }

    private func plan(
        _ record: BackupRecord, waiting: UInt32, now: Date, library: String = "L", inProgress: Bool = false
    ) -> [DateComponents] {
        BackupReminderPlan.dates(
            record: record, library: library, waiting: waiting, workoutInProgress: inProgress,
            now: now, calendar: calendar
        )
    }

    private func day(_ components: DateComponents) -> [Int?] {
        [components.year, components.month, components.day, components.hour, components.minute]
    }

    // T007: recording backups and restores (FR-002, FR-013, D3 = A).

    func testABackupBelongsToItsLibraryAndARestoreIsRecordedAsOne() throws {
        var record = BackupRecord()
        XCTAssertNil(record.lastBackup(for: "L"), "none yet")
        let saved = try date(2027, 1, 1, 9)
        record.record(.saved, library: "L", at: ms(saved))
        XCTAssertEqual(record.lastBackup(for: "L")?.ms, ms(saved))
        XCTAssertEqual(record.lastBackup(for: "L")?.kind, .saved)
        XCTAssertNil(record.lastBackup(for: "M"), "another library's backup reads as none")
        XCTAssertNil(record.lastBackup(for: nil))
        let restored = try date(2027, 1, 2, 9)
        record.record(.restored, library: "M", at: ms(restored))
        XCTAssertEqual(record.lastBackup(for: "M")?.kind, .restored, "a restore counts as a backup")
        XCTAssertNil(record.lastBackup(for: "L"))
    }

    func testTheRecordKeepsOnlyDatesACadenceAndTheLibrary() throws {
        var record = BackupRecord()
        record.record(.saved, library: "0123abcd", at: 1_767_225_600_000)
        record.cadence = .monthly
        record.remindersOnMs = 1_767_225_600_000
        record.nudgeShown = true
        let json = try XCTUnwrap(String(data: JSONEncoder().encode(record), encoding: .utf8))
        let keys = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any]).keys.sorted()
        XCTAssertEqual(keys, ["cadence", "lastBackupKind", "lastBackupMs", "library", "nudgeShown", "remindersOnMs"])
        XCTAssertEqual(try JSONDecoder().decode(BackupRecord.self, from: Data(json.utf8)), record)
    }

    // T010: reminders (SC-001, SC-003, SC-004, SC-005, FR-005, FR-006, FR-008, FR-010, FR-011).

    func testNothingIsScheduledUntilTheLifterTurnsRemindersOn() throws {
        XCTAssertEqual(BackupRecord().cadence, .off)
        XCTAssertTrue(plan(BackupRecord(), waiting: 40, now: try date(2027, 3, 1, 12)).isEmpty)
    }

    func testThreeRemindersAtTenOClockOneCadenceApartWhileWorkoutsWait() throws {
        let backup = try date(2027, 1, 4, 8)
        for (cadence, days) in [(BackupRecord.Cadence.weekly, 7), (.fortnightly, 14), (.monthly, 30)] {
            let dates = plan(record(cadence, backup: backup), waiting: 2, now: try date(2027, 1, 5, 12))
            XCTAssertEqual(dates.count, 3, "\(cadence)")
            for (index, components) in dates.enumerated() {
                let expected = try XCTUnwrap(calendar.date(byAdding: .day, value: days * (index + 1), to: try date(2027, 1, 4, 10)))
                XCTAssertEqual(day(components), day(calendar.dateComponents([.year, .month, .day, .hour, .minute], from: expected)), "\(cadence) \(index)")
                XCTAssertNil(components.timeZone, "floating, so the reminder follows the phone's clock")
            }
        }
    }

    func testNoReminderWithNothingWaitingSoABackupClearsThem() throws {
        let backup = try date(2027, 1, 4, 8)
        XCTAssertTrue(plan(record(.weekly, backup: backup), waiting: 0, now: try date(2027, 2, 1, 12)).isEmpty)
    }

    func testAReminderOverdueComesAtTheNextTenOClockAndNeverTwiceADay() throws {
        let backup = try date(2027, 1, 4, 8)
        let dates = plan(record(.weekly, backup: backup), waiting: 1, now: try date(2027, 2, 1, 15))
        XCTAssertEqual(day(dates[0]), [2027, 2, 2, 10, 0], "tomorrow at 10, not now")
        XCTAssertEqual(day(dates[1]), [2027, 2, 9, 10, 0])
        XCTAssertEqual(Set(dates.map { [$0.year, $0.month, $0.day] }).count, dates.count, "one a day at most")
    }

    func testWithoutABackupTheCadenceCountsFromWhenRemindersWereTurnedOn() throws {
        var record = record(.weekly, backup: nil)
        record.remindersOnMs = ms(try date(2027, 1, 4, 9))
        let dates = plan(record, waiting: 3, now: try date(2027, 1, 4, 9))
        XCTAssertEqual(day(dates[0]), [2027, 1, 11, 10, 0])
        let other = plan(self.record(.weekly, backup: try date(2026, 6, 1, 9), library: "M"), waiting: 3, now: try date(2027, 1, 4, 9))
        XCTAssertEqual(day(other[0]), [2027, 1, 11, 10, 0], "another library's backup doesn't anchor")
    }

    func testTheReminderTextIsFixedAndHoldsNoTrainingData() {
        XCTAssertEqual(BackupReminderText.title, "Time for a backup")
        XCTAssertEqual(BackupReminderText.body, "Save an encrypted backup so your training history is safe if you lose this phone.")
        XCTAssertEqual(BackupReminderText.identifiers, ["rook.backup.0", "rook.backup.1", "rook.backup.2"])
    }

    func testTurningRemindersOnAsksOnceStartsTheCadenceAndTurningThemOffRemovesThem() async throws {
        let store = MemoryBackupRecordStore()
        let notifications = RecordingBackupNotifications(permission: .notDetermined)
        let model = RookModel(backupRecords: store, backupNotifications: notifications)
        await model.setBackupReminders(.monthly)
        XCTAssertEqual(notifications.requests, 1, "turning reminders on asks for permission")
        XCTAssertEqual(store.saved.cadence, .monthly)
        let turnedOn = try XCTUnwrap(store.saved.remindersOnMs, "the cadence counts from now")
        await model.setBackupReminders(.weekly)
        XCTAssertEqual(notifications.requests, 1, "changing the cadence doesn't ask again")
        XCTAssertEqual(store.saved.remindersOnMs, turnedOn, "or restart the count")
        try await notifications.replace(with: [DateComponents(hour: 10)])
        await model.setBackupReminders(.off)
        XCTAssertTrue(notifications.scheduled.isEmpty, "turning reminders off removes every pending one")
        XCTAssertEqual(store.saved.cadence, .off)

        let deniedStore = MemoryBackupRecordStore()
        let denied = RecordingBackupNotifications(permission: .denied)
        let refused = RookModel(backupRecords: deniedStore, backupNotifications: denied)
        await refused.setBackupReminders(.monthly)
        XCTAssertEqual(denied.requests, 0, "a decided permission isn't asked again")
        XCTAssertEqual(deniedStore.saved.cadence, .monthly, "a denial keeps the choice")
    }

    // T016: never during a workout (SC-007, FR-009).

    func testAWorkoutInProgressHoldsRemindersUntilTheNextTenOClockAfterIt() throws {
        let backup = try date(2027, 1, 4, 8)
        let during = plan(record(.weekly, backup: backup), waiting: 2, now: try date(2027, 1, 20, 9, 30), inProgress: true)
        XCTAssertTrue(during.isEmpty)
        let after = plan(record(.weekly, backup: backup), waiting: 2, now: try date(2027, 1, 20, 11, 5))
        XCTAssertEqual(day(after[0]), [2027, 1, 21, 10, 0], "the next 10:00, never the moment it ends")
    }

    // T018: the one-time nudge (FR-015, FR-016).

    func testTheNudgeIsDueOnceAfterThreeFinishedWorkoutsWithNoBackupAndRemindersOff() throws {
        var record = BackupRecord()
        XCTAssertFalse(BackupReminderPlan.nudgeDue(record: record, library: "L", finished: 2))
        XCTAssertTrue(BackupReminderPlan.nudgeDue(record: record, library: "L", finished: 3))
        record.nudgeShown = true
        XCTAssertFalse(BackupReminderPlan.nudgeDue(record: record, library: "L", finished: 9), "once per device")
        var backedUp = BackupRecord()
        backedUp.record(.restored, library: "L", at: 1)
        XCTAssertFalse(BackupReminderPlan.nudgeDue(record: backedUp, library: "L", finished: 9), "not after a backup or restore")
        XCTAssertTrue(BackupReminderPlan.nudgeDue(record: backedUp, library: "M", finished: 9), "another library's backup doesn't count")
        var reminding = BackupRecord()
        reminding.cadence = .monthly
        XCTAssertFalse(BackupReminderPlan.nudgeDue(record: reminding, library: "L", finished: 9), "not with reminders on")
    }
}

private final class MemoryBackupRecordStore: BackupRecordStore, @unchecked Sendable {
    private let lock = NSLock()
    private var record = BackupRecord()

    var saved: BackupRecord { lock.withLock { record } }

    func load() -> BackupRecord { saved }

    func save(_ record: BackupRecord) { lock.withLock { self.record = record } }
}
