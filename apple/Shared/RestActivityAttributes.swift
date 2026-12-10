import ActivityKit
import Foundation

/// The rest countdown Live Activity, shared by the app and its widget
/// extension. It carries no workout identity: only the countdown and, when
/// the user opted in (ADR 0008), the exercise name.
struct RestActivityAttributes: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        /// When the rest started; absent for rests saved before archive 7.
        var start: Date?
        var end: Date
        /// The exercise name, only with "Show exercise on Lock Screen".
        var label: String?
    }
}
