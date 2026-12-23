import SwiftUI
import RookKit

/// Settings → Warm-ups (spec 004). Each change sends the whole scheme to Rust,
/// which validates it; a rejected change keeps the stored scheme on screen.
struct WarmupSchemeView: View {
    @EnvironmentObject private var model: RookModel

    private var scheme: WarmupScheme? { model.snapshot?.warmups }

    var body: some View {
        List {
            if let scheme {
                stepsSection(scheme)
                if scheme != defaultWarmupScheme() {
                    Section {
                        Button("Restore default") {
                            Task { await model.changeWarmups { $0 = defaultWarmupScheme() } }
                        }
                        .accessibilityIdentifier("restore-warmup-default")
                    }
                    .listRowBackground(RookColor.surface)
                }
            }
        }
        .environment(\.editMode, .constant(.active))
        .rookList()
        .navigationTitle("Warm-ups")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func stepsSection(_ scheme: WarmupScheme) -> some View {
        Section {
            ForEach(Array(scheme.steps.enumerated()), id: \.offset) { index, step in
                WarmupStepRow(index: index, step: step)
            }
            .onDelete { offsets in
                Task { await model.changeWarmups { $0.steps.remove(atOffsets: offsets) } }
            }
            .onMove { source, destination in
                Task { await model.changeWarmups { $0.steps.move(fromOffsets: source, toOffset: destination) } }
            }
            .deleteDisabled(scheme.steps.count == 1)
            if let next = WarmupSteps.next(after: scheme) {
                Button {
                    Task { await model.changeWarmups { $0.steps.append(next) } }
                } label: {
                    RowAction("Add step", systemImage: "plus")
                }
                .accessibilityIdentifier("add-warmup-step")
            }
        } header: {
            Text("Steps").foregroundStyle(RookColor.secondary)
        } footer: {
            Text("Each step is a percentage of the working weight, rounded to plates you own. Steps that round to the same load are skipped.")
                .foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
    }
}

/// One step: its load (empty bar or a percentage) and reps, as native menu pickers.
private struct WarmupStepRow: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dynamicTypeSize) private var typeSize
    let index: Int
    let step: WarmupStep

    var body: some View {
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 4))
            : AnyLayout(HStackLayout())
        layout {
            Picker(selection: Binding(
                get: { step.percent },
                set: { percent in Task { await model.changeWarmups { $0.steps[index].percent = percent } } }
            )) {
                ForEach(WarmupSteps.loads, id: \.self) { percent in
                    Text(WarmupSteps.label(percent)).tag(percent)
                }
            } label: {
                Text("Step \(index + 1) load")
            }
            .accessibilityIdentifier("warmup-step-\(index)-load")
            if !typeSize.isAccessibilitySize { Spacer() }
            Picker(selection: Binding(
                get: { step.reps },
                set: { reps in Task { await model.changeWarmups { $0.steps[index].reps = reps } } }
            )) {
                ForEach(WarmupSteps.reps, id: \.self) { reps in
                    Text("× \(reps)").tag(reps)
                }
            } label: {
                Text("Step \(index + 1) reps")
            }
            .accessibilityIdentifier("warmup-step-\(index)-reps")
        }
        .pickerStyle(.menu)
        .labelsHidden()
        .monospacedDigit()
    }
}

/// Picker choices; the limits mirror `rook-core`'s, which validates every change.
enum WarmupSteps {
    static let loads: [UInt8?] = [nil] + stride(from: 5, through: 95, by: 5).map { UInt8($0) }
    static let reps: [UInt32] = Array(1...20)

    static func label(_ percent: UInt8?) -> String {
        percent.map { "\($0)%" } ?? String(localized: "Empty bar")
    }

    /// The step "Add step" appends: 10 points above the last percentage
    /// (capped at 95) with the last step's reps; nil when the scheme is full.
    static func next(after scheme: WarmupScheme) -> WarmupStep? {
        guard scheme.steps.count < 8, let last = scheme.steps.last else { return nil }
        let percent = min((last.percent ?? 30) + 10, 95)
        if let previous = last.percent, previous >= 95 { return nil }
        return WarmupStep(percent: percent, reps: last.reps)
    }
}

extension RookModel {
    /// The target warm-ups would lead to for this row, from the values it
    /// shows, unsaved drafts included, so it matches what the command uses
    /// after drafts are saved (spec 004, R8). The rule is in Rust.
    func warmupTarget(for exercise: WorkoutExercise) -> WarmupTarget? {
        let sources = exercise.sets.compactMap { set -> WarmupSource? in
            let fields = fields(for: set, measure: exercise.measure, defaultDistanceUnit: .km)
            guard let value = try? RookNumber.parse(fields.load) else { return nil }
            return WarmupSource(weight: value, unit: fields.loadUnit, kind: set.kind)
        }
        return RookKit.warmupTarget(sets: sources)
    }

    /// Adds or redoes the row's warm-ups and announces how many were added.
    func addWarmups(to rowID: String) async {
        guard await perform(.addWarmups(rowID)) else { return }
        let row = snapshot?.active?.exercises.first { $0.id == rowID }
        let added = row?.sets.filter { $0.generated && !$0.completed }.count ?? 0
        AccessibilityNotification.Announcement(String(localized: "Added \(added) warm-up sets")).post()
    }

    /// Applies one change to the stored scheme; true when Rust accepted it.
    @discardableResult
    func changeWarmups(_ edit: (inout WarmupScheme) -> Void) async -> Bool {
        guard var scheme = snapshot?.warmups else { return false }
        edit(&scheme)
        return await perform(.replaceWarmupScheme(scheme))
    }
}
