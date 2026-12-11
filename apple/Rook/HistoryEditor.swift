import SwiftUI
import RookKit

/// Edits a completed workout as a whole (spec 002, ADR 0015). Every change goes
/// to an in-memory edit that Rust validates; nothing is stored until Save, and
/// Save fails without changes if the workout changed since editing began.
struct HistoryEditor: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let open: OpenHistoryEdit
    @State private var workout: Workout
    /// Typed set values not yet sent to the edit, by set ID. The rows bind to
    /// these directly, so Save always sees exactly what is on screen.
    @State private var typed: [String: SetFields] = [:]
    /// The last queued change; changes apply one at a time, in order.
    @State private var queue: Task<Bool, Never>?
    @State private var working = false
    @State private var confirmingDiscard = false
    @State private var conflict: String?
    @State private var problem: String?
    @State private var note: NoteTarget?
    @State private var picking = false

    init(open: OpenHistoryEdit) {
        self.open = open
        _workout = State(initialValue: open.workout)
    }

    private var changed: Bool { workout != open.workout || !unsent.isEmpty }

    /// Typed values that differ from the edit, with the set they belong to.
    private var unsent: [SetEdit] {
        workout.exercises.flatMap { exercise in
            exercise.sets.compactMap { set -> SetEdit? in
                guard let fields = typed[set.id] else { return nil }
                let baseline = stored(set, in: exercise)
                return fields == baseline ? nil : SetEdit(id: set.id, measure: exercise.measure, fields: fields, baseline: baseline)
            }
        }
    }

    private func stored(_ set: WorkoutSet, in exercise: WorkoutExercise) -> SetFields {
        let unit = model.snapshot?.exercises.first { $0.id == exercise.exerciseId }?.defaultDistanceUnit ?? .km
        return SetFields(set: set, measure: exercise.measure, settingsUnit: model.unit, defaultDistanceUnit: unit)
    }

    private func fields(_ set: WorkoutSet, in exercise: WorkoutExercise) -> Binding<SetFields> {
        Binding(get: { typed[set.id] ?? stored(set, in: exercise) }, set: { typed[set.id] = $0 })
    }

    var body: some View {
        NavigationStack {
            List {
                HistoryTimingSection(workout: workout, apply: apply)
                ForEach(Array(workout.exercises.enumerated()), id: \.element.id) { position, exercise in
                    HistoryExerciseSection(
                        exercise: exercise, position: position, count: workout.exercises.count,
                        fields: { fields($0, in: exercise) }, apply: apply, flush: flush, editNote: { note = $0 }
                    )
                }
                Section {
                    Button("Add exercise", systemImage: "plus") { picking = true }
                        .accessibilityIdentifier("history-add-exercise")
                    Button(workout.note == nil ? "Add workout note" : "Edit workout note", systemImage: "note.text") {
                        note = .workout(note: workout.note)
                    }
                }
                .listRowBackground(RookColor.surface)
            }
            .rookList()
            .navigationTitle("Edit workout").navigationBarTitleDisplayMode(.inline)
            .toolbar { toolbar }
            .interactiveDismissDisabled(changed || working)
            .confirmationDialog("Discard your changes?", isPresented: $confirmingDiscard, titleVisibility: .visible) {
                Button("Discard changes", role: .destructive) { dismiss() }
                Button("Keep editing", role: .cancel) {}
            }
            .alert("Changes not saved", isPresented: Binding(get: { conflict != nil }, set: { if !$0 { conflict = nil } })) {
                Button("OK") { dismiss() }
            } message: { Text(conflict ?? "") }
            .alert("Can't make that change", isPresented: Binding(get: { problem != nil }, set: { if !$0 { problem = nil } })) {
                Button("OK", role: .cancel) {}
            } message: { Text(problem ?? "") }
            .sheet(item: $note) { target in
                NoteEditor(target: target) { text in await apply(target.historyOperation(text)) }
                    .rookPrivacyCover()
            }
            .sheet(isPresented: $picking) {
                ExercisePicker(allowsManagement: false) { exercise in
                    Task { await apply(.addExercise(exercise.id)) }
                }
                .rookPrivacyCover()
            }
        }
    }

    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) {
            Button("Cancel") { changed ? (confirmingDiscard = true) : dismiss() }
                .accessibilityIdentifier("history-cancel")
        }
        ToolbarItem(placement: .confirmationAction) {
            Button("Save") { Task { await save() } }
                .disabled(working || model.busy || !changed)
                .accessibilityIdentifier("history-save")
        }
    }

    /// Queues one change after any in flight; on failure the edit is unchanged
    /// and the reason is shown.
    @discardableResult
    private func apply(_ operation: HistoryEditOperation) async -> Bool {
        let previous = queue
        let task = Task { @MainActor in
            _ = await previous?.value
            do {
                workout = try await model.editHistory(open, operation)
                return true
            } catch {
                problem = error.localizedDescription
                return false
            }
        }
        queue = task
        return await task.value
    }

    /// Sends a set's typed values to the edit; invalid text is reported and kept for correction.
    @discardableResult
    private func flush(_ id: String) async -> Bool {
        guard let edit = unsent.first(where: { $0.id == id }) else {
            typed[id] = nil
            return true
        }
        do {
            let patch = try edit.patch()
            guard await apply(.updateSet(id, patch)) else { return false }
            // Keep anything typed while the change was applied.
            if typed[id] == edit.fields { typed[id] = nil }
            return true
        } catch {
            problem = error.localizedDescription
            return false
        }
    }

    private func save() async {
        working = true
        defer { working = false }
        for edit in unsent {
            guard await flush(edit.id) else { return }
        }
        _ = await queue?.value
        guard unsent.isEmpty else { return }
        switch await model.saveHistoryEdit(open) {
        case .saved: dismiss()
        case .conflict(let message): conflict = message
        case .failed: break
        }
    }
}

extension NoteTarget {
    func historyOperation(_ note: String?) -> HistoryEditOperation {
        switch self {
        case .set(let id, _, _): .setNote(id, note)
        case .exercise(let id, _, _): .exerciseNote(id, note)
        case .workout: .workoutNote(note)
        }
    }
}

/// Start, finish, and paused intervals. Invalid combinations stay on screen
/// with the reason until corrected; the edit keeps its last valid timing.
private struct HistoryTimingSection: View {
    let workout: Workout
    let apply: (HistoryEditOperation) async -> Bool
    @State private var timing = Timing()
    @State private var loaded = false

    struct Timing: Equatable {
        var started = Date.now
        var finished = Date.now
        var pauses: [ClosedRange<Date>] = []
    }

    var body: some View {
        Section {
            DatePicker("Started", selection: $timing.started)
                .accessibilityIdentifier("history-start")
            DatePicker("Finished", selection: $timing.finished, in: ...Date.now)
                .accessibilityIdentifier("history-finish")
            ForEach(Array(timing.pauses.enumerated()), id: \.offset) { index, _ in
                pauseRow(index)
            }
            Button("Add pause", systemImage: "pause.circle") { addPause() }
                .accessibilityIdentifier("history-add-pause")
            LabeledContent("Duration", value: RookNumber.clock(workout.activeSeconds(at: RookNumber.date(workout.finishedMs ?? 0))))
                .monospacedDigit()
                .accessibilityIdentifier("history-duration")
        } header: {
            Text("Time").foregroundStyle(RookColor.secondary)
        } footer: {
            Text("Duration leaves out paused time.").foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
        .onAppear {
            guard !loaded else { return }
            timing = Timing(workout)
            loaded = true
        }
        .onChange(of: timing) { _, latest in
            guard loaded, latest != Timing(workout) else { return }
            Task { await apply(.timing(started: latest.started.ms, finished: latest.finished.ms, pauses: latest.pauseRecords)) }
        }
    }

    private func pauseRow(_ index: Int) -> some View {
        VStack(alignment: .leading) {
            DatePicker("Paused", selection: Binding(
                get: { timing.pauses[index].lowerBound },
                set: { timing.pauses[index] = $0...max($0, timing.pauses[index].upperBound) }
            ))
            DatePicker("Resumed", selection: Binding(
                get: { timing.pauses[index].upperBound },
                set: { timing.pauses[index] = min($0, timing.pauses[index].lowerBound)...$0 }
            ))
        }
        .swipeActions {
            Button("Remove pause", systemImage: "trash", role: .destructive) { timing.pauses.remove(at: index) }
        }
        .accessibilityIdentifier("history-pause-\(index)")
    }

    /// Adds five minutes of pause at the end of the workout, after any existing pause.
    private func addPause() {
        let start = max(timing.pauses.last?.upperBound ?? timing.started, timing.finished.addingTimeInterval(-300))
        timing.pauses.append(start...timing.finished)
    }
}

private extension HistoryTimingSection.Timing {
    init(_ workout: Workout) {
        started = RookNumber.date(workout.startedMs)
        finished = RookNumber.date(workout.finishedMs ?? workout.startedMs)
        pauses = workout.pauses.compactMap { pause in
            pause.endMs.map { RookNumber.date(pause.startMs)...RookNumber.date($0) }
        }
    }

    var pauseRecords: [Pause] {
        pauses.map { Pause(startMs: $0.lowerBound.ms, endMs: $0.upperBound.ms) }
    }
}

private extension Date {
    var ms: Int64 { Int64((timeIntervalSince1970 * 1000).rounded(.down)) }
}

/// One performed exercise: its completed sets, and actions for the exercise.
private struct HistoryExerciseSection: View {
    let exercise: WorkoutExercise
    let position: Int
    let count: Int
    let fields: (WorkoutSet) -> Binding<SetFields>
    let apply: (HistoryEditOperation) async -> Bool
    let flush: (String) async -> Bool
    let editNote: (NoteTarget) -> Void

    /// Completed sets with their position in the row; incomplete sets stay hidden, as in History.
    private var sets: [(index: Int, set: WorkoutSet)] {
        exercise.sets.enumerated().filter { $0.element.completed }.map { (index: $0.offset, set: $0.element) }
    }

    var body: some View {
        Section {
            ForEach(Array(sets.enumerated()), id: \.element.set.id) { number, item in
                HistorySetRow(
                    set: item.set, exercise: exercise, number: number, position: position,
                    fields: fields(item.set), apply: apply, flush: flush, editNote: editNote
                )
                .swipeActions {
                    Button("Remove set", systemImage: "trash", role: .destructive) {
                        Task { await apply(.removeSet(item.set.id)) }
                    }
                }
            }
            Button("Add set", systemImage: "plus") { Task { await apply(.addSet(exercise.id)) } }
                .accessibilityIdentifier("history-add-set-\(position)")
        } header: {
            HStack {
                Text(exercise.name).foregroundStyle(RookColor.secondary)
                Spacer()
                actions
            }
        }
        .listRowBackground(RookColor.surface)
    }

    private var actions: some View {
        Menu {
            Button(exercise.note == nil ? "Add note…" : "Edit note…", systemImage: "note.text") {
                editNote(.exercise(id: exercise.id, title: exercise.name, note: exercise.note))
            }
            Button("Move up", systemImage: "arrow.up") {
                Task { await apply(.moveExercise(exercise.id, UInt32(position - 1))) }
            }
            .disabled(position == 0)
            Button("Move down", systemImage: "arrow.down") {
                Task { await apply(.moveExercise(exercise.id, UInt32(position + 1))) }
            }
            .disabled(position + 1 >= count)
            Button("Remove exercise", systemImage: "trash", role: .destructive) {
                Task { await apply(.removeExercise(exercise.id)) }
            }
        } label: {
            Image(systemName: "ellipsis.circle").frame(minWidth: 44, minHeight: 44)
        }
        .accessibilityLabel("Actions for \(exercise.name)")
        .accessibilityIdentifier("history-exercise-actions-\(position)")
    }
}

/// One completed set: its values for the performed measure, and its kind, effort, and note.
private struct HistorySetRow: View {
    let set: WorkoutSet
    let exercise: WorkoutExercise
    let number: Int
    let position: Int
    @Binding var fields: SetFields
    let apply: (HistoryEditOperation) async -> Bool
    let flush: (String) async -> Bool
    let editNote: (NoteTarget) -> Void
    @FocusState private var focused: Bool

    private var measure: MeasureType { exercise.measure }

    private var title: String { String(localized: "Set \(number + 1)") }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(title).font(.headline)
                if let details = set.details() {
                    Text(details).font(.caption).foregroundStyle(RookColor.secondary)
                }
                Spacer()
                HistorySetMenu(set: set, title: title, position: position, number: number, apply: apply, editNote: editNote)
            }
            HistorySetFields(
                measure: measure, fields: $fields, focused: $focused,
                label: "\(exercise.name), \(title)", identifier: "\(position)-\(number)"
            )
        }
        .padding(.vertical, 4)
        .onChange(of: focused) { old, new in
            if old, !new { Task { _ = await flush(set.id) } }
        }
    }
}

/// Set kind, effort, and note choices for a set in a history edit.
private struct HistorySetMenu: View {
    @EnvironmentObject private var model: RookModel
    let set: WorkoutSet
    let title: String
    let position: Int
    let number: Int
    let apply: (HistoryEditOperation) async -> Bool
    let editNote: (NoteTarget) -> Void

    private var effortScale: EffortScale { model.snapshot?.effortScale ?? .off }

    var body: some View {
        Menu {
            Picker("Set type", selection: Binding(
                get: { set.kind },
                set: { kind in Task { await apply(.setKind(set.id, kind)) } }
            )) {
                ForEach(SetKind.all, id: \.self) { Text($0.title).tag($0) }
            }
            if effortScale != .off || set.effort != nil {
                Menu(set.effort?.label ?? effortScale.title) {
                    ForEach(effortScale.choices, id: \.label) { effort in
                        Button(effort.label) { Task { await apply(.setEffort(set.id, effort)) } }
                    }
                    if set.effort != nil {
                        Button("Clear effort", role: .destructive) { Task { await apply(.setEffort(set.id, nil)) } }
                    }
                }
            }
            Button(set.note == nil ? "Add note…" : "Edit note…", systemImage: "note.text") {
                editNote(.set(id: set.id, title: String(localized: "\(title) note"), note: set.note))
            }
        } label: {
            Text(set.kind.title).font(.subheadline)
                .frame(minHeight: 44)
        }
        .accessibilityLabel("\(title), \(set.kind.title)")
        .accessibilityHint("Change the set type, effort, or note")
        .accessibilityIdentifier("history-kind-\(position)-\(number)")
    }
}

/// Labeled text fields for the values a measure records, with the entered units.
private struct HistorySetFields: View {
    let measure: MeasureType
    @Binding var fields: SetFields
    var focused: FocusState<Bool>.Binding
    let label: String
    let identifier: String

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if measure.usesLoad { load }
            if measure.usesReps {
                field("Reps", text: $fields.reps, keyboard: .numberPad, id: "history-reps")
            }
            if measure.usesTime {
                field("Time (m:ss)", text: $fields.time, keyboard: .numbersAndPunctuation, id: "history-time")
            }
            if measure.usesDistance { distance }
        }
    }

    private var load: some View {
        HStack {
            if measure == .bodyweightReps {
                Button(fields.assisted ? "−" : "+") { fields.assisted.toggle() }
                    .font(.body.bold())
                    .frame(minWidth: 44, minHeight: 44)
                    .accessibilityLabel(fields.assisted ? "Assisted load" : "Added load")
            }
            field(measure.loadIsOptional ? "Added load (optional)" : "Weight", text: $fields.load, keyboard: .decimalPad, id: "history-weight")
            Picker("Unit", selection: $fields.loadUnit) {
                ForEach([WeightUnit.kg, .lb], id: \.self) { Text($0.symbol).tag($0) }
            }
            .pickerStyle(.menu)
            .labelsHidden()
            .accessibilityIdentifier("history-unit-\(identifier)")
        }
    }

    private var distance: some View {
        HStack {
            field("Distance", text: $fields.distance, keyboard: .decimalPad, id: "history-distance")
            Picker("Distance unit", selection: $fields.distanceUnit) {
                ForEach(DistanceUnit.all, id: \.self) { Text($0.symbol).tag($0) }
            }
            .pickerStyle(.menu)
            .labelsHidden()
        }
    }

    private func field(_ title: String, text: Binding<String>, keyboard: UIKeyboardType, id: String) -> some View {
        LabeledContent(title) {
            TextField(title, text: text)
                .keyboardType(keyboard)
                .focused(focused)
                .textFieldStyle(.roundedBorder)
                .multilineTextAlignment(.trailing)
                .font(.body.monospacedDigit())
                .frame(minHeight: 44)
                .accessibilityLabel("\(title), \(label)")
                .accessibilityIdentifier("\(id)-\(identifier)")
        }
    }
}
