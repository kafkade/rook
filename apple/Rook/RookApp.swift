import SwiftUI
import RookKit

@main
struct RookApp: App {
    @StateObject private var model = RookModel()
    @Environment(\.scenePhase) private var phase

    init() {
        // Unencrypted export copies left by a crash or termination (spec 011, FR-005).
        ExportFiles.sweep()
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
                TabView {
                    NavigationStack { RoutinesView() }
                        .tabItem { Label("Routines", systemImage: "square.stack") }
                    NavigationStack { HistoryView() }
                        .tabItem { Label("History", systemImage: "clock.arrow.circlepath") }
                    NavigationStack { ProgressViewPage() }
                        .tabItem { Label("Progress", systemImage: "chart.xyaxis.line") }
                    NavigationStack { SettingsView() }
                        .tabItem { Label("Settings", systemImage: "slider.horizontal.3") }
                }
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
    }
}
