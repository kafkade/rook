import Foundation
import UserNotifications

protocol RestNotifications: Sendable {
    func authorized() async -> Bool
    func schedule(after interval: TimeInterval) async throws
    func withdraw() async
}

struct SystemRestNotifications: RestNotifications {
    func authorized() async -> Bool {
        let settings = await UNUserNotificationCenter.current().notificationSettings()
        return settings.authorizationStatus == .authorized || settings.authorizationStatus == .provisional
    }

    func schedule(after interval: TimeInterval) async throws {
        let content = UNMutableNotificationContent()
        content.title = "Rest finished"
        content.body = "Return when you're ready."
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
