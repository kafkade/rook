import ActivityKit
import Foundation
import RookKit

/// The rest countdown rook shows outside the app: the rest notification and
/// the Live Activity. `label` is the exercise name only when the user opted in
/// to Lock Screen detail (ADR 0008); otherwise surfaces stay generic.
struct RestSurface: Equatable, Sendable {
    let start: Date?
    let end: Date
    let label: String?
}

/// What the stored workout asks the Lock Screen surfaces to show.
struct RestTargets: Equatable, Sendable {
    var surface: RestSurface?
    var alerts: Bool
    var activity: Bool

    static let none = RestTargets(surface: nil, alerts: false, activity: false)

    /// Rest shows only while a deadline is ahead in an unpaused active workout.
    static func from(_ snapshot: Snapshot?, now: Date = .now) -> RestTargets {
        guard let snapshot else { return .none }
        var surface: RestSurface?
        if let workout = snapshot.active, !workout.isPaused, let endMs = workout.restEndMs {
            let end = RookNumber.date(endMs)
            if end > now {
                let label = snapshot.lockScreenDetail ? workout.restExercise?.name : nil
                surface = RestSurface(start: workout.restStartMs.map(RookNumber.date), end: end, label: label)
            }
        }
        return RestTargets(surface: surface, alerts: snapshot.restAlerts, activity: snapshot.restLiveActivity)
    }
}

extension Workout {
    var isPaused: Bool { pauses.last.map { $0.endMs == nil } ?? false }

    /// The row whose completed set started, or would start, rest.
    var restExercise: WorkoutExercise? {
        guard let id = restSetId else { return nil }
        return exercises.first { $0.sets.contains { $0.id == id } }
    }

    /// Time excluding pauses, using the Rust duration rule.
    func activeSeconds(at date: Date) -> TimeInterval {
        let now = Int64((date.timeIntervalSince1970 * 1000).rounded(.down))
        return Double(activeMs(startedMs: startedMs, finishedMs: finishedMs, pauses: pauses, nowMs: now)) / 1000
    }

    var pausedSeconds: TimeInterval {
        guard let end = finishedMs else { return 0 }
        return Double(end - startedMs) / 1000 - activeSeconds(at: RookNumber.date(end))
    }
}

/// Presents at most one rest Live Activity. Implementations never read the
/// store, Keychain, or an App Group: content arrives from the unlocked app.
protocol RestActivities: Sendable {
    /// Whether a rook rest activity is currently presented.
    func isPresenting() async -> Bool
    /// Shows `surface`, updating the presented activity or requesting one.
    /// `allowRequest` is false while the app is covered, when ActivityKit
    /// cannot start a new activity.
    func show(_ surface: RestSurface, allowRequest: Bool) async throws
    /// Ends every rook rest activity immediately.
    func endAll() async
}

struct SystemRestActivities: RestActivities {
    func isPresenting() async -> Bool {
        !Activity<RestActivityAttributes>.activities.isEmpty
    }

    func show(_ surface: RestSurface, allowRequest: Bool) async throws {
        let state = RestActivityAttributes.ContentState(start: surface.start, end: surface.end, label: surface.label)
        let content = ActivityContent(state: state, staleDate: surface.end)
        let activities = Activity<RestActivityAttributes>.activities
        // Keep one: duplicates from an earlier launch end now.
        for extra in activities.dropFirst() { await extra.end(nil, dismissalPolicy: .immediate) }
        if let current = activities.first {
            await current.update(content)
            return
        }
        guard allowRequest, ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        _ = try Activity.request(attributes: RestActivityAttributes(), content: content, pushType: nil)
    }

    func endAll() async {
        for activity in Activity<RestActivityAttributes>.activities {
            await activity.end(nil, dismissalPolicy: .immediate)
        }
    }
}
