import SwiftUI
import RookKit

/// Three route markers that fill at 1, 5, and 10 logged sessions, beside the count.
struct UsageMarkers: View {
    let sessions: UInt32
    @ScaledMetric(relativeTo: .footnote) private var size: CGFloat = 7

    var body: some View {
        HStack(spacing: 5) {
            HStack(spacing: 3) {
                ForEach([UInt32(1), 5, 10], id: \.self) { tier in
                    Circle().fill(sessions >= tier ? RookColor.accent : RookColor.track)
                        .frame(width: size, height: size)
                }
            }
            Text(sessions, format: .number).font(.footnote).monospacedDigit()
                .foregroundStyle(RookColor.secondary)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(sessions == 1 ? String(localized: "1 logged session") : String(localized: "\(sessions) logged sessions"))
    }
}

extension Exercise {
    var summary: String {
        var parts: [String] = []
        if measure != .weightReps { parts.append(measure.title) }
        if let equipment { parts.append(equipment.title) }
        if !primaryMuscles.isEmpty { parts.append(primaryMuscles.map(\.title).formatted(.list(type: .and))) }
        return parts.isEmpty ? String(localized: "No details") : parts.joined(separator: " · ")
    }
}

private struct ExerciseRow: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    let exercise: Exercise

    var body: some View {
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 6))
            : AnyLayout(HStackLayout(spacing: 12))
        layout {
            VStack(alignment: .leading, spacing: 2) {
                Text(exercise.name)
                Text(exercise.summary).font(.footnote).foregroundStyle(RookColor.secondary)
            }
            if !typeSize.isAccessibilitySize { Spacer(minLength: 8) }
            UsageMarkers(sessions: model.usage(of: exercise.id)?.sessions ?? 0)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct EditorTarget: Identifiable {
    let exercise: Exercise?
    var id: String { exercise?.id ?? "new" }
}

private struct MergeTarget: Identifiable {
    let candidates: [Exercise]
    var id: String { candidates.map(\.id).joined(separator: ",") }
}

/// Settings › Exercises: tidy your own exercises by selecting rows, then
/// archiving or merging them from the bottom toolbar.
struct ExercisesView: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var editMode: EditMode = .inactive
    @State private var selection: Set<String> = []
    @State private var query = ""
    @State private var editing: EditorTarget?
    @State private var merging: MergeTarget?

    private var catalog: [Exercise] { model.snapshot?.exercises ?? [] }

    private func matches(_ exercise: Exercise) -> Bool {
        let words = query.lowercased().split(whereSeparator: \.isWhitespace)
        let name = exercise.name.lowercased()
        return words.allSatisfy { name.contains($0) }
    }

    private var yours: [Exercise] { catalog.filter { !$0.bundled && !$0.archived && matches($0) } }
    private var archived: [Exercise] { catalog.filter { !$0.bundled && $0.archived && matches($0) } }
    private var selected: [Exercise] { yours.filter { selection.contains($0.id) } }

    var body: some View {
        List(selection: $selection) {
            Section {
                if yours.isEmpty {
                    Text(query.isEmpty
                         ? "Exercises you create or type into a routine appear here."
                         : "None of your exercises match.")
                        .foregroundStyle(RookColor.secondary)
                        .selectionDisabled()
                }
                ForEach(yours, id: \.id) { exercise in
                    Group {
                        if editMode.isEditing {
                            ExerciseRow(exercise: exercise)
                        } else {
                            Button { editing = EditorTarget(exercise: exercise) } label: { ExerciseRow(exercise: exercise) }
                                .foregroundStyle(.primary)
                        }
                    }
                    .tag(exercise.id)
                    .accessibilityIdentifier("exercise-row-\(exercise.name)")
                }
            } header: {
                Text(editMode.isEditing && !selection.isEmpty ? "Yours · \(selection.count) selected" : "Yours")
            }
            .listRowBackground(RookColor.surface)
            if !archived.isEmpty {
                Section {
                    ForEach(archived, id: \.id) { exercise in
                        let layout = typeSize.isAccessibilitySize
                            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 6))
                            : AnyLayout(HStackLayout(spacing: 12))
                        layout {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(exercise.name).foregroundStyle(RookColor.secondary)
                                Text(archivedDetail(exercise)).font(.footnote).foregroundStyle(RookColor.secondary)
                            }
                            if !typeSize.isAccessibilitySize { Spacer(minLength: 8) }
                            Button("Restore") { Task { await model.perform(.setExerciseArchived(exercise.id, false)) } }
                                .buttonStyle(.borderless)
                                .accessibilityLabel("Restore \(exercise.name)")
                        }
                        .selectionDisabled()
                    }
                } header: {
                    Text("Archived")
                } footer: {
                    Text("Archived exercises stay in your history and routines. They're hidden when you choose an exercise.")
                }
                .listRowBackground(RookColor.surface)
            }
            Section("Library") {
                NavigationLink { LibraryBrowser() } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(catalog.filter(\.bundled).count) starter exercises")
                        Text("Read-only. Merge your own exercises into them.")
                            .font(.footnote).foregroundStyle(RookColor.secondary)
                    }
                }
                .selectionDisabled()
            }
            .listRowBackground(RookColor.surface)
        }
        .rookList()
        .searchable(
            text: $query, placement: .navigationBarDrawer(displayMode: .always),
            prompt: "Search your exercises"
        )
        .navigationTitle("Exercises").navigationBarTitleDisplayMode(.inline)
        .environment(\.editMode, $editMode)
        .toolbar(editMode.isEditing ? .hidden : .visible, for: .tabBar)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button(editMode.isEditing ? "Done" : "Edit") {
                    withAnimation {
                        editMode = editMode.isEditing ? .inactive : .active
                        selection.removeAll()
                    }
                }
                .disabled(yours.isEmpty && !editMode.isEditing)
                .accessibilityIdentifier("edit-exercises")
            }
            if !editMode.isEditing {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("New exercise", systemImage: "plus") { editing = EditorTarget(exercise: nil) }
                        .accessibilityIdentifier("new-exercise")
                }
            }
            if editMode.isEditing {
                ToolbarItemGroup(placement: .bottomBar) {
                    Button("Archive") { Task { await archiveSelection() } }
                        .disabled(selection.isEmpty)
                        .accessibilityIdentifier("archive-selected")
                    Spacer()
                    Button(selection.count > 1 ? "Merge \(selection.count)…" : "Merge…") {
                        merging = MergeTarget(candidates: selected)
                    }
                    .disabled(selection.isEmpty)
                    .accessibilityIdentifier("merge-selected")
                }
            }
        }
        .disabled(model.busy)
        .sheet(item: $editing) { target in ExerciseEditor(exercise: target.exercise).rookPrivacyCover() }
        .sheet(item: $merging) { target in
            MergeSheet(candidates: target.candidates) {
                selection.removeAll()
                editMode = .inactive
            }
            .rookPrivacyCover()
        }
        .onChange(of: yours.map(\.id)) { _, ids in selection.formIntersection(ids) }
    }

    private func archivedDetail(_ exercise: Exercise) -> String {
        let sessions = model.usage(of: exercise.id)?.sessions ?? 0
        return sessions == 1
            ? String(localized: "Kept in history · 1 session")
            : String(localized: "Kept in history · \(sessions) sessions")
    }

    private func archiveSelection() async {
        for id in selection where await !model.perform(.setExerciseArchived(id, true)) { return }
        selection.removeAll()
        editMode = .inactive
    }
}

/// Read-only browse of the bundled starter library.
private struct LibraryBrowser: View {
    @EnvironmentObject private var model: RookModel
    @State private var query = ""

    var body: some View {
        let library = (model.snapshot?.exercises ?? []).filter(\.bundled)
        let results = Result { try searchExercises(exercises: library, query: query, muscle: nil, equipment: nil) }
        List {
            Section {
                switch results {
                case .success(let exercises):
                    ForEach(exercises, id: \.id) { exercise in
                        VStack(alignment: .leading, spacing: 2) {
                            Text(exercise.name)
                            Text(exercise.summary).font(.footnote).foregroundStyle(RookColor.secondary)
                        }
                        .accessibilityElement(children: .combine)
                    }
                case .failure(let error):
                    Text(error.localizedDescription).foregroundStyle(RookColor.secondary)
                }
            } footer: {
                Text("Library exercises can't be renamed or archived. To fold one of your exercises into one of these, select it in Exercises and choose Merge.")
            }
            .listRowBackground(RookColor.surface)
        }
        .rookList()
        .searchable(text: $query, prompt: "Search names and aliases")
        .navigationTitle("Library").navigationBarTitleDisplayMode(.inline)
    }
}

/// Picks or edits a set of muscles; muscles already used by the other role are unavailable.
private struct MuscleSelection: View {
    let title: String
    @Binding var selection: Set<Muscle>
    let unavailable: Set<Muscle>

    var body: some View {
        List {
            Section {
                ForEach(Muscle.all, id: \.self) { muscle in
                    Button {
                        if selection.contains(muscle) { selection.remove(muscle) } else { selection.insert(muscle) }
                    } label: {
                        HStack {
                            Text(muscle.title)
                            Spacer()
                            if selection.contains(muscle) {
                                Image(systemName: "checkmark").foregroundStyle(RookColor.accent)
                            }
                        }
                    }
                    .foregroundStyle(unavailable.contains(muscle) ? RookColor.secondary : Color.primary)
                    .disabled(unavailable.contains(muscle))
                    .accessibilityAddTraits(selection.contains(muscle) ? .isSelected : [])
                }
            } footer: {
                Text("A muscle can be primary or secondary, not both.")
            }
            .listRowBackground(RookColor.surface)
        }
        .rookList().navigationTitle(title).navigationBarTitleDisplayMode(.inline)
    }
}

/// Creates or edits one of your exercises. Library exercises are not editable.
struct ExerciseEditor: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let exercise: Exercise?
    var onCreated: (String) -> Void = { _ in }
    @State private var name: String
    @State private var equipment: Equipment?
    @State private var measure: MeasureType
    @State private var primary: Set<Muscle>
    @State private var secondary: Set<Muscle>
    @State private var merging = false
    @State private var error: String?

    init(exercise: Exercise?, initialName: String = "", onCreated: @escaping (String) -> Void = { _ in }) {
        self.exercise = exercise
        self.onCreated = onCreated
        _name = State(initialValue: exercise?.name ?? initialName)
        _equipment = State(initialValue: exercise?.equipment)
        _measure = State(initialValue: exercise?.measure ?? .weightReps)
        _primary = State(initialValue: Set(exercise?.primaryMuscles ?? []))
        _secondary = State(initialValue: Set(exercise?.secondaryMuscles ?? []))
    }

    private var current: Exercise? {
        guard let exercise else { return nil }
        return model.snapshot?.exercises.first { $0.id == exercise.id } ?? exercise
    }

    private func list(_ muscles: Set<Muscle>) -> String {
        muscles.isEmpty ? String(localized: "None") : Muscle.all.filter(muscles.contains).map(\.title).formatted(.list(type: .and))
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Exercise name", text: $name)
                        .textInputAutocapitalization(.sentences)
                        .accessibilityIdentifier("exercise-editor-name")
                    Picker("Measure", selection: $measure) {
                        ForEach(MeasureType.all, id: \.self) { Text($0.title).tag($0) }
                    }
                    .accessibilityIdentifier("exercise-measure")
                    Picker("Equipment", selection: $equipment) {
                        Text("None").tag(Equipment?.none)
                        ForEach(Equipment.all, id: \.self) { Text($0.title).tag(Equipment?.some($0)) }
                    }
                    NavigationLink {
                        MuscleSelection(title: String(localized: "Primary muscles"), selection: $primary, unavailable: secondary)
                    } label: {
                        LabeledContent("Primary muscles", value: list(primary))
                    }
                    NavigationLink {
                        MuscleSelection(title: String(localized: "Secondary muscles"), selection: $secondary, unavailable: primary)
                    } label: {
                        LabeledContent("Secondary muscles", value: list(secondary))
                    }
                } footer: {
                    Text(measureFooter)
                }
                .listRowBackground(RookColor.surface)
                if let current {
                    Section {
                        let usage = model.usage(of: current.id)
                        LabeledContent("Logged sessions") {
                            UsageMarkers(sessions: usage?.sessions ?? 0)
                        }
                        LabeledContent("Routines", value: "\(usage?.routines ?? 0)")
                        if current.archived {
                            Button("Restore") { Task { await setArchived(false) } }
                        } else {
                            Button("Merge into…") { merging = true }
                                .accessibilityIdentifier("merge-into")
                            Button("Archive") { Task { await setArchived(true) } }
                                .accessibilityIdentifier("archive-exercise")
                        }
                    } footer: {
                        Text(current.archived
                             ? "Archived exercises stay in your history and routines but aren't offered when choosing."
                             : "Archiving hides this exercise when choosing. Merging moves its history to another exercise.")
                    }
                    .listRowBackground(RookColor.surface)
                }
            }
            .rookList()
            .navigationTitle(exercise == nil ? "New exercise" : "Edit exercise").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(model.busy) }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }
                        .disabled(model.busy || name.trimmingCharacters(in: .whitespaces).isEmpty)
                        .accessibilityIdentifier("save-exercise")
                }
            }
            .interactiveDismissDisabled(model.busy)
            .alert("Exercise not saved", isPresented: Binding(
                get: { error != nil }, set: { if !$0 { error = nil } }
            )) { Button("OK") { error = nil } } message: { Text(error ?? "") }
            .sheet(isPresented: $merging) {
                if let current { MergeSheet(candidates: [current]) { dismiss() }.rookPrivacyCover() }
            }
        }
        .rookIssueLayer()
    }

    private var measureFooter: String {
        let base = String(localized: "Renaming keeps your history attached; logged sets keep the name you used at the time.")
        guard let exercise, measure != exercise.measure else { return base }
        return String(localized: "Changing the measure resets this exercise's routine targets. Logged sets keep the measure they were recorded with.") + " " + base
    }

    private var input: ExerciseInput {
        ExerciseInput(
            name: name, measure: measure, equipment: equipment,
            primaryMuscles: Muscle.all.filter(primary.contains),
            secondaryMuscles: Muscle.all.filter(secondary.contains)
        )
    }

    private func save() async {
        if let exercise {
            if await model.perform(.updateExercise(exercise.id, input)) { dismiss() }
        } else if let id = await model.createExercise(input) {
            onCreated(id)
            dismiss()
        }
    }

    private func setArchived(_ archived: Bool) async {
        guard let exercise else { return }
        if await model.perform(.setExerciseArchived(exercise.id, archived)) { dismiss() }
    }
}

/// Chooses which exercise to keep, previews what moves, recommends a backup,
/// and merges only the previewed data.
struct MergeSheet: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let candidates: [Exercise]
    var onMerged: () -> Void = {}
    @State private var target: Exercise?
    @State private var choosingOther = false
    @State private var previewed: PreviewedMerge?
    @State private var previewError: String?
    @State private var confirming = false

    private var sources: [Exercise] { candidates.filter { $0.id != target?.id } }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    if candidates.count > 1 {
                        ForEach(candidates, id: \.id) { exercise in
                            Button { target = exercise } label: {
                                HStack(spacing: 12) {
                                    ExerciseRow(exercise: exercise)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                    Image(systemName: "checkmark").foregroundStyle(RookColor.accent)
                                        .opacity(target?.id == exercise.id ? 1 : 0)
                                        .accessibilityHidden(true)
                                }
                            }
                            .foregroundStyle(.primary)
                            .accessibilityAddTraits(target?.id == exercise.id ? .isSelected : [])
                            .accessibilityIdentifier("merge-keep-\(exercise.name)")
                        }
                    }
                    Button {
                        choosingOther = true
                    } label: {
                        if let target, !candidates.contains(where: { $0.id == target.id }) {
                            LabeledContent("Keep", value: target.name)
                        } else {
                            Text(candidates.count > 1 ? "Another exercise or the library…" : "Choose the exercise to keep…")
                        }
                    }
                    .accessibilityIdentifier("choose-merge-target")
                } header: {
                    Text("Keep")
                } footer: {
                    Text("The other exercises merge into the one you keep and are removed.")
                }
                .listRowBackground(RookColor.surface)

                if let previewed = currentPreview {
                    let usage = previewed.preview.sources
                    Section {
                        LabeledContent("Merging", value: previewed.preview.sourceNames.formatted(.list(type: .and)))
                        LabeledContent("Into", value: previewed.preview.targetName)
                        LabeledContent("Logged sessions", value: "\(usage.sessions)")
                        LabeledContent("Completed sets", value: "\(usage.completedSets)")
                        LabeledContent("Routines", value: "\(usage.routines)")
                        if usage.inActiveWorkout {
                            Text("Includes your workout in progress.")
                        }
                    } header: {
                        Text("What moves")
                    } footer: {
                        Text("Logged sets keep the names you used at the time. Restoring a backup is the only undo.")
                    }
                    .listRowBackground(RookColor.surface)
                    .accessibilityIdentifier("merge-preview")
                } else if let previewError {
                    Section { Text(previewError).foregroundStyle(RookColor.secondary) }
                        .listRowBackground(RookColor.surface)
                }

                Section {
                    NavigationLink("Create a backup first") { ExportBackupView() }
                        .accessibilityIdentifier("merge-backup")
                } footer: {
                    Text("Recommended. A backup made now is how you would undo this merge.")
                }
                .listRowBackground(RookColor.surface)

                Section {
                    Button("Merge", role: .destructive) { confirming = true }
                        .disabled(currentPreview == nil || model.busy)
                        .accessibilityIdentifier("confirm-merge")
                }
                .listRowBackground(RookColor.surface)
            }
            .rookList()
            .navigationTitle("Merge exercises").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(model.busy) }
            }
            .interactiveDismissDisabled(model.busy)
            .confirmationDialog(
                "Merge these exercises?",
                isPresented: Binding(get: { confirming && !model.privacyCover }, set: { confirming = $0 }),
                titleVisibility: .visible, presenting: currentPreview
            ) { previewed in
                Button("Merge", role: .destructive) {
                    Task {
                        if await model.merge(previewed) {
                            onMerged()
                            dismiss()
                        } else {
                            await loadPreview()
                        }
                    }
                }
            } message: { _ in
                Text("The merged exercises are removed and their history moves to the one you keep. Only a backup can undo this.")
            }
            .sheet(isPresented: $choosingOther) {
                ExercisePicker(excluding: Set(candidates.map(\.id)), allowsManagement: false) { chosen in
                    target = chosen
                }
                .rookPrivacyCover()
            }
            .task(id: target?.id) { await loadPreview() }
        }
        .rookIssueLayer()
    }

    /// A preview counts only for the sources and target currently chosen.
    private var currentPreview: PreviewedMerge? {
        guard let previewed, previewed.preview.targetId == target?.id,
              previewed.preview.sourceIds == sources.map(\.id) else { return nil }
        return previewed
    }

    private func loadPreview() async {
        previewed = nil
        previewError = nil
        guard let target, !sources.isEmpty else { return }
        let sourceIDs = sources.map(\.id)
        do {
            let result = try await model.mergePreview(sources: sourceIDs, target: target.id)
            guard !Task.isCancelled, self.target?.id == target.id, sources.map(\.id) == sourceIDs else { return }
            previewed = result
        } catch {
            guard !Task.isCancelled else { return }
            previewError = error.localizedDescription
        }
    }
}
