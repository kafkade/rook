import SwiftUI
import RookKit

struct ActiveWorkoutView: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var discard = false
    @State private var noteTarget: NoteTarget?

    var body: some View {
        Group {
            if let workout = model.snapshot?.active {
                List {
                    Section {
                        VStack(alignment: .leading, spacing: 12) {
                            Text(workout.routineName).font(.title.bold())
                            TimelineView(.periodic(from: .now, by: 1)) { context in
                                HStack {
                                    Text("\(RookNumber.clock(context.date.timeIntervalSince(RookNumber.date(workout.startedMs)))) elapsed")
                                    Spacer()
                                    Text("\(workout.completedSets) / \(workout.exercises.reduce(0) { $0 + $1.sets.count }) sets")
                                }
                                .font(.subheadline.monospacedDigit()).foregroundStyle(RookColor.secondary)
                            }
                            HStack(spacing: 6) {
                                ForEach(workout.exercises, id: \.id) { exercise in
                                    let completed = exercise.sets.filter(\.completed).count
                                    ProgressView(value: Double(completed), total: Double(exercise.sets.count))
                                        .tint(RookColor.accent)
                                        .accessibilityLabel("\(exercise.name): \(completed) of \(exercise.sets.count) sets complete")
                                }
                            }
                        }.padding(.vertical, 6)
                        Button {
                            noteTarget = .workout(note: workout.note)
                        } label: {
                            NoteLine(note: workout.note, placeholder: "Add workout note")
                        }
                        .accessibilityIdentifier("workout-note")
                    }.listRowBackground(RookColor.surface)
                    if let end = workout.restEndMs {
                        Section {
                            TimelineView(.periodic(from: .now, by: 1)) { context in
                                let remaining = RookNumber.date(end).timeIntervalSince(context.date)
                                ViewThatFits(in: .horizontal) {
                                    HStack {
                                        restText(remaining)
                                        Spacer()
                                        restButtons
                                    }
                                    VStack(alignment: .leading, spacing: 12) {
                                        restText(remaining)
                                        restButtons
                                    }
                                }.padding(.vertical, 4)
                            }
                        }.listRowBackground(RookColor.surface)
                    }
                    ForEach(Array(workout.exercises.enumerated()), id: \.element.id) { position, exercise in
                        Section {
                            if exercise.note != nil {
                                Button {
                                    noteTarget = .exercise(id: exercise.id, title: exercise.name, note: exercise.note)
                                } label: {
                                    NoteLine(note: exercise.note, placeholder: "")
                                }
                            }
                            if !typeSize.isAccessibilitySize {
                                HStack {
                                    Text("Set").frame(width: 26, alignment: .leading)
                                    Text("Previous").frame(maxWidth: .infinity, alignment: .leading)
                                    Text(model.unitLabel).frame(width: 68)
                                    Text("Reps").frame(width: 58)
                                    Spacer().frame(width: 46)
                                }.font(.caption).foregroundStyle(RookColor.secondary)
                            }
                            ForEach(Array(exercise.sets.enumerated()), id: \.element.id) { index, set in
                                SetRow(
                                    set: set, exercise: exercise, index: index,
                                    previous: previous(for: exercise, index: index),
                                    position: position
                                ) { noteTarget = $0 }
                            }
                            .onDelete { indices in
                                Task {
                                    for index in indices {
                                        _ = await model.perform(.removeSet(exercise.sets[index].id))
                                    }
                                }
                            }
                            Button("Add set", systemImage: "plus") {
                                Task { _ = await model.perform(.addSet(exercise.id)) }
                            }.frame(minHeight: 44)
                        } header: {
                            HStack {
                                Text(exercise.name).font(.headline).textCase(nil)
                                Spacer()
                                Button {
                                    noteTarget = .exercise(id: exercise.id, title: exercise.name, note: exercise.note)
                                } label: {
                                    Image(systemName: exercise.note == nil ? "square.and.pencil" : "note.text")
                                        .frame(minWidth: 44, minHeight: 44)
                                }
                                .accessibilityLabel(exercise.note == nil ? "Add note for \(exercise.name)" : "Edit note for \(exercise.name)")
                                .accessibilityIdentifier("exercise-note-\(position)")
                            }
                        } footer: {
                            Text("Rest \(exercise.restSeconds) sec · Changes save when valid. Complete a set to start rest.")
                                .foregroundStyle(RookColor.secondary)
                        }
                        .listRowBackground(RookColor.surface)
                    }
                    Section {
                        Button("Discard workout", role: .destructive) { discard = true }
                    }.listRowBackground(RookColor.surface)
                }
                .rookList()
            } else {
                ContentUnavailableView("No active workout", systemImage: "figure.strengthtraining.traditional")
            }
        }
        .navigationTitle("Workout").navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) {
                Button("Close") { Task { await model.closeWorkout() } }.disabled(model.busy)
            }
            ToolbarItem(placement: .confirmationAction) {
                Button("Finish") { Task { _ = await model.perform(.finish) } }
                    .disabled(model.busy).accessibilityIdentifier("finish-workout")
            }
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                Button("Done") {
                    UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
                }
            }
        }
        .disabled(model.busy)
        .interactiveDismissDisabled()
        .sheet(item: $noteTarget) { target in NoteEditor(target: target).rookPrivacyCover() }
        .alert("Discard this workout?", isPresented: $discard) {
            Button("Keep workout", role: .cancel) {}
            Button("Discard", role: .destructive) { Task { _ = await model.perform(.discard) } }
        } message: {
            Text("The active session and its sets will be removed. Your routines and completed history will stay.")
        }
    }

    private func restText(_ seconds: TimeInterval) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(seconds > 0 ? "Rest" : "Rest finished").font(.subheadline).foregroundStyle(RookColor.secondary)
            Text(RookNumber.clock(seconds)).font(.title.bold().monospacedDigit())
                .accessibilityIdentifier("rest-clock")
        }
    }

    private var restButtons: some View {
        HStack {
            Button("+30 sec") { Task { _ = await model.perform(.adjustRest(30)) } }
                .buttonStyle(.bordered).frame(minHeight: 44)
            Button("Skip") { Task { _ = await model.perform(.skipRest) } }
                .buttonStyle(.bordered).frame(minHeight: 44)
        }
    }

    private func previous(for exercise: WorkoutExercise, index: Int) -> WorkoutSet? {
        for workout in model.snapshot?.history ?? [] {
            if let earlier = workout.exercises.first(where: { $0.templateId == exercise.templateId }),
               earlier.sets.indices.contains(index), earlier.sets[index].completed {
                return earlier.sets[index]
            }
        }
        return nil
    }
}

private struct NoteLine: View {
    let note: String?
    let placeholder: LocalizedStringKey

    var body: some View {
        if let note {
            Label(note, systemImage: "note.text")
                .font(.footnote).foregroundStyle(RookColor.secondary)
                .lineLimit(3).multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            Label(placeholder, systemImage: "square.and.pencil").frame(minHeight: 44, alignment: .leading)
        }
    }
}

private struct SetRow: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    let set: WorkoutSet
    let exercise: WorkoutExercise
    let index: Int
    let previous: WorkoutSet?
    let position: Int
    let editNote: (NoteTarget) -> Void
    @State private var weight = ""
    @State private var reps = ""
    @State private var initialized = false
    @FocusState private var focused: Field?
    private enum Field { case weight, reps }

    var body: some View {
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 12) {
                    HStack { kindMenu; Spacer(); completeButton }
                    if let details = set.details(includingKind: false) { Text(details).foregroundStyle(RookColor.secondary) }
                    Text("Previous: \(previousLabel)").foregroundStyle(RookColor.secondary)
                    HStack { Text("Weight (\(model.unitLabel))"); weightField }
                    HStack { Text("Reps"); repsField }
                }.padding(.vertical, 5)
            } else {
                HStack(spacing: 8) {
                    kindMenu.frame(width: 26, alignment: .leading)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(previousLabel).font(.caption.monospacedDigit())
                        if let details = set.details(includingKind: false) { Text(details).font(.caption) }
                    }
                    .foregroundStyle(RookColor.secondary).frame(maxWidth: .infinity, alignment: .leading)
                    weightField.frame(width: 68)
                    repsField.frame(width: 58)
                    completeButton.frame(width: 44)
                }.padding(.vertical, 3)
            }
        }
        .onAppear {
            let text = model.text(for: set)
            weight = text.weight
            reps = text.reps
            initialized = true
        }
        .onChange(of: focused) { old, new in
            if old != nil, new == nil { Task { do { try await model.flushEdits() } catch { model.report(error) } } }
        }
        .onChange(of: set.weightKg) { _, _ in
            if focused == nil, model.edits[set.id] == nil { weight = RookNumber.editWeight(set.weightKg, unit: model.unit) }
        }
    }

    /// Position among working sets, so a warm-up first doesn't shift the numbering.
    private var marker: String {
        if let letter = set.kind.letter { return letter }
        return String(exercise.sets.prefix(index + 1).filter { $0.kind == .working }.count)
    }

    private var effortScale: EffortScale { model.snapshot?.effortScale ?? .off }

    /// One tap on the set marker opens the kind, effort, and note choices.
    private var kindMenu: some View {
        Menu {
            Picker("Set type", selection: Binding(
                get: { set.kind },
                set: { kind in Task { _ = await model.perform(.setKind(set.id, kind)) } }
            )) {
                ForEach(SetKind.all, id: \.self) { Text($0.title).tag($0) }
            }
            if effortScale != .off || set.effort != nil {
                Menu(set.effort?.label ?? effortScale.title) {
                    ForEach(effortScale.choices, id: \.label) { effort in
                        Button(effort.label) { Task { _ = await model.perform(.setEffort(set.id, effort)) } }
                    }
                    if set.effort != nil {
                        Button("Clear effort", role: .destructive) {
                            Task { _ = await model.perform(.setEffort(set.id, nil)) }
                        }
                    }
                }
            }
            Button(set.note == nil ? "Add note…" : "Edit note…", systemImage: "note.text") {
                editNote(.set(id: set.id, title: String(localized: "Set \(index + 1) note"), note: set.note))
            }
        } label: {
            Text(typeSize.isAccessibilitySize ? setTitle : marker)
                .font(typeSize.isAccessibilitySize ? .headline : .body.bold())
                .foregroundStyle(set.kind == .working ? Color.primary : RookColor.accent)
                .frame(minWidth: 26, minHeight: 44, alignment: .leading)
                .contentShape(Rectangle())
        }
        .accessibilityLabel("Set \(index + 1), \(set.kind.title)")
        .accessibilityHint("Change the set type, effort, or note")
        .accessibilityIdentifier("set-kind-\(position)-\(index)")
    }

    private var setTitle: String {
        self.set.kind == .working ? String(localized: "Set \(marker)") : "\(self.set.kind.title) \(index + 1)"
    }

    private var previousLabel: String {
        guard let previous else { return "—" }
        return "\(RookNumber.weight(previous.weightKg, unit: model.unit)) × \(previous.reps)"
    }

    private var weightField: some View {
        TextField(model.unitLabel, text: Binding(
            get: { weight },
            set: { weight = $0; queue() }
        ))
            .keyboardType(.decimalPad).focused($focused, equals: .weight)
            .textFieldStyle(.roundedBorder).multilineTextAlignment(.center)
            .font(.body.monospacedDigit()).frame(minHeight: 44)
            .accessibilityLabel("Weight in \(model.unitLabel), \(exercise.name), set \(index + 1)")
            .accessibilityIdentifier("weight-\(position)-\(index)")
    }

    private var repsField: some View {
        TextField("Reps", text: Binding(
            get: { reps },
            set: { reps = $0; queue() }
        ))
            .keyboardType(.numberPad).focused($focused, equals: .reps)
            .textFieldStyle(.roundedBorder).multilineTextAlignment(.center)
            .font(.body.monospacedDigit()).frame(minHeight: 44)
            .accessibilityLabel("Repetitions, \(exercise.name), set \(index + 1)")
            .accessibilityIdentifier("reps-\(position)-\(index)")
    }

    private var completeButton: some View {
        Button {
            focused = nil
            Task {
                await model.commitSet(id: set.id, completed: !set.completed)
            }
        } label: {
            Image(systemName: set.completed ? "checkmark" : "circle")
                .frame(minWidth: 24, minHeight: 28)
        }
        .buttonStyle(.borderedProminent)
        .tint(set.completed ? RookColor.accent : RookColor.track)
        .foregroundStyle(set.completed ? RookColor.onAccent : Color.primary)
        .frame(minWidth: 44, minHeight: 44)
        .accessibilityLabel("\(set.completed ? "Unmark" : "Complete") \(exercise.name), set \(index + 1)")
        .accessibilityValue(set.completed ? "Completed" : "Not completed")
        .accessibilityIdentifier("complete-\(position)-\(index)")
    }

    private func queue() {
        guard initialized else { return }
        model.queueEdit(SetEdit(id: set.id, weight: weight, reps: reps, unit: model.unit))
    }
}
