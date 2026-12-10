import ActivityKit
import SwiftUI
import WidgetKit

@main
struct RookRestActivityBundle: WidgetBundle {
    var body: some Widget {
        RestActivityWidget()
    }
}

/// Route-marker colours on the dark navy surface, matching `Theme.swift`'s
/// dark variants (DESIGN.md): the Lock Screen activity always uses them.
private enum RestStyle {
    static let accent = Color(red: 0.573, green: 0.749, blue: 0.859)
    static let secondary = Color(red: 0.70, green: 0.77, blue: 0.85)
    static let track = Color(red: 0.21, green: 0.28, blue: 0.37)
    static let canvas = Color(red: 0.063, green: 0.114, blue: 0.188)
}

struct RestActivityWidget: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: RestActivityAttributes.self) { context in
            RestLockScreen(state: context.state, finished: context.isStale)
                .activityBackgroundTint(RestStyle.canvas)
                .activitySystemActionForegroundColor(RestStyle.accent)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Label(context.isStale ? "Rest finished" : "Rest", systemImage: "timer")
                        .font(.subheadline).foregroundStyle(RestStyle.secondary)
                        .padding(.leading, 6)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    RestClock(state: context.state, finished: context.isStale)
                        .font(.title.bold().monospacedDigit())
                        .padding(.trailing, 6)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    RestBar(state: context.state, finished: context.isStale).padding(.horizontal, 6)
                }
            } compactLeading: {
                Image(systemName: "timer").foregroundStyle(RestStyle.accent)
                    .accessibilityLabel("Rest")
            } compactTrailing: {
                RestClock(state: context.state, finished: context.isStale)
                    .font(.body.bold().monospacedDigit())
                    .frame(maxWidth: 52)
            } minimal: {
                RestClock(state: context.state, finished: context.isStale)
                    .font(.caption2.bold().monospacedDigit())
            }
            .keylineTint(RestStyle.accent)
        }
    }
}

/// L1: title, large countdown with its end time, and a route-marker bar.
private struct RestLockScreen: View {
    let state: RestActivityAttributes.ContentState
    let finished: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .lastTextBaseline) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(title).font(.subheadline).foregroundStyle(RestStyle.secondary)
                    if finished {
                        Text("Ready for your next set").font(.title3.bold()).foregroundStyle(RestStyle.accent)
                    } else {
                        RestClock(state: state, finished: false, alignment: .leading)
                            .font(.largeTitle.bold().monospacedDigit())
                    }
                }
                Spacer(minLength: 8)
                if !finished {
                    Text("Ends \(state.end, style: .time)")
                        .font(.footnote).foregroundStyle(RestStyle.secondary)
                }
            }
            RestBar(state: state, finished: finished)
        }
        .padding(16)
        .accessibilityElement(children: .combine)
    }

    private var title: String {
        // Stale content stays generic: it can linger on the Lock Screen.
        if finished { return String(localized: "rook · Rest finished") }
        return state.label.map { String(localized: "Rest · \($0)") } ?? String(localized: "rook · Rest")
    }
}

/// A system countdown, accurate while rook is suspended.
private struct RestClock: View {
    let state: RestActivityAttributes.ContentState
    let finished: Bool
    var alignment: TextAlignment = .trailing

    var body: some View {
        Group {
            if finished {
                Text("0:00")
            } else {
                Text(timerInterval: Date.distantPast...state.end, countsDown: true)
            }
        }
        .foregroundStyle(RestStyle.accent)
        .multilineTextAlignment(alignment)
    }
}

/// Fills toward the deadline; rests saved before archive 7 have no start and no bar.
private struct RestBar: View {
    let state: RestActivityAttributes.ContentState
    let finished: Bool

    var body: some View {
        if finished {
            ProgressView(value: 1).tint(RestStyle.accent)
        } else if let start = state.start, start < state.end {
            ProgressView(timerInterval: start...state.end, countsDown: false) { EmptyView() } currentValueLabel: { EmptyView() }
                .tint(RestStyle.accent)
        }
    }
}
