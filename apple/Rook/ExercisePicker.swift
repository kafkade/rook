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
/// and filtering run in Rust. Your own exercises can be created, edited, and
/// archived here.
struct ExercisePicker: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    var excluding: Set<String> = []
    var allowsManagement = true
    /// Offered by an import: a new exercise is chosen now and created only when importing
    /// (spec 012), so nothing is written here.
    var onCreateForImport: (() -> Void)?
    let onSelect: (Exercise) -> Void
    @State private var query = ""
    @State private var muscle: Muscle?
    @State private var equipment: Equipment?
    @State private var editing: PickerEditor?

    private struct PickerEditor: Identifiable {
        let exercise: Exercise?
        let name: String
        var id: String { exercise?.id ?? "new:" + name }
    }

    private var catalog: [Exercise] {
        (model.snapshot?.exercises ?? []).filter { !excluding.contains($0.id) }
    }

    private var trimmedQuery: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Offer creation unless an active exercise already has this exact name.
    private var offersCreate: Bool {
        let wanted = trimmedQuery.split(whereSeparator: \.isWhitespace).joined(separator: " ").lowercased()
        return allowsManagement && !wanted.isEmpty && !catalog.contains {
            !$0.archived && $0.name.split(whereSeparator: \.isWhitespace).joined(separator: " ").lowercased() == wanted
        }
    }

    var body: some View {
        let outcome = Result {
            try searchExercises(exercises: catalog, query: query, muscle: muscle, equipment: equipment)
        }
        NavigationStack {
            List {
                if let onCreateForImport {
                    Section {
                        Button {
                            onCreateForImport()
                            dismiss()
                        } label: {
                            Label("Create new exercise", systemImage: "plus")
                        }
                        .accessibilityIdentifier("import-create-exercise")
                    } footer: {
                        Text("rook creates it with the name from the file when you import.")
                    }
                    .listRowBackground(RookColor.surface)
                }
                if allowsManagement {
                    Section {
                        Button {
                            editing = PickerEditor(exercise: nil, name: offersCreate ? trimmedQuery : "")
                        } label: {
                            Label(
                                offersCreate ? "Create “\(trimmedQuery)”" : "New exercise",
                                systemImage: "plus"
                            )
                        }
                        .accessibilityIdentifier("create-exercise")
                    } footer: {
                        Text("Set equipment and muscles next. Swipe your own exercises to edit or archive them.")
                    }
                    .listRowBackground(RookColor.surface)
                }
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
                        Text(allowsManagement
                             ? "No exercises match. Change the search or filters, or create your own."
                             : "No exercises match. Change the search or filters.")
                            .foregroundStyle(RookColor.secondary)
                    case .success(let exercises):
                        ForEach(exercises, id: \.id) { exercise in
                            row(exercise)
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
            .disabled(model.busy)
            .sheet(item: $editing) { editor in
                ExerciseEditor(exercise: editor.exercise, initialName: editor.name) { id in
                    guard let created = model.snapshot?.exercises.first(where: { $0.id == id }) else { return }
                    onSelect(created)
                    dismiss()
                }
                .rookPrivacyCover()
            }
        }
        .rookIssueLayer()
    }

    private func row(_ exercise: Exercise) -> some View {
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
        .foregroundStyle(.primary)
        .accessibilityIdentifier("exercise-option-\(exercise.id)")
        .swipeActions(edge: .trailing) {
            if allowsManagement && !exercise.bundled {
                Button("Archive") {
                    Task { await model.perform(.setExerciseArchived(exercise.id, true)) }
                }
                .tint(RookColor.secondary)
                Button("Edit") { editing = PickerEditor(exercise: exercise, name: exercise.name) }
                    .tint(RookColor.accent)
            }
        }
        .contextMenu {
            if allowsManagement && !exercise.bundled {
                Button("Edit", systemImage: "pencil") { editing = PickerEditor(exercise: exercise, name: exercise.name) }
                Button("Archive", systemImage: "archivebox") {
                    Task { await model.perform(.setExerciseArchived(exercise.id, true)) }
                }
            }
        }
    }

    private func detail(_ exercise: Exercise) -> String {
        var parts: [String] = []
        if exercise.measure != .weightReps { parts.append(exercise.measure.title) }
        if let equipment = exercise.equipment { parts.append(equipment.title) }
        if !exercise.primaryMuscles.isEmpty {
            parts.append(exercise.primaryMuscles.map(\.title).formatted(.list(type: .and)))
        }
        if !exercise.bundled { parts.append(String(localized: "Your exercise")) }
        return parts.joined(separator: " · ")
    }
}
