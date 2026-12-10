import SwiftUI
import RookKit

private struct ExerciseForm: Identifiable {
    let id = UUID()
    var storedID: String?
    var exerciseID: String?
    /// The catalog name when this row was linked; an unchanged name follows renames and merges.
    var boundName: String?
    var name = ""
    var sets = 3
    var reps = "8"
    var weight = "0"
    var rest = 90
    /// Set once the user changes the rest stepper; picks then keep their value.
    var restEdited = false
    var originalWeightKg: Double?
    var initialWeight = "0"
    var time = "1:00"
    var distance = "1"
    var distanceUnit: DistanceUnit = .km
    /// The measure the target fields were filled for.
    var targetsMeasure: MeasureType = .weightReps
    /// Targets set aside while a name edit shows another measure, restored if
    /// the edit is reverted; cleared when the link or catalog changes.
    var stashedTargets: [MeasureType: TargetFields] = [:]

    struct TargetFields {
        var reps: String
        var weight: String
        var originalWeightKg: Double?
        var initialWeight: String
        var time: String
        var distance: String
        var distanceUnit: DistanceUnit
    }

    var targets: TargetFields {
        get {
            TargetFields(
                reps: reps, weight: weight, originalWeightKg: originalWeightKg, initialWeight: initialWeight,
                time: time, distance: distance, distanceUnit: distanceUnit
            )
        }
        set {
            (reps, weight, originalWeightKg, initialWeight) = (newValue.reps, newValue.weight, newValue.originalWeightKg, newValue.initialWeight)
            (time, distance, distanceUnit) = (newValue.time, newValue.distance, newValue.distanceUnit)
        }
    }
}

struct RoutineEditor: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let routine: Routine?
    let unit: WeightUnit
    @State private var name: String
    @State private var exercises: [ExerciseForm]
    @State private var saveError: String?
    @State private var picking: ExerciseForm.ID?

    init(routine: Routine?, unit: WeightUnit) {
        self.routine = routine
        self.unit = unit
        _name = State(initialValue: routine?.name ?? "")
        _exercises = State(initialValue: routine?.exercises.map { plan in
            let weight = RookNumber.weight(plan.weightKg, unit: unit)
            return ExerciseForm(
                storedID: plan.id, exerciseID: plan.exerciseId, boundName: plan.name, name: plan.name,
                sets: Int(plan.sets),
                reps: String(plan.reps), weight: weight, rest: Int(plan.restSeconds),
                originalWeightKg: plan.weightKg, initialWeight: weight,
                time: plan.targetSeconds.map { formatDuration(seconds: $0) } ?? "1:00",
                distance: plan.targetDistance.map(MeasureText.number) ?? "1",
                distanceUnit: plan.distanceUnit ?? .km,
                targetsMeasure: plan.measure
            )
        } ?? [ExerciseForm()])
    }

    var body: some View {
        Form {
            Section("Routine") {
                TextField("Routine name", text: $name)
                    .textInputAutocapitalization(.sentences)
                    .accessibilityIdentifier("routine-name")
            }.listRowBackground(RookColor.surface)
            ForEach($exercises) { $exercise in
                exerciseSection($exercise)
            }
            Section {
                Button("Add exercise", systemImage: "plus") { exercises.append(ExerciseForm()) }
                    .disabled(exercises.count >= 50)
            }.listRowBackground(RookColor.surface)
        }
        .rookList().navigationTitle(routine == nil ? "New routine" : "Edit routine")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) {
                Button("Cancel") { dismiss() }.disabled(model.busy)
            }
            ToolbarItem(placement: .confirmationAction) {
                Button("Save") { Task { await save() } }
                    .disabled(model.busy).accessibilityIdentifier("save-routine")
            }
        }
        .interactiveDismissDisabled(model.busy)
        .sheet(isPresented: Binding(get: { picking != nil }, set: { if !$0 { picking = nil } })) {
            ExercisePicker { selected in
                guard let index = exercises.firstIndex(where: { $0.id == picking }) else { return }
                exercises[index].exerciseID = selected.id
                // A new entry follows the picked exercise's remembered rest (or the
                // default) until the user sets the rest themselves.
                if exercises[index].storedID == nil, !exercises[index].restEdited {
                    let remembered = model.snapshot?.restDefaults.first { $0.exerciseId == selected.id }
                    exercises[index].rest = remembered.map { Int($0.seconds) } ?? 90
                }
                exercises[index].boundName = selected.name
                exercises[index].name = selected.name
                exercises[index].stashedTargets = [:]
                prepareTargets(at: index, for: selected)
            }
            .rookPrivacyCover()
        }
        .onAppear {
            // Targets written for another measure show that measure's defaults.
            for index in exercises.indices { syncTargets(at: index) }
        }
        .onChange(of: catalogNames) { _, _ in reconcile() }
        .onChange(of: catalogMeasures) { _, _ in reconcile() }
        .onChange(of: exercises.map(\.name)) { _, _ in
            // Typing a new name shows weight × reps; its fields start from that measure's defaults.
            for index in exercises.indices { syncTargets(at: index) }
        }
        .onChange(of: model.mergeRedirects) { _, _ in reconcile() }
        .alert("Routine not saved", isPresented: Binding(
            get: { saveError != nil }, set: { if !$0 { saveError = nil } }
        )) { Button("OK") { saveError = nil } } message: { Text(saveError ?? "") }
    }

    private func exerciseSection(_ exercise: Binding<ExerciseForm>) -> some View {
        Section {
            TextField("Exercise name", text: exercise.name)
                .textInputAutocapitalization(.sentences)
                .accessibilityIdentifier("exercise-name")
            if let linked = linkedExercise(exercise.wrappedValue), linked.archived {
                Label(
                    linked.bundled
                        ? "Retired from the library. It stays here; choose another exercise for new routines."
                        : "Archived. Restore it in Settings › Exercises to choose it again.",
                    systemImage: "archivebox"
                )
                .font(.footnote).foregroundStyle(RookColor.secondary)
            }
            Button("Choose from library", systemImage: "books.vertical") { picking = exercise.wrappedValue.id }
                .accessibilityHint("Search the starter library and your exercises")
                .accessibilityIdentifier("choose-exercise")
            Stepper("Sets: \(exercise.wrappedValue.sets)", value: exercise.sets, in: 1...100)
            targetFields(exercise)
            Stepper(
                "Rest: \(exercise.wrappedValue.rest) sec",
                value: Binding(
                    get: { exercise.wrappedValue.rest },
                    set: { exercise.wrappedValue.rest = $0; exercise.wrappedValue.restEdited = true }
                ),
                in: 0...3600, step: 15
            )
            if exercises.count > 1 {
                Button("Remove exercise", role: .destructive) {
                    exercises.removeAll { $0.id == exercise.wrappedValue.id }
                }
            }
        } header: {
            Text(exercise.wrappedValue.name.isEmpty ? "Exercise" : exercise.wrappedValue.name)
        } footer: {
            Text("Measured as \(measure(of: exercise.wrappedValue).title.lowercased()). Your last completed sets prefill the next session.")
        }
        .listRowBackground(RookColor.surface)
    }

    /// Target fields for the measure the row shows; separate so the section's
    /// view builder stays small enough for the type checker on CI's Xcode.
    @ViewBuilder
    private func targetFields(_ exercise: Binding<ExerciseForm>) -> some View {
        let measure = self.measure(of: exercise.wrappedValue)
        if measure.usesReps {
            HStack {
                Text("Target reps")
                Spacer()
                TextField("Reps", text: exercise.reps)
                    .keyboardType(.numberPad).multilineTextAlignment(.trailing)
                    .accessibilityLabel("Target repetitions for \(exercise.wrappedValue.name)")
                    .accessibilityIdentifier("target-reps")
            }
        }
        if measure.usesTime {
            HStack {
                Text("Target time")
                Spacer()
                TextField("m:ss", text: exercise.time)
                    .keyboardType(.numbersAndPunctuation).multilineTextAlignment(.trailing)
                    .accessibilityLabel("Target time for \(exercise.wrappedValue.name), minutes and seconds")
                    .accessibilityIdentifier("target-time")
            }
        }
        if measure.usesDistance {
            HStack {
                Text("Target distance")
                Spacer()
                TextField("Distance", text: exercise.distance)
                    .keyboardType(.decimalPad).multilineTextAlignment(.trailing)
                    .accessibilityLabel("Target distance for \(exercise.wrappedValue.name)")
                Picker("Unit", selection: exercise.distanceUnit) {
                    ForEach(DistanceUnit.all, id: \.self) { Text($0.symbol).tag($0) }
                }
                .labelsHidden()
                .accessibilityLabel("Distance unit for \(exercise.wrappedValue.name)")
            }
        }
        if measure.usesLoad {
            HStack {
                Text(loadTitle(measure))
                Spacer()
                TextField(measure.loadIsOptional ? "None" : "Weight", text: exercise.weight)
                    .keyboardType(.decimalPad).multilineTextAlignment(.trailing)
                    .accessibilityLabel("\(loadTitle(measure)) for \(exercise.wrappedValue.name)")
            }
        }
    }

    private var catalogNames: [String: String] {
        Dictionary((model.snapshot?.exercises ?? []).map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first })
    }

    private var catalogMeasures: [String: MeasureType] {
        Dictionary((model.snapshot?.exercises ?? []).map { ($0.id, $0.measure) }, uniquingKeysWith: { first, _ in first })
    }

    /// The linked exercise's measure while its name is unchanged; typed names are
    /// weight × reps until saved (Rust applies the real measure's defaults).
    private func measure(of form: ExerciseForm) -> MeasureType {
        guard let linked = linkedExercise(form), form.name == form.boundName else { return .weightReps }
        return linked.measure
    }

    private func loadTitle(_ measure: MeasureType) -> String {
        switch measure {
        case .bodyweightReps: String(localized: "Added load (\(unit.symbol))")
        case .duration, .distance: String(localized: "Added load (\(unit.symbol), optional)")
        default: String(localized: "Starting weight (\(unit.symbol))")
        }
    }

    /// Fills defaults when a newly chosen exercise has another measure than the
    /// targets on the row.
    private func prepareTargets(at index: Int, for exercise: Exercise) {
        resetTargets(at: index, measure: exercise.measure, distanceUnit: exercise.defaultDistanceUnit)
    }

    /// Keeps the target fields' provenance equal to the measure the row shows.
    private func syncTargets(at index: Int) {
        let form = exercises[index]
        resetTargets(at: index, measure: measure(of: form), distanceUnit: linkedExercise(form)?.defaultDistanceUnit ?? .km)
    }

    private func resetTargets(at index: Int, measure: MeasureType, distanceUnit: DistanceUnit) {
        let current = exercises[index].targetsMeasure
        guard current != measure else { return }
        exercises[index].stashedTargets[current] = exercises[index].targets
        exercises[index].targetsMeasure = measure
        if let stashed = exercises[index].stashedTargets[measure] {
            exercises[index].targets = stashed
            return
        }
        exercises[index].reps = measure == .reps ? "10" : "8"
        exercises[index].weight = measure.loadIsOptional ? "" : "0"
        exercises[index].originalWeightKg = nil
        exercises[index].time = measure == .distanceDuration ? "10:00" : "1:00"
        exercises[index].distanceUnit = distanceUnit
        exercises[index].distance = [.m, .yd].contains(distanceUnit) ? "100" : "1"
    }

    private func linkedExercise(_ form: ExerciseForm) -> Exercise? {
        guard let id = form.exerciseID else { return nil }
        return model.snapshot?.exercises.first { $0.id == id }
    }

    /// Keeps unsaved rows linked after exercises are renamed, merged, or change
    /// measure elsewhere: untouched rows follow the new name and get the new
    /// measure's default targets; edited text stays and relinks on save.
    private func reconcile() {
        let names = catalogNames
        for index in exercises.indices {
            guard let id = exercises[index].exerciseID else { continue }
            let resolved = model.resolvedExerciseID(id)
            guard let name = names[resolved] else { continue }
            let untouched = exercises[index].name == exercises[index].boundName
            exercises[index].exerciseID = resolved
            if untouched { exercises[index].name = name }
            exercises[index].boundName = name
            // A rename, merge, or measure change needs fresh defaults, not a stashed draft.
            exercises[index].stashedTargets = [:]
            syncTargets(at: index)
        }
    }

    private func save() async {
        do {
            let drafts = try exercises.map { exercise -> ExerciseDraft in
                let measure = measure(of: exercise)
                var weight = 0.0
                let loadText = exercise.weight.trimmingCharacters(in: .whitespaces)
                if !measure.usesLoad || (measure.loadIsOptional && loadText.isEmpty) {
                    weight = 0
                } else if exercise.weight == exercise.initialWeight, let original = exercise.originalWeightKg {
                    weight = original
                } else {
                    weight = try canonicalWeight(weight: RookNumber.parse(loadText), unit: unit)
                }
                return ExerciseDraft(
                    id: exercise.storedID, exerciseId: exercise.exerciseID, name: exercise.name,
                    sets: UInt32(exercise.sets),
                    reps: measure.usesReps ? try RookNumber.reps(exercise.reps) : 0,
                    // Targets written for another measure are sent without one, so Rust uses defaults.
                    weightKg: weight, restSeconds: UInt32(exercise.rest),
                    measure: exercise.targetsMeasure == measure ? measure : nil,
                    targetSeconds: measure.usesTime ? try parseDuration(text: exercise.time) : nil,
                    targetDistance: measure.usesDistance ? try RookNumber.parse(exercise.distance) : nil,
                    distanceUnit: measure.usesDistance ? exercise.distanceUnit : nil
                )
            }
            if await model.perform(.saveRoutine(routine?.id, name, drafts)) { dismiss() }
        } catch { saveError = error.localizedDescription }
    }
}
