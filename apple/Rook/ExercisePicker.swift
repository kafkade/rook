import SwiftUI
import RookKit

extension Muscle {
    static let all: [Muscle] = [
        .chest, .upperBack, .lats, .lowerBack, .traps, .frontDelts, .sideDelts, .rearDelts,
        .biceps, .triceps, .forearms, .abs, .obliques, .glutes, .quads, .hamstrings,
        .adductors, .abductors, .calves, .neck
    ]

    var title: String {
        switch self {
        case .chest: String(localized: "Chest")
        case .upperBack: String(localized: "Upper back")
        case .lats: String(localized: "Lats")
        case .lowerBack: String(localized: "Lower back")
        case .traps: String(localized: "Traps")
        case .frontDelts: String(localized: "Front delts")
        case .sideDelts: String(localized: "Side delts")
        case .rearDelts: String(localized: "Rear delts")
        case .biceps: String(localized: "Biceps")
        case .triceps: String(localized: "Triceps")
        case .forearms: String(localized: "Forearms")
        case .abs: String(localized: "Abs")
        case .obliques: String(localized: "Obliques")
        case .glutes: String(localized: "Glutes")
        case .quads: String(localized: "Quads")
        case .hamstrings: String(localized: "Hamstrings")
        case .adductors: String(localized: "Adductors")
        case .abductors: String(localized: "Abductors")
        case .calves: String(localized: "Calves")
        case .neck: String(localized: "Neck")
        }
    }
}

extension Equipment {
    static let all: [Equipment] = [
        .barbell, .dumbbell, .kettlebell, .machine, .cable, .smithMachine, .bodyweight, .band, .other
    ]

    var title: String {
        switch self {
        case .barbell: String(localized: "Barbell")
        case .dumbbell: String(localized: "Dumbbell")
        case .kettlebell: String(localized: "Kettlebell")
        case .machine: String(localized: "Machine")
        case .cable: String(localized: "Cable")
        case .smithMachine: String(localized: "Smith machine")
        case .bodyweight: String(localized: "Bodyweight")
        case .band: String(localized: "Band")
        case .other: String(localized: "Other")
        }
    }
}

/// Searches the bundled starter library and the user's exercises; matching
/// and filtering run in Rust.
struct ExercisePicker: View {
    @Environment(\.dismiss) private var dismiss
    let catalog: [Exercise]
    let onSelect: (Exercise) -> Void
    @State private var query = ""
    @State private var muscle: Muscle?
    @State private var equipment: Equipment?

    var body: some View {
        let outcome = Result {
            try searchExercises(exercises: catalog, query: query, muscle: muscle, equipment: equipment)
        }
        NavigationStack {
            List {
                Section {
                    Picker("Muscle", selection: $muscle) {
                        Text("Any muscle").tag(Muscle?.none)
                        ForEach(Muscle.all, id: \.self) { Text($0.title).tag(Muscle?.some($0)) }
                    }
                    .accessibilityIdentifier("muscle-filter")
                    Picker("Equipment", selection: $equipment) {
                        Text("Any equipment").tag(Equipment?.none)
                        ForEach(Equipment.all, id: \.self) { Text($0.title).tag(Equipment?.some($0)) }
                    }
                    .accessibilityIdentifier("equipment-filter")
                } footer: {
                    Text("Muscle filters match the primary muscles worked.")
                }
                .listRowBackground(RookColor.surface)
                Section {
                    switch outcome {
                    case .success(let exercises) where exercises.isEmpty:
                        Text("No exercises match. Change the search or filters, or type a name in the routine to create your own.")
                            .foregroundStyle(RookColor.secondary)
                    case .success(let exercises):
                        ForEach(exercises, id: \.id) { exercise in
                            Button {
                                onSelect(exercise)
                                dismiss()
                            } label: {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(exercise.name).foregroundStyle(.primary)
                                    Text(detail(exercise)).font(.footnote)
                                        .foregroundStyle(RookColor.secondary)
                                }
                            }
                            .accessibilityIdentifier("exercise-option-\(exercise.id)")
                        }
                    case .failure(let error):
                        Text(error.localizedDescription).foregroundStyle(RookColor.secondary)
                    }
                }
                .listRowBackground(RookColor.surface)
            }
            .rookList()
            .searchable(
                text: $query, placement: .navigationBarDrawer(displayMode: .always),
                prompt: "Search names and aliases"
            )
            .navigationTitle("Choose exercise").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
            }
        }
    }

    private func detail(_ exercise: Exercise) -> String {
        var parts: [String] = []
        if let equipment = exercise.equipment { parts.append(equipment.title) }
        if !exercise.primaryMuscles.isEmpty {
            parts.append(exercise.primaryMuscles.map(\.title).formatted(.list(type: .and)))
        }
        if !exercise.bundled { parts.append(String(localized: "Your exercise")) }
        return parts.joined(separator: " · ")
    }
}
