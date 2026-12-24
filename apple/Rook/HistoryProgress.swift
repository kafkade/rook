import SwiftUI
import Charts
import RookKit

struct HistoryView: View {
    @EnvironmentObject private var model: RookModel
    @State private var deleting: Workout?

    var body: some View {
        List {
            if model.snapshot?.history.isEmpty == true {
                ContentUnavailableView(
                    "Your story starts with a session", systemImage: "clock.arrow.circlepath",
                    description: Text("Finish a workout to keep its sets, weights, and repetitions here.")
                ).listRowBackground(Color.clear)
            }
            ForEach(model.snapshot?.history ?? [], id: \.id) { workout in
                NavigationLink {
                    WorkoutHistoryDetail(workout: workout)
                } label: {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(workout.routineName).font(.headline)
                        Text(RookNumber.date(workout.startedMs), format: .dateTime.month(.abbreviated).day().year())
                            .font(.subheadline).foregroundStyle(RookColor.secondary)
                        Text(workout.volumeKg > 0
                             ? "\(workout.completedSets) sets · \(RookNumber.weight(workout.volumeKg, unit: model.unit)) \(model.unitLabel) volume"
                             : "\(workout.completedSets) sets")
                            .font(.subheadline.monospacedDigit())
                    }.padding(.vertical, 6)
                }
                .listRowBackground(RookColor.surface)
                .swipeActions {
                    Button("Delete", systemImage: "trash", role: .destructive) { deleting = workout }
                }
            }
        }
        .rookList().navigationTitle("History")
        .alert("Delete this workout?", isPresented: Binding(
            get: { deleting != nil }, set: { if !$0 { deleting = nil } }
        )) {
            Button("Cancel", role: .cancel) { deleting = nil }
            Button("Delete workout", role: .destructive) {
                if let workout = deleting { Task { _ = await model.perform(.deleteWorkout(workout.id)) } }
                deleting = nil
            }
        } message: { Text("This removes the completed session from this device. Your routines remain. Backups you made earlier still include it.") }
    }
}

struct WorkoutHistoryDetail: View {
    @EnvironmentObject private var model: RookModel
    let workout: Workout
    @State private var saving: RoutineFromWorkout?
    @State private var savedRoutine: String?
    @State private var editing: OpenHistoryEdit?

    /// The workout as currently stored, so a saved edit shows right away.
    private var shown: Workout { model.snapshot?.history.first { $0.id == workout.id } ?? workout }

    var body: some View {
        List {
            Section {
                LabeledContent("Started", value: RookNumber.date(shown.startedMs).formatted(date: .abbreviated, time: .shortened))
                if let end = shown.finishedMs {
                    LabeledContent("Duration", value: RookNumber.clock(shown.activeSeconds(at: RookNumber.date(end))))
                    if shown.pausedSeconds >= 1 {
                        LabeledContent("Paused", value: RookNumber.clock(shown.pausedSeconds))
                    }
                }
                if let edited = shown.editedMs {
                    LabeledContent("Edited", value: RookNumber.date(edited).formatted(date: .abbreviated, time: .shortened))
                        .accessibilityIdentifier("history-edited")
                }
                LabeledContent("Completed sets", value: String(shown.completedSets))
                LabeledContent("Working volume", value: "\(RookNumber.weight(shown.volumeKg, unit: model.unit)) \(model.unitLabel)")
                if let note = shown.note {
                    Label(note, systemImage: "note.text").font(.footnote).foregroundStyle(RookColor.secondary)
                }
            } footer: {
                Text("Working volume counts weight × reps sets and leaves out warm-ups.")
                    .foregroundStyle(RookColor.secondary)
            }.listRowBackground(RookColor.surface)
            ForEach(shown.exercises, id: \.id) { exercise in
                Section {
                    if let note = exercise.note {
                        Label(note, systemImage: "note.text").font(.footnote).foregroundStyle(RookColor.secondary)
                    }
                    let completed = exercise.sets.enumerated().filter { $0.element.completed }
                    if completed.isEmpty {
                        Text("No sets completed").foregroundStyle(RookColor.secondary)
                    }
                    ForEach(completed, id: \.element.id) { index, set in
                        VStack(alignment: .leading, spacing: 2) {
                            LabeledContent(
                                "Set \(index + 1)",
                                value: set.summary(exercise.measure, fallbackUnit: model.unit)
                            ).monospacedDigit()
                            if let details = set.details() {
                                Text(details).font(.footnote).foregroundStyle(RookColor.secondary)
                            }
                            if let note = set.note {
                                Text(note).font(.footnote).foregroundStyle(RookColor.secondary)
                            }
                            // Records set when performed stay marked (spec 005, D4).
                            RecordLine(kinds: set.records)
                        }
                        .accessibilityElement(children: .combine)
                    }
                } header: {
                    Text(exercise.name).foregroundStyle(RookColor.secondary)
                }
                .listRowBackground(RookColor.surface)
            }
            Section {
                Text("Later routine changes don't rewrite this record. Edits you save here are marked Edited.")
                    .font(.footnote).foregroundStyle(RookColor.secondary)
            }.listRowBackground(Color.clear)
        }
        .rookList().navigationTitle(shown.routineName).navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button("Edit", systemImage: "pencil") {
                    Task { editing = await model.beginHistoryEdit(shown.id) }
                }
                .disabled(model.busy)
                .accessibilityIdentifier("edit-history-workout")
            }
            ToolbarItem(placement: .primaryAction) {
                Button("Save as routine", systemImage: "square.stack") {
                    saving = RoutineFromWorkout(workout: shown)
                }
                .disabled(model.busy)
                .accessibilityIdentifier("save-as-routine")
            }
        }
        .sheet(item: $editing) { open in
            HistoryEditor(open: open).rookPrivacyCover()
        }
        .sheet(item: $saving, onDismiss: {
            if let name = savedRoutine { model.routineSaved(name) }
            savedRoutine = nil
        }) { choice in
            SaveRoutineSheet(choice: choice) { savedRoutine = $0 }.rookPrivacyCover()
        }
    }
}

/// One Progress series: an exercise as performed with one measure, so records
/// logged before a measure change or merge are never mixed.
private struct ExerciseSeries: Identifiable {
    let exerciseID: String
    let measure: MeasureType
    let label: String
    var id: String { "\(exerciseID)|\(measure)" }
}

/// A measure's natural record per workout, over completed sets other than warm-ups.
private struct ProgressMetric: Hashable {
    enum Kind: Hashable { case topLoad, totalReps, bestReps, topAddedLoad, longestTime, longestDistance, timeOfLongest }
    let kind: Kind

    var title: String {
        switch kind {
        case .topLoad: String(localized: "Top weight")
        case .totalReps: String(localized: "Reps")
        case .bestReps: String(localized: "Best set")
        case .topAddedLoad: String(localized: "Added load")
        case .longestTime: String(localized: "Longest")
        case .longestDistance: String(localized: "Distance")
        case .timeOfLongest: String(localized: "Time")
        }
    }

    static func options(for measure: MeasureType) -> [ProgressMetric] {
        let kinds: [Kind] = switch measure {
        case .weightReps: [.topLoad, .totalReps]
        case .bodyweightReps: [.bestReps, .topAddedLoad]
        case .reps: [.bestReps, .totalReps]
        case .duration: [.longestTime]
        case .distance: [.longestDistance]
        case .distanceDuration: [.longestDistance, .timeOfLongest]
        }
        return kinds.map(ProgressMetric.init(kind:))
    }

    /// The record for one workout, or nil when it has none (assisted-only sessions have no added load).
    func value(_ sets: [WorkoutSet]) -> Double? {
        switch kind {
        case .topLoad: sets.map(\.weightKg).max()
        case .totalReps: sets.isEmpty ? nil : Double(sets.reduce(UInt64(0)) { $0 + UInt64($1.reps) })
        case .bestReps: sets.map { Double($0.reps) }.max()
        case .topAddedLoad: sets.map(\.weightKg).filter { $0 > 0 }.max()
        case .longestTime: sets.compactMap(\.seconds).max().map(Double.init)
        case .longestDistance: sets.compactMap(\.distanceM).max()
        case .timeOfLongest:
            sets.filter { $0.distanceM != nil }.max { ($0.distanceM ?? 0) < ($1.distanceM ?? 0) }?.seconds.map(Double.init)
        }
    }
}

private struct ProgressPoint: Identifiable {
    let id: String
    let date: Date
    let value: Double
}

struct ProgressViewPage: View {
    @EnvironmentObject private var model: RookModel
    @State private var selected = ""
    @State private var metricIndex = 0

    private var series: [ExerciseSeries] {
        var seen = Set<String>()
        var result: [ExerciseSeries] = []
        let catalog = Dictionary(
            (model.snapshot?.exercises ?? []).map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first }
        )
        for workout in model.snapshot?.history ?? [] {
            for exercise in workout.exercises {
                let item = ExerciseSeries(
                    exerciseID: exercise.exerciseId, measure: exercise.measure,
                    label: catalog[exercise.exerciseId] ?? exercise.name
                )
                if seen.insert(item.id).inserted { result.append(item) }
            }
        }
        let names = Dictionary(grouping: result, by: \.exerciseID)
        return result.map { item in
            // Name the measure only when one exercise has records in several.
            (names[item.exerciseID]?.count ?? 0) > 1
                ? ExerciseSeries(exerciseID: item.exerciseID, measure: item.measure, label: "\(item.label) · \(item.measure.title)")
                : item
        }
        .sorted { $0.label.localizedStandardCompare($1.label) == .orderedAscending }
    }

    private var current: ExerciseSeries? { series.first { $0.id == selected } }

    /// The selected series' records (spec 005), computed in Rust with the snapshot.
    private var records: SeriesRecords? {
        guard let current else { return nil }
        return model.snapshot?.records.first { $0.exerciseId == current.exerciseID && $0.measure == current.measure }
    }

    private var metrics: [ProgressMetric] { current.map { ProgressMetric.options(for: $0.measure) } ?? [] }

    private var metric: ProgressMetric? { metrics.indices.contains(metricIndex) ? metrics[metricIndex] : metrics.first }

    private var distanceUnit: DistanceUnit {
        model.snapshot?.exercises.first { $0.id == current?.exerciseID }?.defaultDistanceUnit ?? .km
    }

    private var points: [ProgressPoint] {
        guard let current, let metric else { return [] }
        return (model.snapshot?.history ?? []).reversed().compactMap { workout in
            // A merge can leave two rows for one exercise in a workout; count both.
            // Warm-ups never set a record (ADR 0005).
            let sets = workout.exercises
                .filter { $0.exerciseId == current.exerciseID && $0.measure == current.measure }
                .flatMap(\.sets)
                .filter { $0.completed && $0.kind != .warmup }
            guard let value = metric.value(sets) else { return nil }
            return ProgressPoint(id: workout.id, date: RookNumber.date(workout.startedMs), value: value)
        }
    }

    /// The value as shown, in the unit setting or the exercise's distance unit.
    private func shown(_ value: Double) -> Double {
        switch metric?.kind {
        case .topLoad, .topAddedLoad: displayLoad(weightKg: value, unit: model.unit)
        case .longestDistance: displayDistance(metres: value, unit: distanceUnit)
        case .longestTime, .timeOfLongest: value / 60
        default: value
        }
    }

    private func label(_ value: Double) -> String {
        switch metric?.kind {
        case .topLoad, .topAddedLoad: MeasureText.load(value, unit: model.unit)
        case .longestDistance: MeasureText.distance(value, unit: distanceUnit)
        case .longestTime, .timeOfLongest: MeasureText.time(UInt32(value))
        default: String(localized: "\(Int(value)) reps")
        }
    }

    private var axisLabel: String {
        switch metric?.kind {
        case .topLoad, .topAddedLoad: model.unitLabel
        case .longestDistance: distanceUnit.symbol
        case .longestTime, .timeOfLongest: String(localized: "Minutes")
        default: String(localized: "Reps")
        }
    }

    var body: some View {
        List {
            if model.snapshot?.history.isEmpty == true {
                ContentUnavailableView(
                    "Progress needs a starting point", systemImage: "chart.xyaxis.line",
                    description: Text("Completed workouts will become your own comparison—not somebody else's benchmark.")
                ).listRowBackground(Color.clear)
            } else {
                Section("Your recorded work") {
                    LabeledContent("Workouts", value: String(model.snapshot?.history.count ?? 0))
                    LabeledContent("Completed sets", value: String((model.snapshot?.history ?? []).reduce(UInt64(0)) { $0 + UInt64($1.completedSets) }))
                }.listRowBackground(RookColor.surface)
                Section {
                    Picker("Exercise", selection: $selected) {
                        Text("Choose an exercise").tag("")
                        ForEach(series) { exercise in Text(exercise.label).tag(exercise.id) }
                    }
                    if metrics.count > 1 {
                        Picker("Measure", selection: $metricIndex) {
                            ForEach(Array(metrics.enumerated()), id: \.offset) { index, metric in
                                Text(metric.title).tag(index)
                            }
                        }.pickerStyle(.segmented)
                    }
                    if !points.isEmpty {
                        Chart(points) { point in
                            if metric?.kind == .totalReps || metric?.kind == .bestReps {
                                BarMark(x: .value("Date", point.date), y: .value(axisLabel, shown(point.value)))
                                    .foregroundStyle(RookColor.accent)
                            } else {
                                LineMark(x: .value("Date", point.date), y: .value(axisLabel, shown(point.value)))
                                    .symbol(.circle).foregroundStyle(RookColor.accent)
                            }
                        }
                        .chartYScale(domain: .automatic(includesZero: true))
                        .chartYAxisLabel(axisLabel)
                        .frame(height: 220).padding(.vertical, 12)
                        .accessibilityLabel("\(metric?.title ?? "") per workout")
                        ForEach(points.reversed()) { point in
                            LabeledContent {
                                // The explicit secondary role: the system value gray measures 3.4:1 (spec 005 audit).
                                Text(label(point.value)).foregroundStyle(RookColor.secondary)
                            } label: {
                                Text(point.date, format: .dateTime.month(.abbreviated).day())
                            }.monospacedDigit()
                        }
                    } else if current != nil {
                        Text("No records for this measure yet.").foregroundStyle(RookColor.secondary)
                    }
                } header: {
                    Text("One mark at a time")
                } footer: {
                    Text("Series follow an exercise across routines, renames, and merges, separately for each measure it was logged with. Only completed sets other than warm-ups count.")
                        .foregroundStyle(RookColor.secondary)
                }
                .listRowBackground(RookColor.surface)
                if let records {
                    RecordsSection(series: records)
                }
            }
        }
        .rookList().navigationTitle("Progress")
        .onAppear { if selected.isEmpty { selected = series.first?.id ?? "" } }
        .onChange(of: selected) { _, _ in metricIndex = 0 }
        .onChange(of: series.map(\.id)) { _, ids in
            guard !ids.contains(selected) else { return }
            let followed = model.resolvedExerciseID(String(selected.split(separator: "|").first ?? ""))
            selected = ids.first { $0.hasPrefix(followed + "|") } ?? ids.first ?? ""
        }
    }
}
