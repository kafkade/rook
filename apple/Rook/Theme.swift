import SwiftUI
import UIKit

enum RookColor {
    private static func adaptive(_ light: UIColor, _ dark: UIColor) -> Color {
        Color(uiColor: UIColor { traits in traits.userInterfaceStyle == .dark ? dark : light })
    }
    static let canvas = adaptive(
        UIColor(red: 0.93, green: 0.95, blue: 0.97, alpha: 1),
        UIColor(red: 0.063, green: 0.114, blue: 0.188, alpha: 1)
    )
    static let surface = adaptive(
        .white, UIColor(red: 0.098, green: 0.161, blue: 0.251, alpha: 1)
    )
    static let secondary = adaptive(
        UIColor(red: 0.31, green: 0.38, blue: 0.47, alpha: 1),
        UIColor(red: 0.70, green: 0.77, blue: 0.85, alpha: 1)
    )
    /// The brand blue: Flexoki blue-600 #205EA6 in light, blue-200 #92BFDB in dark (ADR 0014).
    static let accent = adaptive(
        UIColor(red: 0.125, green: 0.369, blue: 0.651, alpha: 1),
        UIColor(red: 0.573, green: 0.749, blue: 0.859, alpha: 1)
    )
    static let onAccent = adaptive(
        .white, UIColor(red: 0.063, green: 0.114, blue: 0.188, alpha: 1)
    )
    /// Unreachable plate loads (spec 003): burnt orange #9A3412 in light,
    /// peach #F6B98A in dark; both at least 4.5:1 on the surface.
    static let warning = adaptive(
        UIColor(red: 0.604, green: 0.204, blue: 0.071, alpha: 1),
        UIColor(red: 0.965, green: 0.725, blue: 0.541, alpha: 1)
    )
    static let track = adaptive(
        UIColor(red: 0.76, green: 0.81, blue: 0.87, alpha: 1),
        UIColor(red: 0.21, green: 0.28, blue: 0.37, alpha: 1)
    )
}

extension View {
    func rookList() -> some View {
        self.scrollContentBackground(.hidden).background(RookColor.canvas)
            .tint(RookColor.accent)
    }
    func rookPrimary() -> some View {
        self.buttonStyle(.borderedProminent)
            .tint(RookColor.accent).foregroundStyle(RookColor.onAccent)
    }

    /// Covers a sheet or full-screen cover while the scene isn't active, as the root is (spec 009, FR-006).
    func rookPrivacyCover() -> some View { coverWhenInactive { RookCoverView() } }

    func rookIssueHost(active: Bool = true) -> some View {
        modifier(RookIssueHost(active: active))
    }

    /// Hosts issues for a stacked sheet; only the topmost layer presents them.
    func rookIssueLayer() -> some View { modifier(RookIssueLayer()) }
}

private struct RookIssueLayer: ViewModifier {
    @EnvironmentObject private var model: RookModel
    @State private var level: Int?
    func body(content: Content) -> some View {
        content
            .rookIssueHost(active: level != nil && level == model.issueLayers)
            .onAppear { model.issueLayers += 1; level = model.issueLayers }
            .onDisappear { model.issueLayers -= 1; level = nil }
    }
}

/// What the app switcher shows instead of rook's content, drawn by kafkade-core's `coverWhenInactive`.
struct RookCoverView: View {
    var body: some View {
        ZStack {
            RookColor.canvas.ignoresSafeArea()
            VStack(spacing: 16) {
                Image(systemName: "lock.fill").font(.largeTitle)
                Text("rook").font(.title.bold())
                Text("Your data is yours.").foregroundStyle(RookColor.secondary)
            }
        }
    }
}

private struct RookIssueHost: ViewModifier {
    @EnvironmentObject private var model: RookModel
    let active: Bool
    func body(content: Content) -> some View {
        content.alert(item: Binding(
            get: { active && !model.privacyCover ? model.issue : nil },
            set: { if active { model.issue = $0 } }
        )) { issue in
            Alert(title: Text(issue.title), message: Text(issue.message), dismissButton: .default(Text("OK")))
        }
    }
}
