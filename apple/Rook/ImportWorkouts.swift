import SwiftUI
import UniformTypeIdentifiers
import RookKit

/// Import workouts from a Strong or Hevy file (spec 012, spec 014, contracts/import-screen.md):
/// choose a file, review what rook found, and import. Nothing is written before **Import**; the
/// file stays in memory only.
struct ImportWorkoutsView: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    @State private var choosing = false
    @State private var working = false
    @State private var previewed: PreviewedImport?
    @State private var unit: CsvUnit?
    @State private var targets: [String: TargetChoice] = [:]
    @State private var imported: ImportedCounts?
    @State private var picking: PickingName?

    var body: some View {
        Form {
            if let previewed {
                ImportPreviewSections(
                    preview: previewed.preview,
                    unit: unitBinding,
                    working: working,
                    pick: { picking = PickingName(name: $0) },
                    importAction: { Task { await runImport(previewed) } }
                )
            } else {
                Section {
                    Text("Import the CSV file Strong or Hevy exports. rook shows what it found before saving anything, and you can remove an import later.")
                    Text("**Strong:** Profile › Settings › Export Workouts")
                        .foregroundStyle(RookColor.secondary)
                    Text("**Hevy:** Profile › Settings › Export & Import Data › Export Data › Export Workouts")
                        .foregroundStyle(RookColor.secondary)
                    Button("Choose file", systemImage: "doc") { choose() }
                        .accessibilityIdentifier("import-choose")
                    if working {
                        ProgressView("Reading file…")
                    }
                } footer: {
                    Text("Your workouts are added to what's already in rook. Nothing is replaced.")
                        .foregroundStyle(RookColor.secondary)
                }.listRowBackground(RookColor.surface)
            }
        }
        .rookList().navigationTitle("Import workouts").navigationBarTitleDisplayMode(.inline)
        .disabled(working || model.busy)
        .navigationBarBackButtonHidden(previewed != nil)
        .toolbar {
            if previewed != nil {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { previewed = nil; targets = [:]; unit = nil }
                        .accessibilityIdentifier("import-cancel")
                }
            }
        }
        .fileImporter(
            isPresented: $choosing,
            allowedContentTypes: [.commaSeparatedText, .plainText, .data]
        ) { result in
            switch result {
            case .success(let url): Task { await read(url) }
            case .failure(let error): model.report(error)
            }
        }
        .sheet(item: $picking) { picking in
            ExercisePicker(
                allowsManagement: false,
                onCreateForImport: { choose(.create, for: picking.name) }
            ) { exercise in
                choose(.existing(exerciseId: exercise.id), for: picking.name)
            }
        }
        .alert(
            "Import complete",
            isPresented: Binding(get: { imported != nil }, set: { if !$0 { imported = nil; dismiss() } })
        ) {
            Button("OK") { imported = nil; dismiss() }
        } message: {
            if let imported {
                Text("Imported \(imported.workouts) workouts and \(imported.sets) sets.")
            }
        }
    }

    private var defaultUnit: CsvUnit { model.unit == .lb ? .pounds : .kilograms }

    private var unitBinding: Binding<CsvUnit> {
        Binding(
            get: { unit ?? defaultUnit },
            set: { newValue in
                unit = newValue
                if let file = previewed?.file { Task { await preview(file) } }
            }
        )
    }

    private var choices: ImportChoices {
        ImportChoices(
            unit: unit ?? defaultUnit,
            targets: targets.map { ImportTarget(name: $0.key, choice: $0.value) }
                .sorted { $0.name < $1.name }
        )
    }

    /// Applies the lifter's choice for every row of `name` and previews again.
    private func choose(_ choice: TargetChoice, for name: String) {
        targets[name] = choice
        if let file = previewed?.file { Task { await preview(file) } }
    }

    private func choose() {
        #if DEBUG
        if let path = ProcessInfo.processInfo.environment["ROOK_TEST_IMPORT_FILE"] {
            Task { await read(URL(fileURLWithPath: path)) }
            return
        }
        #endif
        choosing = true
    }

    private func read(_ url: URL) async {
        working = true
        defer { working = false }
        do {
            let file = try await model.readImportFile(url)
            await preview(file)
        } catch {
            model.report(error)
        }
    }

    private func preview(_ file: Data) async {
        working = true
        defer { working = false }
        do {
            previewed = try await model.previewImport(file, choices: choices)
        } catch RookError.ImportRefused(let message) {
            model.issue = RookIssue(title: "rook can't import this file", message: message)
        } catch {
            model.report(error)
        }
    }

    private func runImport(_ previewed: PreviewedImport) async {
        working = true
        defer { working = false }
        switch await model.importWorkouts(previewed) {
        case .imported(let counts): imported = counts
        case .changed:
            model.issue = RookIssue(
                title: "Your library changed",
                message: "rook updated the preview. Review it and import again."
            )
            await preview(previewed.file)
        case .failed: break
        }
    }
}

/// Counts with Foundation's automatic grammar agreement ("1 workout", "2 workouts").
enum Counted {
    static func text(_ inflected: AttributedString) -> String {
        String(inflected.characters)
    }
}

private struct PickingName: Identifiable {
    let name: String
    var id: String { name }
}

/// The preview's sections (contracts/import-screen.md, "Preview").
private struct ImportPreviewSections: View {
    let preview: ImportPreview
    @Binding var unit: CsvUnit
    let working: Bool
    let pick: (String) -> Void
    let importAction: () -> Void

    var body: some View {
        summary
        units
        exercises
        if preview.issueTotal > 0 || !preview.unknownColumns.isEmpty { problems }
        Section {
            Button(importTitle) { importAction() }
                .disabled(!canImport)
                .accessibilityIdentifier("import-confirm")
            if working {
                ProgressView("Importing…")
            }
        } footer: {
            Text("Imported workouts appear in History. You can remove this import from Imported history.")
                .foregroundStyle(RookColor.secondary)
        }.listRowBackground(RookColor.surface)
    }

    private var canImport: Bool {
        preview.newWorkouts > 0 && preview.matches.allSatisfy(\.fits)
    }

    private var importTitle: String {
        Counted.text(AttributedString(localized: "Import ^[\(preview.newWorkouts) workout](inflect: true)"))
    }

    private var summary: some View {
        Section {
            LabeledContent("From", value: preview.source.appName)
                .accessibilityIdentifier("import-source")
            LabeledContent("To add", value: Counted.text(AttributedString(
                localized: "^[\(preview.newWorkouts) workout](inflect: true), ^[\(preview.newSets) set](inflect: true)"
            )))
                .accessibilityIdentifier("import-summary")
            if let first = preview.firstMs, let last = preview.lastMs {
                LabeledContent("Dates", value: Self.range(first, last))
            }
            if preview.alreadyImported > 0 {
                LabeledContent("Already imported", value: "\(preview.alreadyImported)")
                    .accessibilityIdentifier("import-already")
            }
            if preview.otherSource > 0 {
                NavigationLink {
                    OtherSourceWorkoutsView(workouts: preview.otherSourceWorkouts, source: preview.source)
                } label: {
                    LabeledContent(
                        "Already imported from \(preview.source.otherAppName)",
                        value: "\(preview.otherSource)"
                    )
                }
                .accessibilityIdentifier("import-other-source")
            }
            if preview.changed > 0 {
                NavigationLink {
                    ChangedWorkoutsView(workouts: preview.changedWorkouts, source: preview.source)
                } label: {
                    LabeledContent("Changed since import, not updated", value: "\(preview.changed)")
                }
            }
            if preview.rejectedWorkouts > 0 {
                LabeledContent("Can't be imported", value: "\(preview.rejectedWorkouts)")
            }
        } header: {
            Text("Found").foregroundStyle(RookColor.secondary)
        }.listRowBackground(RookColor.surface)
    }

    @ViewBuilder private var units: some View {
        Section {
            switch preview.units {
            case .unstated:
                Picker("Units", selection: $unit) {
                    Text("Kilograms and km").tag(CsvUnit.kilograms)
                    Text("Pounds and miles").tag(CsvUnit.pounds)
                }
                .pickerStyle(.inline)
                .labelsHidden()
                .accessibilityIdentifier("import-unit")
            case .stated(let weight, let distance):
                Text(Self.stated(weight: weight, distance: distance))
            case .perRow:
                Text("From the file: stated on each set")
            }
        } header: {
            Text("Units").foregroundStyle(RookColor.secondary)
        } footer: {
            if case .unstated = preview.units {
                Text("Strong's file doesn't say which units it uses.")
                    .foregroundStyle(RookColor.secondary)
            }
        }.listRowBackground(RookColor.surface)
    }

    private var exercises: some View {
        Section {
            ForEach(Array(preview.matches.enumerated()), id: \.offset) { index, found in
                Button { pick(found.name) } label: { ImportMatchRow(found: found) }
                    .foregroundStyle(.primary)
                    .accessibilityIdentifier("import-match-\(index)")
                    .accessibilityHint("Choose another exercise")
            }
        } header: {
            Text("Exercises in this file").foregroundStyle(RookColor.secondary)
        } footer: {
            Text("Tap a name to match it to another exercise, or to create a new one.")
                .foregroundStyle(RookColor.secondary)
        }.listRowBackground(RookColor.surface)
    }

    private var problems: some View {
        Section {
            ForEach(Array(preview.issues.prefix(5).enumerated()), id: \.offset) { _, issue in
                Text("Line \(issue.line): \(issue.reason)")
            }
            if preview.issueTotal > 5 {
                NavigationLink("All problems (\(preview.issueTotal))") {
                    ImportProblemsView(preview: preview)
                }
            }
            if !preview.unknownColumns.isEmpty {
                Text("Columns rook doesn't read: \(preview.unknownColumns.joined(separator: ", "))")
            }
        } header: {
            Text("Problems").foregroundStyle(RookColor.secondary)
        }.listRowBackground(RookColor.surface)
    }

    private static func day(_ ms: Int64) -> String {
        Date(timeIntervalSince1970: Double(ms) / 1_000).formatted(date: .abbreviated, time: .omitted)
    }

    private static func range(_ first: Int64, _ last: Int64) -> String {
        first == last ? day(first) : "\(day(first)) – \(day(last))"
    }

    private static func stated(weight: WeightUnit?, distance: DistanceUnit?) -> String {
        let weightText: String? = weight.map { $0 == .kg ? String(localized: "kilograms") : String(localized: "pounds") }
        let distanceText: String? = distance.map {
            switch $0 {
            case .m: String(localized: "metres")
            case .km: String(localized: "kilometres")
            case .mi: String(localized: "miles")
            case .yd: String(localized: "yards")
            }
        }
        let parts = [weightText, distanceText].compactMap { $0 }
        return parts.isEmpty
            ? String(localized: "The file has no weights or distances.")
            : String(localized: "From the file: \(parts.joined(separator: String(localized: " and ")))")
    }
}

/// One exercise name in the file and what it becomes.
struct ImportMatchRow: View {
    let found: ImportMatch

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(found.name)
            Text(detail)
                .font(.footnote)
                .foregroundStyle(found.fits ? RookColor.secondary : RookColor.warning)
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibilityText)
    }

    private var target: String {
        found.created ? String(localized: "New exercise") : found.exerciseName
    }

    private var detail: String {
        let sets = Counted.text(AttributedString(localized: "^[\(found.rows) set](inflect: true)"))
        return found.fits
            ? "\(sets) · \(target)"
            : String(localized: "\(sets) · Values don't fit \(target)")
    }

    private var accessibilityText: String {
        let sets = Counted.text(AttributedString(localized: "^[\(found.rows) set](inflect: true)"))
        return found.fits
            ? String(localized: "\(found.name), \(sets), imported as \(target)")
            : String(localized: "\(found.name), \(sets), values don't fit \(target)")
    }
}

private struct ImportProblemsView: View {
    let preview: ImportPreview

    var body: some View {
        List {
            ForEach(Array(preview.issues.enumerated()), id: \.offset) { _, issue in
                Text("Line \(issue.line): \(issue.reason)")
            }
            if preview.issueTotal > UInt32(preview.issues.count) {
                Text("and \(preview.issueTotal - UInt32(preview.issues.count)) more")
                    .foregroundStyle(RookColor.secondary)
            }
        }
        .rookList().navigationTitle("Problems").navigationBarTitleDisplayMode(.inline)
    }
}

private struct ChangedWorkoutsView: View {
    let workouts: [ImportedWorkoutRef]
    let source: ImportSource

    var body: some View {
        List {
            Section {
                ForEach(Array(workouts.enumerated()), id: \.offset) { _, workout in
                    LabeledContent(workout.name, value: workout.dateText)
                }
            } footer: {
                Text("These workouts changed in \(source.appName) after you imported them. To take the newer versions, remove the earlier import and import again.")
            }
        }
        .rookList().navigationTitle("Changed since import").navigationBarTitleDisplayMode(.inline)
    }
}

/// Workouts skipped because the other app's import holds them (spec 014, D2).
private struct OtherSourceWorkoutsView: View {
    let workouts: [ImportedWorkoutRef]
    let source: ImportSource

    var body: some View {
        List {
            Section {
                ForEach(Array(workouts.enumerated()), id: \.offset) { _, workout in
                    LabeledContent(workout.name, value: workout.dateText)
                }
            } footer: {
                Text("These workouts were already imported from \(source.otherAppName): they start at the same minute and have the same name. To take them from this file instead, remove the \(source.otherAppName) import and import again.")
            }
        }
        .rookList()
        .navigationTitle("Imported from \(source.otherAppName)")
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// Imported history (contracts/import-screen.md): each import, and removing one (spec 012, US4).
struct ImportedHistoryView: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    @State private var removing: PendingRemoval?

    private struct PendingRemoval: Identifiable {
        let batch: ImportBatchSummary
        let preview: BatchRemovalPreview
        var id: String { batch.id }
    }

    var body: some View {
        let imports = model.snapshot?.imports ?? []
        List {
            Section {
                ForEach(Array(imports.enumerated()), id: \.element.id) { index, batch in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("\(batch.source.appName) · \(Self.day(batch.importedMs))")
                            Text(Self.detail(batch))
                                .font(.footnote)
                                .foregroundStyle(RookColor.secondary)
                        }
                        .accessibilityElement(children: .combine)
                        Spacer()
                        Menu {
                            Button("Remove Import", systemImage: "trash", role: .destructive) {
                                Task { await confirm(batch) }
                            }
                        } label: {
                            Image(systemName: "ellipsis.circle")
                                .font(.title3)
                                .foregroundStyle(RookColor.accent)
                        }
                        .accessibilityLabel("Actions")
                        .accessibilityIdentifier("import-remove-\(index)")
                    }
                }
            } footer: {
                Text("Removing an import deletes the workouts it added, even ones you edited since, and the exercises it created that nothing else uses.")
                    .foregroundStyle(RookColor.secondary)
            }.listRowBackground(RookColor.surface)
        }
        .rookList().navigationTitle("Imported history").navigationBarTitleDisplayMode(.inline)
        .disabled(model.busy)
        .onChange(of: imports.isEmpty) { _, empty in if empty { dismiss() } }
        .confirmationDialog(
            "Remove this import?",
            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
            titleVisibility: .visible,
            presenting: removing
        ) { pending in
            Button("Remove Import", role: .destructive) {
                Task { _ = await model.removeImport(pending.batch.id) }
            }
            .accessibilityIdentifier("import-remove-confirm")
            Button("Cancel", role: .cancel) {}
        } message: { pending in
            Text(Self.message(pending.preview))
        }
    }

    private func confirm(_ batch: ImportBatchSummary) async {
        do {
            removing = PendingRemoval(batch: batch, preview: try await model.previewBatchRemoval(batch.id))
        } catch {
            model.report(error)
        }
    }

    private static func day(_ ms: Int64) -> String {
        Date(timeIntervalSince1970: Double(ms) / 1_000).formatted(date: .abbreviated, time: .omitted)
    }

    private static func detail(_ batch: ImportBatchSummary) -> String {
        Counted.text(AttributedString(
            localized: "^[\(batch.workouts) workout](inflect: true), ^[\(batch.exercises) new exercise](inflect: true)"
        ))
    }

    private static func message(_ preview: BatchRemovalPreview) -> String {
        var parts = [preview.edited > 0
            ? Counted.text(AttributedString(localized: "^[\(preview.workouts) workout](inflect: true) will be deleted (\(preview.edited) edited since import)."))
            : Counted.text(AttributedString(localized: "^[\(preview.workouts) workout](inflect: true) will be deleted."))]
        if preview.exercisesRemoved > 0 {
            parts.append(Counted.text(AttributedString(
                localized: "^[\(preview.exercisesRemoved) exercise](inflect: true) it created will be deleted."
            )))
        }
        if preview.exercisesKept > 0 {
            parts.append(Counted.text(AttributedString(
                localized: "^[\(preview.exercisesKept) exercise](inflect: true) it created will be kept, because you've used them since."
            )))
        }
        return parts.joined(separator: " ")
    }
}

extension ImportSource {
    /// The app a file came from, as the import screens name it (spec 014).
    var appName: String {
        switch self {
        case .strong: "Strong"
        case .hevy: "Hevy"
        }
    }

    /// The other app, whose imports a file from this one is compared with (spec 014, D2).
    var otherAppName: String {
        switch self {
        case .strong: "Hevy"
        case .hevy: "Strong"
        }
    }
}
