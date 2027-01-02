import SwiftUI
import UserNotifications
import RookKit

@main
struct RookApp: App {
    @StateObject private var model = RookModel()
    @Environment(\.scenePhase) private var phase

    init() {
        // Unencrypted export copies left by a crash or termination (spec 011, FR-005).
        ExportFiles.sweep()
        // Before launch finishes, so a tapped backup reminder reaches rook (spec 015, research R5).
        UNUserNotificationCenter.current().delegate = NotificationRouter.shared
        #if DEBUG
        // UI tests may skip UIKit animations so waits for idle stay short (#122).
        let environment = ProcessInfo.processInfo.environment
        if environment["ROOK_TEST_ID"] != nil, environment["ROOK_TEST_ANIMATIONS"] == "off" {
            UIView.setAnimationsEnabled(false)
        }
        #endif
    }

    var body: some Scene {
        WindowGroup {
            RookRoot().environmentObject(model).tint(RookColor.accent)
                .preferredColorScheme(testAppearance)
                .onChange(of: phase) { _, phase in model.sceneChanged(phase) }
        }
    }

    private var testAppearance: ColorScheme? {
        #if DEBUG
        if ProcessInfo.processInfo.environment["ROOK_TEST_ID"] != nil {
            switch ProcessInfo.processInfo.environment["ROOK_TEST_APPEARANCE"] {
            case "dark": return .dark
            case "light": return .light
            default: return nil
            }
        }
        #endif
        return nil
    }
}

struct RookRoot: View {
    @EnvironmentObject private var model: RookModel
    @State private var savedRoutine: String?

    var body: some View {
        Group {
            if model.snapshot != nil {
                TabView(selection: $model.tab) {
                    NavigationStack { RoutinesView() }
                        .tabItem { Label("Routines", systemImage: "square.stack") }
                        .tag(RookTab.routines)
                    NavigationStack { HistoryView() }
                        .tabItem { Label("History", systemImage: "clock.arrow.circlepath") }
                        .tag(RookTab.history)
                    NavigationStack { ProgressViewPage() }
                        .tabItem { Label("Progress", systemImage: "chart.xyaxis.line") }
                        .tag(RookTab.progress)
                    NavigationStack(path: $model.settingsPath) { SettingsView() }
                        .tabItem { Label("Settings", systemImage: "slider.horizontal.3") }
                        .tag(RookTab.settings)
                }
                #if DEBUG
                .overlay(alignment: .topLeading) {
                    if TestSaves.reports { TestSavesMarker() }
                }
                #endif
            } else if let error = model.startupError {
                ContentUnavailableView {
                    Label("rook couldn't open", systemImage: "lock.trianglebadge.exclamationmark")
                } description: {
                    Text(error)
                } actions: {
                    Button("Try again") { Task { await model.open() } }.rookPrimary()
                    Button("Restore a backup") { model.showsImport = true }
                        .buttonStyle(.bordered)
                }
            } else {
                ProgressView("Opening your encrypted journal")
            }
        }
        .background(RookColor.canvas)
        // One cover above the whole scene, every sheet and alert included (spec 013, FR-007).
        .coverScenesWhenInactive { RookCoverView() }
        #if DEBUG
        .overlay(alignment: .top) {
            if let boundary = model.testBoundary {
                Text(boundary).accessibilityIdentifier("recovery-test-boundary")
            }
        }
        #endif
        .task { await model.open() }
        .fullScreenCover(isPresented: $model.showsWorkout, onDismiss: { model.workoutClosed() }) {
            NavigationStack { ActiveWorkoutView() }.rookIssueHost()
        }
        .sheet(item: $model.routineOffer, onDismiss: {
            if let name = savedRoutine { model.routineSaved(name) }
            savedRoutine = nil
            Task { await model.considerBackupNudge() }
        }) { choice in
            SaveRoutineSheet(choice: choice) { savedRoutine = $0 }
        }
        .fileImporter(isPresented: $model.showsImport, allowedContentTypes: [.data]) { result in
            switch result {
            case .success(let url):
                model.restoreURL = url
                model.showsRestore = true
            case .failure(let error):
                model.report(error)
            }
        }
        .sheet(isPresented: $model.showsRestore) {
            if let url = model.restoreURL {
                NavigationStack { RestoreBackupView(url: url) }.rookIssueHost()
            }
        }
        .rookIssueHost(active: !model.showsWorkout && !model.showsRestore && !model.hasRoutineEditor
                       && model.routineOffer == nil && model.issueLayers == 0)
        // The one-time nudge (spec 015, FR-015, research R10).
        .alert("Keep your training safe", isPresented: $model.showsBackupNudge) {
            Button("Back up now") { model.openBackup() }
                .accessibilityIdentifier("backup-nudge-now")
            Button("Remind me monthly") { Task { await model.setBackupReminders(.monthly) } }
                .accessibilityIdentifier("backup-nudge-monthly")
            Button("Not now", role: .cancel) {}
                .accessibilityIdentifier("backup-nudge-later")
        } message: {
            Text("Your workouts are stored only on this phone. An encrypted backup lets you get them back if you lose it.")
        }
        .onChange(of: model.issue == nil) { _, clear in
            if clear { Task { await model.considerBackupNudge() } }
        }
        .onReceive(NotificationCenter.default.publisher(for: NotificationRouter.openBackup)) { _ in
            _ = NotificationRouter.shared.takePendingBackup()
            model.openBackup()
        }
        .onAppear {
            if NotificationRouter.shared.takePendingBackup() { model.openBackup() }
        }
    }
}

/// The root tabs, selectable so a reminder or the nudge can open Settings (spec 015).
enum RookTab: Hashable { case routines, history, progress, settings }

/// Screens Settings can open by itself (spec 015, research R5).
enum SettingsRoute: Hashable { case backup }

/// Receives notification taps and foreground deliveries (spec 015, research R5). A backup
/// reminder opens Create encrypted backup and shows as a banner in the foreground; a rest alert
/// keeps today's behaviour and isn't shown in the foreground.
final class NotificationRouter: NSObject, UNUserNotificationCenterDelegate, @unchecked Sendable {
    static let shared = NotificationRouter()
    static let openBackup = Notification.Name("RookOpenBackup")
    private let lock = NSLock()
    private var pendingBackup = false

    /// A tap that arrived before the app's views existed.
    func takePendingBackup() -> Bool {
        lock.withLock {
            defer { pendingBackup = false }
            return pendingBackup
        }
    }

    private static func isBackup(_ notification: UNNotification) -> Bool {
        notification.request.content.userInfo["rook"] as? String == BackupReminderText.kind
    }

    // The completion-handler forms, called before returning: with the async forms the system's
    // handler ran off the main thread and UIKit stopped the app when a reminder was tapped (#184).
    func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler(Self.isBackup(notification) ? [.banner, .list, .sound] : [])
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        if Self.isBackup(response.notification) {
            lock.withLock { pendingBackup = true }
            NotificationCenter.default.post(name: Self.openBackup, object: nil)
        }
        completionHandler()
    }
}
