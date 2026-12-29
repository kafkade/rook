import SwiftUI
import RookKit

/// One row of the Organize sheet: a folder heading, the "No folder" heading, or a routine. Every
/// row is in one flat list so a routine can be dragged between folders (spec 007, research R8).
enum OrganizeRow: Hashable, Identifiable {
    case folder(RoutineFolder)
    case noFolder
    case routine(Routine)

    var id: String {
        switch self {
        case .folder(let folder): "folder-\(folder.id)"
        case .noFolder: "no-folder"
        case .routine(let routine): "routine-\(routine.id)"
        }
    }

    /// The stored arrangement as rows: each folder's heading and routines, then "No folder" and
    /// the rest. Without folders there are no headings.
    static func rows(_ snapshot: Snapshot) -> [OrganizeRow] {
        guard !snapshot.folders.isEmpty else { return snapshot.routines.map(OrganizeRow.routine) }
        var rows: [OrganizeRow] = []
        for folder in snapshot.folders {
            rows.append(.folder(folder))
            rows += snapshot.routines.filter { $0.folderId == folder.id }.map(OrganizeRow.routine)
        }
        rows.append(.noFolder)
        rows += snapshot.routines.filter { $0.folderId == nil }.map(OrganizeRow.routine)
        return rows
    }

    /// The one command a drag from `source` to `destination` (SwiftUI `onMove` offsets) asks for,
    /// or nil when it changes nothing. Only maps positions; Rust applies every rule.
    /// - A routine joins the folder whose heading is nearest above where it lands, or the first
    ///   folder when it lands above every heading.
    /// - A folder heading moves the folder with its routines. "No folder" doesn't move.
    static func command(rows: [OrganizeRow], from source: IndexSet, to destination: Int) -> OrganizeCommand? {
        guard source.count == 1, let from = source.first, rows.indices.contains(from) else { return nil }
        var moved = rows
        moved.move(fromOffsets: source, toOffset: destination)
        let landed = from < destination ? destination - 1 : destination
        switch rows[from] {
        case .noFolder:
            return nil
        case .folder(let folder):
            let index = folderCount(moved[..<landed])
            return index == folderCount(rows[..<from]) ? nil : .moveFolder(folder.id, index: UInt32(index))
        case .routine(let routine):
            let (folder, index) = place(in: moved, at: landed)
            let (current, currentIndex) = place(in: rows, at: from)
            if folder == current && index == currentIndex { return nil }
            return .moveRoutine(routine.id, folder: folder, index: UInt32(index))
        }
    }

    private static func folderCount(_ rows: ArraySlice<OrganizeRow>) -> Int {
        rows.filter { if case .folder = $0 { true } else { false } }.count
    }

    /// The folder (nil: none) and index of the routine row at `position`.
    private static func place(in rows: [OrganizeRow], at position: Int) -> (String?, Int) {
        var index = 0
        for row in rows[..<position].reversed() {
            switch row {
            case .routine: index += 1
            case .folder(let folder): return (folder.id, index)
            case .noFolder: return (nil, index)
            }
        }
        // Above every heading: the top of the first folder, if there is one.
        for case .folder(let folder) in rows { return (folder.id, 0) }
        return (nil, index)
    }
}

/// What a drag in Organize asks Rust to do.
enum OrganizeCommand: Equatable {
    case moveRoutine(String, folder: String?, index: UInt32)
    case moveFolder(String, index: UInt32)
}

/// A folder to name: a new one, optionally moving a routine into it, or one to rename.
struct FolderNaming: Identifiable {
    enum Kind {
        case create(moving: String?)
        case rename(RoutineFolder)
    }
    let id = UUID()
    let kind: Kind
}

/// Arranges routines and folders, by dragging or by each row's ••• menu (spec 007, D2).
struct OrganizeRoutinesSheet: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    @State private var shown: [OrganizeRow] = []
    @State private var naming: FolderNaming?
    @State private var deleting: RoutineFolder?

    private var stored: [OrganizeRow] { model.snapshot.map(OrganizeRow.rows) ?? [] }

    var body: some View {
        NavigationStack {
            List {
                // Every row is movable, headings and "No folder" included: SwiftUI refuses a drop
                // just above a row that can't move, which would block empty folders (research R8).
                ForEach(shown) { row in
                    OrganizeRowView(row: row, rows: stored, naming: $naming, deleting: $deleting)
                }
                .onMove(perform: move)
            }
            .environment(\.editMode, .constant(.active))
            .rookList()
            .navigationTitle("Organize")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button("New folder") { naming = FolderNaming(kind: .create(moving: nil)) }
                        .accessibilityIdentifier("new-folder")
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }.accessibilityIdentifier("organize-done")
                }
            }
            .onAppear { shown = stored }
            .onChange(of: stored) { _, rows in shown = rows }
            .sheet(item: $naming) { FolderNameSheet(naming: $0).rookPrivacyCover() }
            .folderDeletion($deleting)
        }
        .rookIssueLayer()
    }

    private func move(_ source: IndexSet, _ destination: Int) {
        let rows = stored
        guard let command = OrganizeRow.command(rows: rows, from: source, to: destination) else {
            shown = rows
            return
        }
        shown.move(fromOffsets: source, toOffset: destination)
        Task {
            switch command {
            case .moveRoutine(let id, let folder, let index): await model.moveRoutine(id, to: folder, index: index)
            case .moveFolder(let id, let index): await model.moveRoutineFolder(id, to: index)
            }
            // The stored arrangement wins, also after a refused move.
            shown = stored
        }
    }
}

/// A heading or routine row in Organize, with its ••• menu and the same moves as VoiceOver actions.
private struct OrganizeRowView: View {
    @EnvironmentObject private var model: RookModel
    let row: OrganizeRow
    let rows: [OrganizeRow]
    @Binding var naming: FolderNaming?
    @Binding var deleting: RoutineFolder?

    var body: some View {
        switch row {
        case .folder(let folder): folderRow(folder)
        case .noFolder: noFolderRow
        case .routine(let routine): routineRow(routine)
        }
    }

    private func folderRow(_ folder: RoutineFolder) -> some View {
        let folders = model.snapshot?.folders ?? []
        let position = folders.firstIndex(of: folder) ?? 0
        let up = position > 0 ? UInt32(position - 1) : nil
        let down = position + 1 < folders.count ? UInt32(position + 1) : nil
        return HStack {
            Text(folder.name).font(.headline)
            Spacer(minLength: 8)
            Menu {
                Button("Rename", systemImage: "pencil") { naming = FolderNaming(kind: .rename(folder)) }
                moveButtons(up: up, down: down) { index in await model.moveRoutineFolder(folder.id, to: index) }
                Button("Delete folder", systemImage: "trash", role: .destructive) { deleting = folder }
            } label: {
                Image(systemName: "ellipsis").frame(minWidth: 44, minHeight: 44)
            }
            .accessibilityLabel("Arrange folder \(folder.name)")
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
        .moveActions(up: up, down: down) { index in await model.moveRoutineFolder(folder.id, to: index) }
        .listRowBackground(RookColor.canvas)
    }

    private var noFolderRow: some View {
        Text("No folder").font(.headline)
            .accessibilityAddTraits(.isHeader)
            .listRowBackground(RookColor.canvas)
    }

    private func routineRow(_ routine: Routine) -> some View {
        let siblings = rows.compactMap { row -> Routine? in
            if case .routine(let other) = row, other.folderId == routine.folderId { other } else { nil }
        }
        let position = siblings.firstIndex(of: routine) ?? 0
        let up = position > 0 ? UInt32(position - 1) : nil
        let down = position + 1 < siblings.count ? UInt32(position + 1) : nil
        let move: (UInt32) async -> Void = { index in await model.moveRoutine(routine.id, to: routine.folderId, index: index) }
        return HStack {
            Text(routine.name)
            Spacer(minLength: 8)
            Menu {
                moveButtons(up: up, down: down, move: move)
                MoveToFolderMenu(routine: routine) { naming = FolderNaming(kind: .create(moving: routine.id)) }
            } label: {
                Image(systemName: "ellipsis").frame(minWidth: 44, minHeight: 44)
            }
            .accessibilityLabel("Arrange \(routine.name)")
        }
        .accessibilityElement(children: .combine)
        .moveActions(up: up, down: down, move: move)
        .listRowBackground(RookColor.surface)
    }

    @ViewBuilder
    private func moveButtons(up: UInt32?, down: UInt32?, move: @escaping (UInt32) async -> Void) -> some View {
        Button("Move up", systemImage: "arrow.up") { if let up { Task { await move(up) } } }
            .disabled(up == nil)
        Button("Move down", systemImage: "arrow.down") { if let down { Task { await move(down) } } }
            .disabled(down == nil)
    }
}

private extension View {
    /// The ••• menu's moves as VoiceOver actions, offered only where they apply.
    func moveActions(up: UInt32?, down: UInt32?, move: @escaping (UInt32) async -> Void) -> some View {
        accessibilityActions {
            if let up { Button("Move up") { Task { await move(up) } } }
            if let down { Button("Move down") { Task { await move(down) } } }
        }
    }
}

/// Move to folder, for a routine's menu: every folder, the current one checked, then No folder
/// and New folder…, which creates a folder with the routine in it.
struct MoveToFolderMenu: View {
    @EnvironmentObject private var model: RookModel
    let routine: Routine
    let newFolder: () -> Void

    var body: some View {
        Menu("Move to folder", systemImage: "folder") {
            ForEach(model.snapshot?.folders ?? [], id: \.id) { folder in
                Button {
                    Task { await model.moveRoutine(routine.id, to: folder.id, index: nil) }
                } label: {
                    if routine.folderId == folder.id { Label(folder.name, systemImage: "checkmark") } else { Text(folder.name) }
                }
                .disabled(routine.folderId == folder.id)
            }
            if model.snapshot?.folders.isEmpty == false {
                Button {
                    Task { await model.moveRoutine(routine.id, to: nil, index: nil) }
                } label: {
                    if routine.folderId == nil { Label("No folder", systemImage: "checkmark") } else { Text("No folder") }
                }
                .disabled(routine.folderId == nil)
            }
            Divider()
            Button("New folder…", systemImage: "folder.badge.plus", action: newFolder)
        }
    }
}

extension View {
    /// Asks before deleting a folder: with routines, keep them in No folder, delete them too, or
    /// cancel; an empty folder only deletes or cancels (spec 007, D3, FR-006).
    func folderDeletion(_ folder: Binding<RoutineFolder?>) -> some View {
        modifier(FolderDeletion(folder: folder))
    }
}

private struct FolderDeletion: ViewModifier {
    @EnvironmentObject private var model: RookModel
    @Binding var folder: RoutineFolder?

    private func count(_ folder: RoutineFolder) -> Int {
        model.snapshot?.routines.filter { $0.folderId == folder.id }.count ?? 0
    }

    func body(content: Content) -> some View {
        content.alert(
            Text("Delete “\(folder?.name ?? "")”?"),
            isPresented: Binding(get: { folder != nil }, set: { if !$0 { folder = nil } }),
            presenting: folder
        ) { folder in
            let routines = count(folder)
            if routines > 0 {
                Button("Keep routines") { Task { await model.deleteRoutineFolder(folder, deletingRoutines: false) } }
                Button("Delete ^[\(routines) routine](inflect: true)", role: .destructive) {
                    Task { await model.deleteRoutineFolder(folder, deletingRoutines: true) }
                }
            } else {
                Button("Delete folder", role: .destructive) {
                    Task { await model.deleteRoutineFolder(folder, deletingRoutines: false) }
                }
            }
            Button("Cancel", role: .cancel) {}
        } message: { folder in
            let routines = count(folder)
            if routines > 0 {
                Text("It has ^[\(routines) routine](inflect: true). Keep them in No folder, or delete them too. Completed workouts are kept either way.")
            } else {
                Text("It has no routines.")
            }
        }
    }
}

/// Names a new folder or renames one. A refused name shows why and keeps the text (FR-005), so
/// this is a sheet rather than an alert, which would close on Save.
struct FolderNameSheet: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let naming: FolderNaming
    @State private var name: String
    @State private var error: String?
    @State private var saving = false
    @FocusState private var focused: Bool

    init(naming: FolderNaming) {
        self.naming = naming
        if case .rename(let folder) = naming.kind {
            _name = State(initialValue: folder.name)
        } else {
            _name = State(initialValue: "")
        }
    }

    private var title: LocalizedStringKey {
        if case .rename = naming.kind { "Rename folder" } else { "New folder" }
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Folder name", text: $name)
                        .focused($focused).submitLabel(.done)
                        .onSubmit { Task { await save() } }
                        .accessibilityIdentifier("folder-name")
                } footer: {
                    if let error {
                        Text(error).foregroundStyle(.red).accessibilityIdentifier("folder-name-error")
                    }
                }
                .listRowBackground(RookColor.surface)
            }
            .rookList()
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }
                        .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty || saving)
                        .accessibilityIdentifier("save-folder")
                }
            }
            .disabled(saving)
            .interactiveDismissDisabled(saving)
            .onAppear { focused = true }
        }
        .rookIssueLayer()
    }

    private func save() async {
        guard !saving else { return }
        saving = true
        switch naming.kind {
        case .create(let routine): error = await model.createRoutineFolder(name, moving: routine)
        case .rename(let folder): error = await model.renameRoutineFolder(folder.id, to: name)
        }
        saving = false
        if error == nil { dismiss() }
    }
}
