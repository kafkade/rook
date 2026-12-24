import SwiftUI
import RookKit

struct ActiveWorkoutView: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var discard = false
    @State private var noteTarget: NoteTarget?
    @State private var plateTarget: PlateTarget?
    @State private var picking = false
    @State private var removing: WorkoutExercise?

    var body: some View {
        Group {
            if let workout = model.snapshot?.active {
                List {
                    Section {
                        VStack(alignment: .leading, spacing: 12) {
                            Text(workout.routineName).font(.title.bold())
                            TimelineView(.periodic(from: .now, by: 1)) { context in
                                HStack {
                                    Text("\(RookNumber.clock(workout.activeSeconds(at: context.date))) elapsed")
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
                        }
                        // One element: the 4 pt progress bars alone are too small a target.
                        .accessibilityElement(children: .combine)
                        .padding(.vertical, 6)
                        Button {
                            noteTarget = .workout(note: workout.note)
                        } label: {
                            NoteLine(note: workout.note, placeholder: "Add workout note")
                        }
                        .accessibilityIdentifier("workout-note")
                    }.listRowBackground(RookColor.surface)
                    RestSection(workout: workout)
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
                                HStack(spacing: 8) {
                                    Text("Set").fixedSize().frame(width: 26, alignment: .leading)
                                    Text("Previous").frame(maxWidth: .infinity, alignment: .leading)
                                    ForEach(SetColumns(measure: exercise.measure).fields, id: \.self) { column in
                                        Text(column.title(unit: model.unitLabel)).frame(width: column.width)
                                    }
                                    Spacer().frame(width: 44)
                                }.font(.caption).foregroundStyle(RookColor.secondary)
                            }
                            ForEach(Array(exercise.sets.enumerated()), id: \.element.id) { index, set in
                                SetRow(
                                    set: set, exercise: exercise, index: index, position: position,
                                    editNote: { noteTarget = $0 }, openPlates: { plateTarget = $0 }
                                )
                            }
                            .onDelete { indices in
                                let sets = indices.map { exercise.sets[$0] }
                                Task {
                                    for set in sets { await model.removeSet(set) }
                                }
                            }
                            .onMove { source, destination in
                                guard let from = source.first else { return }
                                // SwiftUI reports the insertion offset before removal.
                                let to = destination > from ? destination - 1 : destination
                                guard to != from else { return }
                                Task { _ = await model.perform(.moveSet(exercise.sets[from].id, UInt32(to))) }
                            }
                            Button {
                                Task { _ = await model.perform(.addSet(exercise.id)) }
                            } label: {
                                RowAction("Add set", systemImage: "plus")
                            }
                        } header: {
                            ExerciseHeader(
                                exercise: exercise, position: position, count: workout.exercises.count,
                                editNote: { noteTarget = .exercise(id: exercise.id, title: exercise.name, note: exercise.note) },
                                remove: { removing = exercise }
                            )
                        } footer: {
                            Text(exercise.restSeconds == 0
                                 ? "Rest off · Changes save when valid."
                                 : "Rest \(RestChoices.label(exercise.restSeconds)) · Changes save when valid. Complete a set to start rest.")
                                .foregroundStyle(RookColor.secondary)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        .listRowBackground(RookColor.surface)
                    }
                    if workout.exercises.isEmpty {
                        Section {
                            VStack(alignment: .leading, spacing: 12) {
                                Text("Add your first exercise").font(.title3.bold())
                                Text("Build this workout as you go. Add exercises, sets, and notes, and reorder them anytime.")
                                    .foregroundStyle(RookColor.secondary)
                                Button {
                                    picking = true
                                } label: {
                                    Label("Add exercise", systemImage: "plus").frame(maxWidth: .infinity, minHeight: 32)
                                }
                                .rookPrimary().accessibilityIdentifier("add-exercise")
                            }.padding(.vertical, 8)
                        }.listRowBackground(RookColor.surface)
                    } else {
                        Section {
                            Button { picking = true } label: { RowAction("Add exercise", systemImage: "plus") }
                                .accessibilityIdentifier("add-exercise")
                        }.listRowBackground(RookColor.surface)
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
                Button("Finish") { Task { await model.finishWorkout() } }
                    .disabled(model.busy).accessibilityIdentifier("finish-workout")
            }
            if let workout = model.snapshot?.active, !workout.isPaused {
                // A plain secondary action beside Finish; Resume lives in the paused block.
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Pause workout", systemImage: "pause") { Task { _ = await model.perform(.pause) } }
                        .disabled(model.busy).accessibilityIdentifier("pause-workout")
                }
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
        // Presented here, not by the row, so a lazily rebuilt row can't dismiss it.
        .sheet(item: $plateTarget) { target in
            PlateCalculatorSheet(
                exerciseID: target.exerciseID, exerciseName: target.exerciseName, unit: target.unit,
                current: target.current
            ) { total in model.useWeight(total, for: target) }
        }
        .sheet(isPresented: $picking) {
            ExercisePicker { exercise in
                Task { _ = await model.perform(.addWorkoutExercise(exercise.id)) }
            }
            .rookPrivacyCover()
        }
        .alert(
            "Remove \(removing?.name ?? "")?",
            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } })
        ) {
            Button("Keep exercise", role: .cancel) { removing = nil }
            Button("Remove", role: .destructive) {
                if let exercise = removing { Task { await model.removeExercise(exercise) } }
                removing = nil
            }
        } message: {
            Text("Its sets and notes leave this workout. Your routines and completed history stay unchanged.")
        }
        .alert("Discard this workout?", isPresented: $discard) {
            Button("Keep workout", role: .cancel) {}
            Button("Discard", role: .destructive) { Task { await model.discardWorkout() } }
        } message: {
            Text("The active session and its sets will be removed. Your routines and completed history will stay.")
        }
    }
}

/// The rest countdown (block B), the paused block, or a manual rest start:
/// one slot under the summary, since pausing ends rest.
private struct RestSection: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    let workout: Workout

    var body: some View {
        if workout.isPaused {
            Section { paused }.listRowBackground(RookColor.surface)
        } else if workout.restEndMs != nil || manualSeconds != nil {
            // Decided on every tick, so an expired manual rest offers Start rest by itself.
            Section {
                TimelineView(.periodic(from: .now, by: 1)) { context in
                    slot(at: context.date)
                }
            }.listRowBackground(RookColor.surface)
        }
    }

    private var manualSeconds: UInt32? {
        model.snapshot?.autoStartRest == false ? workout.manualRestSeconds : nil
    }

    @ViewBuilder
    private func slot(at date: Date) -> some View {
        let end = workout.restEndMs.map(RookNumber.date)
        if let end, end > date || manualSeconds == nil {
            countdown(end.timeIntervalSince(date))
        } else if let seconds = manualSeconds {
            Button {
                Task { _ = await model.perform(.startRest) }
            } label: {
                Label("Start rest · \(RestChoices.label(seconds))", systemImage: "timer")
                    .frame(maxWidth: .infinity, minHeight: 32)
            }
            .buttonStyle(.bordered).accessibilityIdentifier("start-rest")
        }
    }

    private var paused: some View {
        TimelineView(.periodic(from: .now, by: 1)) { context in
            ViewThatFits(in: .horizontal) {
                HStack {
                    pausedText(context.date)
                    Spacer()
                    resume
                }
                VStack(alignment: .leading, spacing: 12) {
                    pausedText(context.date)
                    resume
                }
            }.padding(.vertical, 4)
        }
    }

    private func pausedText(_ date: Date) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text("Workout paused").font(.subheadline).foregroundStyle(RookColor.secondary)
            Text(RookNumber.clock(workout.activeSeconds(at: date))).font(.title.bold().monospacedDigit())
                .accessibilityIdentifier("paused-clock")
        }
    }

    private var resume: some View {
        Button {
            Task { _ = await model.perform(.resume) }
        } label: {
            Label("Resume", systemImage: "play.fill").frame(minHeight: 32)
        }
        .rookPrimary().accessibilityIdentifier("resume-workout-clock")
    }

    /// Block B: −15 and +15 flank the clock; Skip rest spans the width below.
    /// At accessibility sizes the adjustments sit under the clock.
    @ViewBuilder
    private func countdown(_ remaining: TimeInterval) -> some View {
        VStack(spacing: 12) {
            if remaining <= 0 {
                // Rest is over; only Skip clears it (or the next completed set).
                clock(remaining).frame(maxWidth: .infinity, alignment: typeSize.isAccessibilitySize ? .leading : .center)
            } else if typeSize.isAccessibilitySize {
                clock(remaining).frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 12) { adjust(-15); adjust(15) }
            } else {
                HStack {
                    adjust(-15)
                    Spacer()
                    clock(remaining)
                    Spacer()
                    adjust(15)
                }
            }
            Button {
                Task { _ = await model.perform(.skipRest) }
            } label: {
                Text("Skip rest").frame(maxWidth: .infinity, minHeight: 32)
            }
            .buttonStyle(.bordered).accessibilityIdentifier("skip-rest")
        }
        .padding(.vertical, 4)
    }

    private func clock(_ remaining: TimeInterval) -> some View {
        VStack(alignment: typeSize.isAccessibilitySize ? .leading : .center, spacing: 3) {
            Text(remaining > 0 ? "Rest" : "Rest finished").font(.subheadline).foregroundStyle(RookColor.secondary)
            Text(RookNumber.clock(remaining)).font(.title.bold().monospacedDigit())
                .accessibilityIdentifier("rest-clock")
        }
    }

    private func adjust(_ seconds: Int32) -> some View {
        Button {
            Task { _ = await model.perform(.adjustRest(seconds)) }
        } label: {
            Text(seconds < 0 ? "−15" : "+15").monospacedDigit().frame(minWidth: 44, minHeight: 32)
        }
        .buttonStyle(.bordered)
        .accessibilityLabel(seconds < 0 ? "Subtract 15 seconds" : "Add 15 seconds")
        .accessibilityIdentifier(seconds < 0 ? "rest-minus" : "rest-plus")
    }
}

/// Rest timer choices offered in each exercise's menu.
enum RestChoices {
    static let standard: [UInt32] = [0, 30, 45, 60, 90, 120, 150, 180, 240, 300]

    static func options(including current: UInt32) -> [UInt32] {
        standard.contains(current) ? standard : (standard + [current]).sorted()
    }

    static func label(_ seconds: UInt32) -> String {
        seconds == 0 ? String(localized: "Off") : String(format: "%lld:%02lld", Int64(seconds / 60), Int64(seconds % 60))
    }
}

/// The exercise title with its note and actions; actions stack under the
/// title at accessibility text sizes.
private struct ExerciseHeader: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    let exercise: WorkoutExercise
    let position: Int
    let count: Int
    let editNote: () -> Void
    let remove: () -> Void

    var body: some View {
        if typeSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: 0) {
                title
                HStack { Spacer(); noteButton; actions }
            }
        } else {
            HStack { title; Spacer(); noteButton; actions }
        }
    }

    private var title: some View {
        // The explicit secondary role: the default section-header gray measures 3.3:1 (spec 004 audit).
        Text(exercise.name).font(.headline).textCase(nil).foregroundStyle(RookColor.secondary)
    }

    private var noteButton: some View {
        Button(action: editNote) {
            Image(systemName: exercise.note == nil ? "square.and.pencil" : "note.text")
                .frame(minWidth: 44, minHeight: 44)
        }
        .accessibilityLabel(exercise.note == nil ? "Add note for \(exercise.name)" : "Edit note for \(exercise.name)")
        .accessibilityIdentifier("exercise-note-\(position)")
    }

    private var actions: some View {
        Menu {
            Menu {
                Picker("Rest timer", selection: Binding(
                    get: { exercise.restSeconds },
                    set: { value in
                        Task { _ = await model.perform(.setExerciseRest(exercise.id, value)) }
                    }
                )) {
                    ForEach(RestChoices.options(including: exercise.restSeconds), id: \.self) { seconds in
                        Text(RestChoices.label(seconds)).tag(seconds)
                    }
                }
            } label: {
                Label("Rest timer", systemImage: "timer")
                Text(RestChoices.label(exercise.restSeconds))
            }
            .accessibilityIdentifier("rest-timer-\(position)")
            if offersWarmups { warmupButton }
            Divider()
            Button("Move up", systemImage: "arrow.up") { move(to: position - 1) }
                .disabled(position == 0)
            Button("Move down", systemImage: "arrow.down") { move(to: position + 1) }
                .disabled(position + 1 >= count)
            Button("Remove exercise", systemImage: "trash", role: .destructive, action: remove)
        } label: {
            Image(systemName: "ellipsis").frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        }
        .accessibilityLabel("Actions for \(exercise.name)")
        .accessibilityIdentifier("exercise-actions-\(position)")
    }

    private func move(to index: Int) {
        Task { _ = await model.perform(.moveWorkoutExercise(exercise.id, UInt32(index))) }
    }

    /// Barbell and Smith machine rows only (spec 004, D1; the rule is in Rust).
    private var offersWarmups: Bool {
        let equipment = model.snapshot?.exercises.first { $0.id == exercise.exerciseId }?.equipment
        return offersPlateCalculator(measure: exercise.measure, equipment: equipment)
    }

    /// Adds warm-ups at once (spec 004, D4); the subtitle names the target the
    /// command will use, or why there is none.
    private var warmupButton: some View {
        let target = model.warmupTarget(for: exercise)
        let title = exercise.sets.contains { $0.generated }
            ? String(localized: "Redo warm-ups") : String(localized: "Add warm-ups")
        let detail = target.map { String(localized: "to \(PlateText.weight($0.value, $0.unit))") }
            ?? String(localized: "Enter a working weight first")
        return Button {
            Task { await model.addWarmups(to: exercise.id) }
        } label: {
            Label(title, systemImage: "stairs")
            Text(detail)
        }
        .disabled(target == nil)
        // Menu items don't read their subtitle aloud; the target matters (FR-014).
        .accessibilityLabel("\(title), \(detail)")
        .accessibilityIdentifier("warmups-\(position)")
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
            RowAction(placeholder, systemImage: "square.and.pencil")
        }
    }
}

/// A list-row action's icon and title. Unlike a `Label` row, the title wraps at
/// larger text sizes instead of truncating (accessibility audit, 2026-12-16).
struct RowAction: View {
    let title: LocalizedStringKey
    let systemImage: String

    init(_ title: LocalizedStringKey, systemImage: String) {
        self.title = title
        self.systemImage = systemImage
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Image(systemName: systemImage).accessibilityHidden(true)
            Text(title).fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
    }
}

/// The editable columns of a set row for each measure (ADR 0005).
private struct SetColumns {
    enum Column: Hashable {
        case load, signedLoad, optionalLoad, reps, wideReps, time, distance

        var width: CGFloat {
            switch self {
            case .load: 68
            case .signedLoad: 86
            case .optionalLoad: 60
            case .reps: 58
            case .wideReps: 96
            case .time: 74
            case .distance: 96
            }
        }

        func title(unit: String) -> String {
            switch self {
            case .load: unit
            case .signedLoad: "± \(unit)"
            case .optionalLoad: "+\(unit)"
            case .reps, .wideReps: String(localized: "Reps")
            case .time: String(localized: "Time")
            case .distance: String(localized: "Distance")
            }
        }
    }

    let fields: [Column]

    init(measure: MeasureType) {
        fields = switch measure {
        case .weightReps: [.load, .reps]
        case .bodyweightReps: [.signedLoad, .reps]
        case .reps: [.wideReps]
        case .duration: [.optionalLoad, .time]
        case .distance: [.optionalLoad, .distance]
        case .distanceDuration: [.distance, .time]
        }
    }
}

private struct SetRow: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var scaledMark: CGFloat = 30
    let set: WorkoutSet
    let exercise: WorkoutExercise
    let index: Int
    let position: Int
    let editNote: (NoteTarget) -> Void
    let openPlates: (PlateTarget) -> Void
    @State private var fields = SetFields()
    @State private var initialized = false
    @FocusState private var focused: SetColumns.Column?

    private var measure: MeasureType { exercise.measure }

    private var defaultDistanceUnit: DistanceUnit {
        model.snapshot?.exercises.first { $0.id == exercise.exerciseId }?.defaultDistanceUnit ?? .km
    }

    private var stored: SetFields {
        SetFields(set: set, measure: measure, settingsUnit: model.unit, defaultDistanceUnit: defaultDistanceUnit)
    }

    var body: some View {
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 12) {
                    HStack { kindMenu; Spacer(); completeButton }
                    if let details = set.details(includingKind: false) { Text(details).foregroundStyle(RookColor.secondary) }
                    Text("Previous: \(previousLabel)").foregroundStyle(RookColor.secondary)
                    ForEach(SetColumns(measure: measure).fields, id: \.self) { column in
                        VStack(alignment: .leading, spacing: 4) {
                            Text(accessibleTitle(column))
                            field(column)
                            if column == .load { plateLine; recordLine }
                        }
                    }
                    if !SetColumns(measure: measure).fields.contains(.load) { recordLine }
                }.padding(.vertical, 5)
            } else {
                VStack(alignment: .leading, spacing: 0) {
                    standardRow
                    plateLine.padding(.leading, 34)
                    recordLine.padding(.leading, 34)
                }
            }
        }
        .onAppear {
            fields = model.fields(for: set, measure: measure, defaultDistanceUnit: defaultDistanceUnit)
            initialized = true
        }
        .onChange(of: focused) { old, new in
            if old != nil, new == nil { Task { do { try await model.flushEdits() } catch { model.report(error) } } }
        }
        .onChange(of: stored) { _, latest in
            if focused == nil, model.edits[set.id] == nil { fields = latest }
        }
    }

    private var standardRow: some View {
        HStack(spacing: 8) {
            kindMenu.frame(width: 26, alignment: .leading)
            VStack(alignment: .leading, spacing: 2) {
                Text(previousLabel).font(.caption.monospacedDigit())
                if let details = set.details(includingKind: false) { Text(details).font(.caption) }
            }
            .foregroundStyle(RookColor.secondary).frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            // One element as tall as the row: the em dash alone is too small a target (audit).
            .contentShape(Rectangle())
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(previousAccessibilityLabel)
            ForEach(SetColumns(measure: measure).fields, id: \.self) { column in
                field(column).frame(width: column.width)
            }
            completeButton.frame(width: 44)
        }.padding(.vertical, 3)
    }

    /// Barbell and Smith machine rows only (D1; the rule is in Rust).
    private var offersPlates: Bool {
        let equipment = model.snapshot?.exercises.first { $0.id == exercise.exerciseId }?.equipment
        return offersPlateCalculator(measure: measure, equipment: equipment)
    }

    /// The row's typed weight, so the plate line follows typing.
    private var plateTarget: Double? {
        guard let value = try? RookNumber.parse(fields.load), value > 0 else { return nil }
        return value
    }

    private var plateSummary: PlateSummary? {
        guard offersPlates, let bar = model.plateBar(exerciseID: exercise.exerciseId, unit: fields.loadUnit) else {
            return nil
        }
        guard let plateTarget, let loading = model.plateLoading(target: plateTarget, unit: fields.loadUnit, bar: bar) else {
            return .prompt
        }
        return .loading(loading)
    }

    @ViewBuilder
    private var plateLine: some View {
        if let plateSummary {
            Button {
                focused = nil
                openPlates(PlateTarget(
                    set: set, measure: measure, exerciseID: exercise.exerciseId, exerciseName: exercise.name,
                    unit: fields.loadUnit, current: plateTarget, defaultDistanceUnit: defaultDistanceUnit
                ))
            } label: {
                PlateSummaryLine(
                    summary: plateSummary, unit: fields.loadUnit,
                    reference: model.plateInventory(fields.loadUnit)?.plates.first?.weight ?? 25,
                    completed: set.completed
                )
            }
            .buttonStyle(.plain)
            .accessibilityHint("Opens the plate calculator")
            .accessibilityIdentifier("plate-summary-\(position)-\(index)")
        }
    }

    /// The records this set set when completed (spec 005); empty otherwise. VoiceOver hears
    /// them on the completion button, which sets them; a separate one-line element would be
    /// too small a target (accessibility audit).
    private var recordLine: some View {
        RecordLine(kinds: set.records).accessibilityHidden(true)
    }

    private var completionValue: String {
        guard set.completed else { return String(localized: "Not completed") }
        guard !set.records.isEmpty else { return String(localized: "Completed") }
        return String(localized: "Completed. \(RecordText.spoken(set.records))")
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
            if exercise.sets.count > 1 {
                Section {
                    Button("Move up", systemImage: "arrow.up") { move(to: index - 1) }
                        .disabled(index == 0)
                    Button("Move down", systemImage: "arrow.down") { move(to: index + 1) }
                        .disabled(index + 1 >= exercise.sets.count)
                }
            }
        } label: {
            Text(typeSize.isAccessibilitySize ? setTitle : marker)
                .font(typeSize.isAccessibilitySize ? .headline : .body.bold())
                .foregroundStyle(set.kind == .working ? Color.primary : RookColor.accent)
                .frame(minWidth: 26, minHeight: 44, alignment: .leading)
                .contentShape(Rectangle())
        }
        .accessibilityLabel("Set \(index + 1), \(set.kind.title)")
        .accessibilityHint("Change the set type, effort, note, or order")
        .accessibilityIdentifier("set-kind-\(position)-\(index)")
    }

    private func move(to target: Int) {
        Task { _ = await model.perform(.moveSet(set.id, UInt32(target))) }
    }

    private var setTitle: String {
        self.set.kind == .working ? String(localized: "Set \(marker)") : "\(self.set.kind.title) \(index + 1)"
    }

    private var previousAccessibilityLabel: String {
        let previous = String(localized: "Previous: \(previousLabel)")
        guard let details = set.details(includingKind: false) else { return previous }
        return "\(previous). \(details)"
    }

    private var previousLabel: String {
        self.set.previous?.summary(measure, fallbackUnit: model.unit) ?? "—"
    }

    private var loadUnitLabel: String { fields.loadUnit.symbol }

    private func accessibleTitle(_ column: SetColumns.Column) -> String {
        switch column {
        case .load: String(localized: "Weight (\(loadUnitLabel))")
        case .signedLoad: String(localized: "Added or assisted load (\(loadUnitLabel))")
        case .optionalLoad: String(localized: "Added load (\(loadUnitLabel), optional)")
        case .reps, .wideReps: String(localized: "Reps")
        case .time: String(localized: "Time (m:ss)")
        case .distance: String(localized: "Distance (\(fields.distanceUnit.symbol))")
        }
    }

    @ViewBuilder
    private func field(_ column: SetColumns.Column) -> some View {
        switch column {
        case .load, .optionalLoad:
            numberField(
                column, text: \.load, placeholder: column == .optionalLoad ? "—" : loadUnitLabel,
                keyboard: .decimalPad, identifier: "weight", suffix: unitSuffix
            )
        case .signedLoad:
            HStack(spacing: 4) {
                Button(fields.assisted ? "−" : "+") {
                    fields.assisted.toggle()
                    queue()
                }
                .font(.body.bold().monospacedDigit())
                .frame(minWidth: 22, minHeight: 44)
                .accessibilityLabel(fields.assisted ? "Assisted load" : "Added load")
                .accessibilityHint("Switches between added and assisted load")
                .accessibilityIdentifier("load-sign-\(position)-\(index)")
                numberField(column, text: \.load, placeholder: "0", keyboard: .decimalPad, identifier: "weight", suffix: unitSuffix)
            }
        case .reps, .wideReps:
            numberField(column, text: \.reps, placeholder: "—", keyboard: .numberPad, identifier: "reps", suffix: nil)
        case .time:
            numberField(column, text: \.time, placeholder: "0:00", keyboard: .numbersAndPunctuation, identifier: "time", suffix: nil)
        case .distance:
            HStack(spacing: 4) {
                numberField(column, text: \.distance, placeholder: "0", keyboard: .decimalPad, identifier: "distance", suffix: nil)
                Menu {
                    Picker("Distance unit", selection: Binding(
                        get: { fields.distanceUnit },
                        set: { fields.distanceUnit = $0; queue() }
                    )) {
                        ForEach(DistanceUnit.all, id: \.self) { Text($0.symbol).tag($0) }
                    }
                } label: {
                    Text(fields.distanceUnit.symbol).font(.caption.bold())
                        .frame(minWidth: 26, minHeight: 44)
                }
                .accessibilityLabel("Distance unit, \(fields.distanceUnit.symbol)")
                .accessibilityIdentifier("distance-unit-\(position)-\(index)")
            }
        }
    }

    /// The entered unit, shown only when it differs from the unit setting.
    private var unitSuffix: String? {
        fields.loadUnit == model.unit ? nil : fields.loadUnit.symbol
    }

    private func numberField(
        _ column: SetColumns.Column, text: WritableKeyPath<SetFields, String>, placeholder: String,
        keyboard: UIKeyboardType, identifier: String, suffix: String?
    ) -> some View {
        HStack(spacing: 2) {
            TextField(placeholder, text: Binding(
                get: { fields[keyPath: text] },
                set: { fields[keyPath: text] = $0; queue() }
            ))
            .keyboardType(keyboard).focused($focused, equals: column)
            .textFieldStyle(.roundedBorder).multilineTextAlignment(.center)
            .font(.body.monospacedDigit()).frame(minHeight: 44)
            .accessibilityLabel("\(accessibleTitle(column)), \(exercise.name), set \(index + 1)")
            .accessibilityIdentifier("\(identifier)-\(position)-\(index)")
            if let suffix {
                Text(suffix).font(.caption2).foregroundStyle(RookColor.secondary)
            }
        }
    }

    /// A smaller visible mark inside the 44 pt hit target; it grows with
    /// Dynamic Type up to the target size.
    private var markSize: CGFloat { min(scaledMark, 44) }

    private var completeButton: some View {
        Button {
            focused = nil
            Task {
                await model.commitSet(id: set.id, completed: !set.completed)
            }
        } label: {
            ZStack {
                Circle().fill(set.completed ? RookColor.accent : RookColor.track)
                if set.completed {
                    Image(systemName: "checkmark")
                        .resizable().scaledToFit().fontWeight(.bold)
                        .frame(width: markSize * 0.42, height: markSize * 0.42)
                        .foregroundStyle(RookColor.onAccent)
                }
            }
            .frame(width: markSize, height: markSize)
            .frame(minWidth: 44, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(set.completed ? "Unmark" : "Complete") \(exercise.name), set \(index + 1)")
        .accessibilityValue(completionValue)
        .accessibilityIdentifier("complete-\(position)-\(index)")
    }

    private func queue() {
        guard initialized else { return }
        model.queueEdit(SetEdit(id: set.id, measure: measure, fields: fields, baseline: stored))
    }
}
