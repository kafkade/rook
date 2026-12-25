import SwiftUI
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
                    exerciseHeader(exercise)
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

    /// Opens the exercise's page when it has counted work in this measure (spec 006, D2).
    @ViewBuilder
    private func exerciseHeader(_ exercise: WorkoutExercise) -> some View {
        if model.history(of: exercise.exerciseId, measure: exercise.measure) != nil {
            NavigationLink {
                ExerciseProgressView(exerciseID: exercise.exerciseId, measure: exercise.measure)
            } label: {
                HStack(spacing: 6) {
                    Text(exercise.name).multilineTextAlignment(.leading)
                    Image(systemName: "chevron.forward").imageScale(.small).accessibilityHidden(true)
                }
                .foregroundStyle(RookColor.accent)
                .frame(minHeight: 44, alignment: .leading)
                .contentShape(Rectangle())
            }
            .accessibilityHint("Shows this exercise's charts, records, and workouts")
            .accessibilityIdentifier("exercise-progress-\(exercise.exerciseId)")
        } else {
            Text(exercise.name).foregroundStyle(RookColor.secondary)
        }
    }
}

/// Progress: every exercise with counted work, each opening its own page (spec 006).
struct ProgressViewPage: View {
    @EnvironmentObject private var model: RookModel

    private struct Row: Identifiable {
        let history: ExerciseHistory
        let name: String
        var id: String { "\(history.exerciseId)-\(history.measure)" }
    }

    private var rows: [Row] {
        let histories = model.snapshot?.histories ?? []
        let names = Dictionary(
            (model.snapshot?.exercises ?? []).map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first }
        )
        let measures = Dictionary(grouping: histories, by: \.exerciseId)
        return histories.map { history in
            let name = names[history.exerciseId] ?? String(localized: "Exercise")
            // Name the measure only when one exercise has work in several.
            let several = (measures[history.exerciseId]?.count ?? 0) > 1
            return Row(history: history, name: several ? "\(name) · \(history.measure.title)" : name)
        }
        .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    var body: some View {
        List {
            if model.snapshot?.history.isEmpty == true {
                ContentUnavailableView(
                    "Progress needs a starting point", systemImage: "chart.xyaxis.line",
                    description: Text("Completed workouts will become your own comparison—not somebody else's benchmark.")
                ).listRowBackground(Color.clear)
            } else {
                Section {
                    total("Workouts", UInt64(model.snapshot?.history.count ?? 0))
                    total("Completed sets", (model.snapshot?.history ?? []).reduce(UInt64(0)) { $0 + UInt64($1.completedSets) })
                } header: {
                    Text("Your recorded work").foregroundStyle(RookColor.secondary)
                }.listRowBackground(RookColor.surface)
                exercises
            }
        }
        .rookList().navigationTitle("Progress")
    }

    private func total(_ title: LocalizedStringKey, _ value: UInt64) -> some View {
        LabeledContent { Text(String(value)).foregroundStyle(RookColor.secondary) } label: { Text(title) }
    }

    private var exercises: some View {
        Section {
            ForEach(rows) { row in
                NavigationLink {
                    ExerciseProgressView(exerciseID: row.history.exerciseId, measure: row.history.measure)
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(row.name)
                        Text(detail(row.history)).font(.footnote).foregroundStyle(RookColor.secondary).monospacedDigit()
                    }
                    .accessibilityElement(children: .combine)
                }
                .accessibilityIdentifier("progress-\(row.id)")
            }
        } header: {
            Text("Exercises").foregroundStyle(RookColor.secondary)
        } footer: {
            Text("Each exercise combines every routine that uses it, through renames and merges, separately for each measure it was logged with.")
                .foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
    }

    /// "4 workouts · Dec 23"
    private func detail(_ history: ExerciseHistory) -> String {
        let count = ChartText.workouts(history.sessions.count)
        guard let last = history.sessions.last else { return count }
        return "\(count) · \(ChartText.day(RookNumber.date(last.startedMs)))"
    }
}
