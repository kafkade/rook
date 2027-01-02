import Foundation
import UserNotifications
import RookKit

/// The device record for backups and reminders (spec 015, data-model.md "Backup record";
/// research R1): dates, a cadence and the library's ID only. It holds no training data and is
/// never logged (FR-014). It lives outside the library because every restore makes a new one.
struct BackupRecord: Codable, Equatable, Sendable {
    enum Kind: String, Codable, Sendable { case saved, restored }

    enum Cadence: String, Codable, CaseIterable, Sendable {
        case off, weekly, fortnightly, monthly

        var engine: BackupCadence? {
            switch self {
            case .off: nil
            case .weekly: .weekly
            case .fortnightly: .fortnightly
            case .monthly: .monthly
            }
        }
    }

    var library: String?
    var lastBackupMs: Int64?
    var lastBackupKind: Kind?
    var cadence: Cadence = .off
    var remindersOnMs: Int64?
    var nudgeShown = false

    /// The last backup, when it belongs to the open `library`; another library's reads as none.
    func lastBackup(for library: String?) -> (ms: Int64, kind: Kind)? {
        guard let library, self.library == library, let ms = lastBackupMs, let kind = lastBackupKind else {
            return nil
        }
        return (ms, kind)
    }

    /// A saved backup or a completed restore of `library` at `ms` (research R7, spec D3).
    mutating func record(_ kind: Kind, library: String, at ms: Int64) {
        self.library = library
        lastBackupMs = ms
        lastBackupKind = kind
    }
}

protocol BackupRecordStore: Sendable {
    func load() -> BackupRecord
    func save(_ record: BackupRecord)
}

/// The record in `UserDefaults`, as collapsed folders are (spec 007, research R11).
struct DefaultsBackupRecordStore: BackupRecordStore {
    private var key: String {
        var key = "backupReminders"
        #if DEBUG
        // Each UI-test store gets its own, so no test inherits another's backup or nudge.
        if let test = ProcessInfo.processInfo.environment["ROOK_TEST_ID"] { key += "." + test }
        #endif
        return key
    }

    func load() -> BackupRecord {
        guard let data = UserDefaults.standard.data(forKey: key),
              let record = try? JSONDecoder().decode(BackupRecord.self, from: data) else { return BackupRecord() }
        return record
    }

    func save(_ record: BackupRecord) {
        guard let data = try? JSONEncoder().encode(record) else { return }
        UserDefaults.standard.set(data, forKey: key)
    }
}

enum NotificationPermission: Sendable { case allowed, denied, notDetermined }

/// The notification center as backup reminders use it, so tests can record instead (research R8).
protocol BackupNotifications: Sendable {
    func permission() async -> NotificationPermission
    func requestPermission() async -> Bool
    /// Replaces every pending backup reminder with one per date, in order.
    func replace(with dates: [DateComponents]) async throws
    func removeAll() async
}

/// Fixed wording with no training data, the same locked or unlocked (FR-006, ADR 0008).
enum BackupReminderText {
    static let title = String(localized: "Time for a backup")
    static let body = String(localized: "Save an encrypted backup so your training history is safe if you lose this phone.")
    static let kind = "backup"
    static let identifiers = (0..<3).map { "rook.backup.\($0)" }
}

struct SystemBackupNotifications: BackupNotifications {
    func permission() async -> NotificationPermission {
        switch await UNUserNotificationCenter.current().notificationSettings().authorizationStatus {
        case .authorized, .provisional, .ephemeral: .allowed
        case .notDetermined: .notDetermined
        default: .denied
        }
    }

    func requestPermission() async -> Bool {
        (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])) ?? false
    }

    func replace(with dates: [DateComponents]) async throws {
        await removeAll()
        let center = UNUserNotificationCenter.current()
        for (identifier, date) in zip(BackupReminderText.identifiers, dates) {
            let content = UNMutableNotificationContent()
            content.title = BackupReminderText.title
            content.body = BackupReminderText.body
            content.sound = .default
            content.userInfo = ["rook": BackupReminderText.kind]
            try await center.add(UNNotificationRequest(
                identifier: identifier, content: content, trigger: Self.trigger(for: date, first: identifier == BackupReminderText.identifiers[0])
            ))
        }
    }

    private static func trigger(for date: DateComponents, first: Bool) -> UNNotificationTrigger {
        #if DEBUG
        // `ROOK_TEST_REMINDER_AFTER=<seconds>`: the first reminder comes that soon, so a UI test
        // can see a real one delivered and tap it (#184). Which reminders exist, and their
        // text, are unchanged.
        if first, let seconds = ProcessInfo.processInfo.environment["ROOK_TEST_REMINDER_AFTER"].flatMap(TimeInterval.init),
           seconds > 0 {
            return UNTimeIntervalNotificationTrigger(timeInterval: seconds, repeats: false)
        }
        #endif
        return UNCalendarNotificationTrigger(dateMatching: date, repeats: false)
    }

    func removeAll() async {
        UNUserNotificationCenter.current().removePendingNotificationRequests(withIdentifiers: BackupReminderText.identifiers)
    }
}

#if DEBUG
/// Records what would be scheduled, for app-hosted and UI tests (`ROOK_TEST_NOTIFICATIONS`).
final class RecordingBackupNotifications: BackupNotifications, @unchecked Sendable {
    private let lock = NSLock()
    private var granted: NotificationPermission
    private var pending: [DateComponents] = []
    private(set) var requests = 0

    init(permission: NotificationPermission) { granted = permission }

    var scheduled: [DateComponents] { lock.withLock { pending } }

    func permission() async -> NotificationPermission { lock.withLock { granted } }

    func requestPermission() async -> Bool {
        lock.withLock {
            requests += 1
            if granted == .notDetermined { granted = .allowed }
            return granted == .allowed
        }
    }

    func replace(with dates: [DateComponents]) async throws { lock.withLock { pending = dates } }

    func removeAll() async { lock.withLock { pending = [] } }
}
#endif

/// When reminders and the nudge are due (spec 015, research R3, R4, R10). The rule for when a
/// reminder is due is Rust's (`backupReminderDue`); this picks the time of day.
enum BackupReminderPlan {
    static let hour = 10

    /// Local dates for the pending reminders: none when off, nothing is waiting, or a workout is
    /// in progress; else the first 10:00 at or after the due instant and two more a cadence apart.
    static func dates(
        record: BackupRecord, library: String?, waiting: UInt32, workoutInProgress: Bool,
        now: Date, calendar: Calendar
    ) -> [DateComponents] {
        guard let cadence = record.cadence.engine, !workoutInProgress else { return [] }
        let nowMs = Int64(now.timeIntervalSince1970 * 1_000)
        let anchor = record.lastBackup(for: library)?.ms ?? record.remindersOnMs ?? nowMs
        guard var due = backupReminderDue(anchorMs: anchor, cadence: cadence, waiting: waiting, nowMs: nowMs) else {
            return []
        }
        var dates: [DateComponents] = []
        for _ in 0..<3 {
            guard let local = at(hour, onOrAfter: Date(timeIntervalSince1970: Double(due) / 1_000), calendar: calendar),
                  let next = backupReminderDue(anchorMs: due, cadence: cadence, waiting: 1, nowMs: due) else { break }
            // Floating: no time zone, so the reminder follows the phone's clock (research R3).
            dates.append(calendar.dateComponents([.year, .month, .day, .hour, .minute], from: local))
            due = next
        }
        return dates
    }

    /// The first `hour`:00 local at or after `date`.
    static func at(_ hour: Int, onOrAfter date: Date, calendar: Calendar) -> Date? {
        guard let same = calendar.date(bySettingHour: hour, minute: 0, second: 0, of: date) else { return nil }
        return same >= date ? same : calendar.date(byAdding: .day, value: 1, to: same)
    }

    /// Once per device, after three finished workouts, with no backup on this library and
    /// reminders off (FR-015, FR-016).
    static func nudgeDue(record: BackupRecord, library: String?, finished: UInt32) -> Bool {
        !record.nudgeShown && record.lastBackup(for: library) == nil && record.cadence == .off && finished >= 3
    }
}
