import SwiftUI
import RookKit

/// A finished workout to save as a routine; `offered` when rook suggested it
/// right after finishing a workout started empty.
struct RoutineFromWorkout: Identifiable {
    let workout: Workout
    var offered = false
    var id: String { workout.id }
}

/// Names a new routine built from a finished workout's completed sets. The
/// workout's record is only read, never changed.
struct SaveRoutineSheet: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let choice: RoutineFromWorkout
    let saved: (String) -> Void
    @State private var name: String
    @State private var error: String?
    @State private var saving = false
    @FocusState private var focused: Bool

    init(choice: RoutineFromWorkout, saved: @escaping (String) -> Void) {
        self.choice = choice
        self.saved = saved
        _name = State(initialValue: choice.workout.routineName)
    }

    private var exercises: [WorkoutExercise] {
        choice.workout.exercises.filter { $0.sets.contains(where: \.completed) }
    }

    private var trimmed: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Routine name", text: $name)
                        .focused($focused).submitLabel(.done)
                        .onSubmit { Task { await save() } }
                        .accessibilityIdentifier("save-routine-name")
                } footer: {
                    if let error {
                        Text(error).foregroundStyle(.red)
                    }
                }
                .listRowBackground(RookColor.surface)
                Section {
                    ForEach(exercises, id: \.id) { exercise in
                        LabeledContent(exercise.name) {
                            Text("^[\(setCount(exercise)) set](inflect: true)")
                        }
                        .monospacedDigit()
                    }
                } header: {
                    Text("Exercises")
                } footer: {
                    Text("Uses the sets you completed, warm-ups included, with the first working set as the target. Like any routine, its workouts start from your latest values for each exercise. This workout stays exactly as it was recorded.")
                }
                .listRowBackground(RookColor.surface)
            }
            .rookList()
            .navigationTitle(choice.offered ? "Save as a routine?" : "Save as routine")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(choice.offered ? "Not now" : "Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }
                        .disabled(trimmed.isEmpty || model.busy || saving)
                        .accessibilityIdentifier("save-workout-routine")
                }
            }
            .disabled(model.busy || saving)
            .interactiveDismissDisabled(saving)
            .onAppear { focused = true }
        }
        .rookIssueLayer()
    }

    /// Matches Rust: every completed set, warm-ups included.
    private func setCount(_ exercise: WorkoutExercise) -> Int {
        exercise.sets.filter(\.completed).count
    }

    private func save() async {
        guard !trimmed.isEmpty, !saving else { return }
        saving = true
        error = await model.saveAsRoutine(choice.workout, name: trimmed)
        saving = false
        if error == nil {
            saved(trimmed)
            dismiss()
        }
    }
}
