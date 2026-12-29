import SwiftUI
import RookKit

private struct RoutineEditorChoice: Identifiable {
    let id = UUID()
    let routine: Routine?
}

struct RoutinesView: View {
    @EnvironmentObject private var model: RookModel
    @State private var editor: RoutineEditorChoice?
    @State private var delete: Routine?
    @State private var organizing = false
    @State private var naming: FolderNaming?
    @State private var collapsed = CollapsedFolders.load()

    private var routines: [Routine] { model.snapshot?.routines ?? [] }
    private var folders: [RoutineFolder] { model.snapshot?.folders ?? [] }

    var body: some View {
        List {
            if let active = model.snapshot?.active {
                Section {
                    Button {
                        model.showsWorkout = true
                    } label: {
                        HStack(spacing: 12) {
                            Image(systemName: "play.circle.fill").font(.title2)
                            VStack(alignment: .leading, spacing: 5) {
                                Text("Resume \(active.routineName)").font(.headline)
                                Text("\(active.completedSets) sets complete")
                                    .font(.subheadline).foregroundStyle(RookColor.secondary)
                            }
                            Spacer()
                            Image(systemName: "chevron.right")
                        }.padding(.vertical, 6)
                    }
                    .accessibilityIdentifier("resume-workout")
                }
                .listRowBackground(RookColor.surface)
            }
            if !routines.isEmpty {
                startEmpty
            }
            if routines.isEmpty {
                Section {
                    VStack(alignment: .leading, spacing: 18) {
                        Image(systemName: "square.stack").font(.largeTitle).foregroundStyle(RookColor.accent)
                        Text("Your next mark starts here.").font(.title2.bold())
                        Text("Create a routine, log your sets, and return to a record that's yours.")
                            .foregroundStyle(RookColor.secondary)
                        Button("Create a routine") { editor = RoutineEditorChoice(routine: nil) }
                            .rookPrimary().accessibilityIdentifier("create-first-routine")
                        Button("Add an example routine") { Task { await model.addExample() } }
                            .buttonStyle(.bordered).accessibilityIdentifier("add-example")
                        Text("Structure only. Choose your own exercises and weights before training.")
                            .font(.footnote).foregroundStyle(RookColor.secondary)
                    }.padding(.vertical, 14)
                }.listRowBackground(RookColor.surface)
                startEmpty
            } else if folders.isEmpty {
                Section("Your routines") {
                    ForEach(routines, id: \.id) { routine in card(routine) }
                }.listRowBackground(RookColor.surface)
            } else {
                ForEach(folders, id: \.id) { folder in
                    group(id: folder.id, name: folder.name, routines: routines.filter { $0.folderId == folder.id })
                }
                let unfiled = routines.filter { $0.folderId == nil }
                if !unfiled.isEmpty {
                    group(id: CollapsedFolders.noFolder, name: String(localized: "No folder"), routines: unfiled)
                }
            }
            Section {
                Text("Always learning. Always your record.")
                    .font(.footnote).foregroundStyle(RookColor.secondary)
            }.listRowBackground(Color.clear)
        }
        .rookList().navigationTitle("rook")
        .toolbar {
            if !routines.isEmpty || !folders.isEmpty {
                ToolbarItem(placement: .topBarLeading) {
                    Button("Organize") { organizing = true }.accessibilityIdentifier("organize-routines")
                }
            }
            ToolbarItem(placement: .primaryAction) {
                Button("New routine", systemImage: "plus") { editor = RoutineEditorChoice(routine: nil) }
                    .accessibilityIdentifier("new-routine")
            }
        }
        .disabled(model.busy)
        .sheet(item: $editor, onDismiss: { model.hasRoutineEditor = false }) { choice in
            NavigationStack { RoutineEditor(routine: choice.routine, unit: model.unit) }
                .rookPrivacyCover().rookIssueHost(active: model.issueLayers == 0)
                .onAppear { model.hasRoutineEditor = true }
        }
        .sheet(isPresented: $organizing) { OrganizeRoutinesSheet().rookPrivacyCover() }
        .sheet(item: $naming) { FolderNameSheet(naming: $0).rookPrivacyCover() }
        .onChange(of: model.snapshot?.folders.map(\.id)) { _, ids in
            if let ids { collapsed = CollapsedFolders.keep(collapsed, ids) }
        }
        .alert("Delete this routine?", isPresented: Binding(
            get: { delete != nil }, set: { if !$0 { delete = nil } }
        )) {
            Button("Cancel", role: .cancel) { delete = nil }
            Button("Delete routine", role: .destructive) {
                if let routine = delete { Task { _ = await model.perform(.deleteRoutine(routine.id)) } }
                delete = nil
            }
        } message: { Text("Completed workouts and your active session will remain unchanged.") }
    }

    /// A folder, or "No folder", as a collapsible group with its routine cards (spec 007, D1).
    private func group(id: String, name: String, routines: [Routine]) -> some View {
        let expanded = !collapsed.contains(id)
        return Section {
            if expanded {
                ForEach(routines, id: \.id) { routine in card(routine) }
                if routines.isEmpty {
                    Text("No routines yet. Use a routine's Move to folder, or Organize.")
                        .font(.subheadline).foregroundStyle(RookColor.secondary)
                }
            }
        } header: {
            FolderHeading(name: name, count: routines.count, expanded: expanded) {
                collapsed = CollapsedFolders.toggle(id, in: collapsed, keeping: folders.map(\.id))
            }
        }
        .listRowBackground(RookColor.surface)
    }

    private func card(_ routine: Routine) -> some View {
        RoutineCard(
            routine: routine,
            edit: { editor = RoutineEditorChoice(routine: routine) },
            delete: { delete = routine },
            newFolder: { naming = FolderNaming(kind: .create(moving: routine.id)) }
        )
    }

    /// Starts a workout with no routine; exercises are added while training.
    private var startEmpty: some View {
        Section {
            Button {
                Task { await model.startEmptyWorkout() }
            } label: {
                // An HStack rather than a Label: at the largest sizes the audit reported the
                // wrapped Label title as clipped though it showed in full (spec 007, T052).
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Image(systemName: "plus.circle").accessibilityHidden(true)
                    Text("Start empty workout").fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            }
            .disabled(model.snapshot?.active != nil)
            .accessibilityIdentifier("start-empty-workout")
        } footer: {
            Text("Add exercises as you go. You can save it as a routine when you finish.")
                .foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
    }
}

/// A routine's card: its summary, its menu, and Start workout in one tap (FR-018).
private struct RoutineCard: View {
    @EnvironmentObject private var model: RookModel
    let routine: Routine
    let edit: () -> Void
    let delete: () -> Void
    let newFolder: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 5) {
                    Text(routine.name).font(.title3.bold())
                    Text("\(routine.exercises.count) exercises · \(routine.exercises.reduce(0) { $0 + Int($1.sets) }) planned sets")
                        .font(.subheadline).foregroundStyle(RookColor.secondary)
                }
                Spacer(minLength: 8)
                Menu {
                    Button("Edit routine", systemImage: "pencil", action: edit)
                    Button("Duplicate", systemImage: "plus.square.on.square") {
                        Task { await model.duplicateRoutine(routine.id) }
                    }
                    MoveToFolderMenu(routine: routine, newFolder: newFolder)
                    Button("Delete routine", systemImage: "trash", role: .destructive, action: delete)
                } label: {
                    Image(systemName: "ellipsis").frame(minWidth: 44, minHeight: 44)
                }
                .accessibilityLabel("Actions for \(routine.name)")
            }
            Button {
                Task {
                    if await model.perform(.startWorkout(routine.id)) { model.showsWorkout = true }
                }
            } label: {
                Label("Start workout", systemImage: "play.fill").frame(maxWidth: .infinity)
            }
            .rookPrimary().accessibilityIdentifier("start-workout")
            .disabled(model.snapshot?.active != nil)
        }.padding(.vertical, 8)
    }
}

/// A folder's heading: its name and routine count, as a button that expands or collapses it.
private struct FolderHeading: View {
    let name: String
    let count: Int
    let expanded: Bool
    let toggle: () -> Void

    var body: some View {
        Button(action: toggle) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(name).font(.headline).foregroundStyle(Color.primary)
                    Text("^[\(count) routine](inflect: true)").font(.caption).foregroundStyle(RookColor.secondary)
                }
                Spacer(minLength: 8)
                Image(systemName: expanded ? "chevron.down" : "chevron.right").foregroundStyle(RookColor.accent)
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .textCase(nil)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("\(name), ^[\(count) routine](inflect: true)"))
        .accessibilityValue(expanded ? Text("Expanded") : Text("Collapsed"))
        .accessibilityAddTraits([.isHeader, .isButton])
        .accessibilityIdentifier("folder-heading")
    }
}

/// Which folder groups are collapsed: folder identifiers and a marker for "No folder", never
/// names, in `UserDefaults` (spec 007, research R11). Identifiers of deleted folders are dropped
/// on the next change.
enum CollapsedFolders {
    static let noFolder = "no-folder"

    private static var key: String {
        var key = "collapsedRoutineFolders"
        #if DEBUG
        // Each UI-test store gets its own, so a collapsed "No folder" never leaks between tests.
        if let test = ProcessInfo.processInfo.environment["ROOK_TEST_ID"] { key += "." + test }
        #endif
        return key
    }

    static func load() -> Set<String> {
        Set(UserDefaults.standard.stringArray(forKey: key) ?? [])
    }

    static func toggle(_ id: String, in collapsed: Set<String>, keeping folders: [String]) -> Set<String> {
        keep(collapsed.symmetricDifference([id]), folders)
    }

    /// Keeps only identifiers of folders that still exist, and the marker.
    static func keep(_ collapsed: Set<String>, _ folders: [String]) -> Set<String> {
        let kept = collapsed.filter { $0 == noFolder || folders.contains($0) }
        UserDefaults.standard.set(kept.sorted(), forKey: key)
        return kept
    }
}
