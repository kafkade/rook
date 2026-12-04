import SwiftUI
import RookKit

// Scaffold for the native macOS review and planning app (ADR 0013).
// Opening encrypted backups arrives with the backup viewer; nothing is stored.
@main
struct RookMacApp: App {
    var body: some Scene {
        WindowGroup("rook") {
            ContentUnavailableView(
                "Review your training on the Mac",
                systemImage: "lock.doc",
                description: Text("Your data is yours. Opening an encrypted rook backup for review is coming soon; it will stay on this Mac, in memory only. No account, no servers, no tracking.")
            )
            .frame(minWidth: 480, minHeight: 320)
        }
        .windowResizability(.contentMinSize)
    }
}
