import Foundation
import UserNotifications

protocol RestNotifications: Sendable {
    func authorized() async -> Bool
    /// `detail` names the exercise only when the user opted in (ADR 0008).
    func schedule(after interval: TimeInterval, detail: String?) async throws
    func withdraw() async
}

struct SystemRestNotifications: RestNotifications {
    func authorized() async -> Bool {
        let settings = await UNUserNotificationCenter.current().notificationSettings()
        return settings.authorizationStatus == .authorized || settings.authorizationStatus == .provisional
    }

    func schedule(after interval: TimeInterval, detail: String?) async throws {
        let content = UNMutableNotificationContent()
        content.title = String(localized: "Rest finished")
        content.body = detail.map { String(localized: "\($0) · Return when you're ready.") }
            ?? String(localized: "Return when you're ready.")
        content.sound = .default
        try await UNUserNotificationCenter.current().add(UNNotificationRequest(
            identifier: "rook.rest", content: content,
            trigger: UNTimeIntervalNotificationTrigger(timeInterval: max(1, interval), repeats: false)
        ))
    }

    func withdraw() async {
        let center = UNUserNotificationCenter.current()
        center.removePendingNotificationRequests(withIdentifiers: ["rook.rest"])
        center.removeDeliveredNotifications(withIdentifiers: ["rook.rest"])
    }
}
