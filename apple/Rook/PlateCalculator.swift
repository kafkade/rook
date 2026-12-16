import SwiftUI
import RookKit

/// The set a plate calculator was opened from.
struct PlateTarget: Identifiable {
    let set: WorkoutSet
    let measure: MeasureType
    let exerciseID: String
    let exerciseName: String
    let unit: WeightUnit
    /// The row's weight when opened, if any.
    let current: Double?
    let defaultDistanceUnit: DistanceUnit
    var id: String { self.set.id }
}

extension RookModel {
    /// "Use this weight" (D4): saved through the set's pending edit like typed
    /// text, so it can't race a typed change, and it never completes the set.
    func useWeight(_ total: Double, for target: PlateTarget) {
        var fields = fields(for: target.set, measure: target.measure, defaultDistanceUnit: target.defaultDistanceUnit)
        fields.load = MeasureText.editable(total)
        fields.loadUnit = target.unit
        let stored = SetFields(
            set: target.set, measure: target.measure, settingsUnit: unit, defaultDistanceUnit: target.defaultDistanceUnit
        )
        queueEdit(SetEdit(id: target.set.id, measure: target.measure, fields: fields, baseline: stored))
        Task { do { try await flushEdits() } catch { report(error) } }
    }
}

/// Hides the decimal keyboard, which has no return key (as in the workout).
struct KeyboardDone: View {
    var body: some View {
        Spacer()
        Button("Done") {
            UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        }
        .accessibilityIdentifier("keyboard-done")
    }
}

/// What a barbell row's plate line shows (spec 003).
enum PlateSummary: Equatable {
    /// No weight yet: the line still opens the calculator.
    case prompt
    case loading(PlateLoading)
}

/// Plate text. The calculation and its rules run in Rust; this only formats.
enum PlateText {
    static func list(_ plates: [Double]) -> String {
        plates.map(MeasureText.number).joined(separator: " · ")
    }

    static func unitName(_ unit: WeightUnit) -> String {
        unit == .kg ? String(localized: "kilograms") : String(localized: "pounds")
    }

    static func weight(_ value: Double, _ unit: WeightUnit) -> String {
        "\(MeasureText.number(value)) \(unit.symbol)"
    }

    static func nearest(_ below: LoadOption?, _ above: LoadOption?) -> [LoadOption] {
        [below, above].compactMap { $0 }
    }

    /// "Can't make 141 · try 140 or 142.5", for the row.
    static func unreachableLine(target: Double, below: LoadOption?, above: LoadOption?) -> String {
        let options = nearest(below, above).map { MeasureText.number($0.total) }
        let number = MeasureText.number(target)
        switch options.count {
        case 2: return String(localized: "Can’t make \(number) · try \(options[0]) or \(options[1])")
        case 1: return String(localized: "Can’t make \(number) · try \(options[0])")
        default: return String(localized: "Can’t make \(number)")
        }
    }

    static func spoken(_ summary: PlateSummary, unit: WeightUnit) -> String {
        guard case .loading(let loading) = summary else { return String(localized: "Plate calculator") }
        switch loading.outcome {
        case .reachable(let perSide) where perSide.isEmpty:
            return String(localized: "Bar only")
        case .reachable(let perSide):
            let plates = perSide.map(MeasureText.number).joined(separator: ", ")
            return String(localized: "Plates per side: \(plates) \(unitName(unit))")
        case .unreachable(_, let below, let above):
            let options = nearest(below, above).map { MeasureText.number($0.total) }
            let target = MeasureText.number(loading.target)
            let made = String(localized: "Can’t make \(target) \(unitName(unit)).")
            if options.isEmpty { return made }
            return "\(made) " + String(localized: "Nearest: \(options.joined(separator: String(localized: " or ")))")
        }
    }

    static func reason(_ reason: UnreachableReason, target: Double, bar: Bar, unit: WeightUnit) -> String {
        switch reason {
        case .belowBar:
            String(localized: "\(weight(target, unit)) is lighter than the \(weight(bar.weight, unit)) bar.")
        case .beyondInventory:
            String(localized: "\(weight(target, unit)) is more than this bar and your plates can load.")
        case .noCombination:
            String(localized: "Your plates can’t make \(weight(target, unit)) exactly.")
        }
    }
}

/// One side of the bar, heaviest plate at the collar, plates drawn relative to
/// the inventory's heaviest plate (mockup B). Decorative: callers label it.
struct PlateSleeve: View {
    let plates: [Double]
    let reference: Double
    let height: CGFloat
    let color: Color
    var labelled = false
    /// Runs the bar across the available width, as in the calculator.
    var fills = false

    var body: some View {
        HStack(alignment: .top, spacing: max(1.5, height * (labelled ? 0.07 : 0.06))) {
            RoundedRectangle(cornerRadius: 1).fill(RookColor.track)
                .frame(width: max(2, height * 0.1), height: height * 0.42)
                .frame(height: height)
            ForEach(Array(plates.enumerated()), id: \.offset) { _, plate in
                plateView(plate)
            }
        }
        .padding(.leading, height * 0.06)
        .padding(.trailing, fills ? 0 : height * 0.5)
        .frame(maxWidth: fills ? .infinity : nil, alignment: .leading)
        .background(alignment: .topLeading) {
            Capsule().fill(RookColor.track).frame(height: max(2, height * 0.1))
                .frame(maxWidth: .infinity).frame(height: height)
        }
        .fixedSize(horizontal: !fills, vertical: true)
        .accessibilityHidden(true)
    }

    private func plateView(_ plate: Double) -> some View {
        let share = reference > 0 ? min(plate / reference, 1) : 1
        let thickness = max(2.5, height * (0.13 + 0.15 * share))
        let shape = RoundedRectangle(cornerRadius: min(2.5, thickness / 2)).fill(color)
            .frame(width: thickness, height: height * (0.34 + 0.66 * share.squareRoot()))
            .frame(height: height)
        return VStack(spacing: 4) {
            shape
            if labelled {
                Text(MeasureText.number(plate)).font(.caption2.bold().monospacedDigit())
                    .foregroundStyle(RookColor.secondary).fixedSize()
            }
        }
    }
}

/// The per-side line under a barbell row; one tap opens the calculator. The
/// button that hosts it carries the spoken label (`PlateText.spoken`).
struct PlateSummaryLine: View {
    let summary: PlateSummary
    let unit: WeightUnit
    let reference: Double
    let completed: Bool
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .subheadline) private var sleeveHeight: CGFloat = 18

    private var unreachable: Bool {
        if case .loading(let loading) = summary, case .unreachable = loading.outcome { return true }
        return false
    }

    private var tint: Color {
        if unreachable { return RookColor.warning }
        return completed ? RookColor.secondary : RookColor.accent
    }

    var body: some View {
        HStack(spacing: 8) {
            // Accessibility sizes stack the sleeve above the text so plate lists wrap whole.
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 6) { content }
            } else {
                content
            }
            Spacer(minLength: 4)
            Image(systemName: "chevron.forward").font(.caption.weight(.semibold)).accessibilityHidden(true)
        }
        .font(.subheadline.weight(.medium).monospacedDigit())
        .foregroundStyle(tint)
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }

    @ViewBuilder
    private var content: some View {
        switch summary {
        case .prompt:
            PlateSleeve(plates: [reference, reference * 0.6, reference * 0.3], reference: reference, height: sleeveHeight, color: tint)
            Text("Plates").accessibilityLabel(PlateText.spoken(summary, unit: unit))
        case .loading(let loading):
            switch loading.outcome {
            case .reachable(let perSide):
                PlateSleeve(plates: perSide, reference: reference, height: sleeveHeight, color: tint)
                Text(perSide.isEmpty ? String(localized: "Bar only") : PlateText.list(perSide))
                    .accessibilityLabel(PlateText.spoken(summary, unit: unit))
            case .unreachable(_, let below, let above):
                Image(systemName: "exclamationmark.triangle").accessibilityHidden(true)
                Text(PlateText.unreachableLine(target: loading.target, below: below, above: above))
                    .accessibilityLabel(PlateText.spoken(summary, unit: unit))
            }
        }
    }
}

/// The plate calculator (approved sheet mockup). It writes nothing except a
/// remembered bar and, through the caller, "Use this weight".
struct PlateCalculatorSheet: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let exerciseID: String
    let exerciseName: String
    let unit: WeightUnit
    /// The row's weight, if any; "Use this weight" isn't offered for it.
    let current: Double?
    let use: (Double) -> Void
    @State private var targetText: String
    @ScaledMetric(relativeTo: .body) private var sleeveHeight: CGFloat = 104

    init(exerciseID: String, exerciseName: String, unit: WeightUnit, current: Double?, use: @escaping (Double) -> Void) {
        self.exerciseID = exerciseID
        self.exerciseName = exerciseName
        self.unit = unit
        self.current = current
        self.use = use
        _targetText = State(initialValue: current.map(MeasureText.editable) ?? "")
    }

    private var bar: Bar? { model.plateBar(exerciseID: exerciseID, unit: unit) }
    private var reference: Double { model.plateInventory(unit)?.plates.first?.weight ?? 25 }

    private var target: Double? {
        guard let value = try? RookNumber.parse(targetText), value > 0 else { return nil }
        return value
    }

    private var loading: PlateLoading? {
        guard let target, let bar else { return nil }
        return model.plateLoading(target: target, unit: unit, bar: bar)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    targetField
                    barPicker
                } footer: {
                    Text("The bar you choose is remembered for \(exerciseName).").foregroundStyle(RookColor.secondary)
                }
                .listRowBackground(RookColor.surface)
                result
                Section {
                    NavigationLink("Edit plates and bars") { PlatesAndBarsView(initialUnit: unit) }
                        .accessibilityIdentifier("edit-plates-and-bars")
                }
                .listRowBackground(RookColor.surface)
            }
            .rookList()
            .navigationTitle("Plates")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }.accessibilityIdentifier("plates-done")
                }
                ToolbarItemGroup(placement: .keyboard) { KeyboardDone() }
            }
        }
        .presentationDetents([.large])
        .rookPrivacyCover()
        .rookIssueLayer()
    }

    private var targetField: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("Target").font(.footnote).foregroundStyle(RookColor.secondary)
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                TextField("0", text: $targetText)
                    .keyboardType(.decimalPad)
                    .font(.largeTitle.bold().monospacedDigit())
                    .fixedSize()
                    .accessibilityLabel("Target weight (\(unit.symbol))")
                    .accessibilityIdentifier("plates-target")
                Text(unit.symbol).font(.title3.weight(.semibold)).foregroundStyle(RookColor.secondary)
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .padding(.vertical, 2)
    }

    private var barPicker: some View {
        Picker("Bar", selection: Binding(
            get: { bar?.id ?? "" },
            set: { id in Task { await model.perform(.chooseExerciseBar(exerciseID, unit, id)) } }
        )) {
            ForEach(model.plateInventory(unit)?.bars ?? [], id: \.id) { bar in
                Text("\(bar.name) · \(PlateText.weight(bar.weight, unit))").tag(bar.id)
            }
        }
        .pickerStyle(.menu)
        .accessibilityIdentifier("plates-bar")
    }

    @ViewBuilder
    private var result: some View {
        if let loading, let bar {
            switch loading.outcome {
            case .reachable(let perSide):
                reachable(loading, perSide: perSide)
            case .unreachable(let reason, let below, let above):
                unreachable(loading, reason: reason, bar: bar, options: PlateText.nearest(below, above))
            }
        } else {
            Section {
                Text("Enter a target weight to see the plates.").foregroundStyle(RookColor.secondary)
            }
            .listRowBackground(RookColor.surface)
        }
    }

    private func reachable(_ loading: PlateLoading, perSide: [Double]) -> some View {
        Section {
            VStack(alignment: .leading, spacing: 14) {
                ViewThatFits(in: .horizontal) {
                    PlateSleeve(plates: perSide, reference: reference, height: min(sleeveHeight, 150), color: RookColor.accent, labelled: true, fills: true)
                    ScrollView(.horizontal, showsIndicators: false) {
                        PlateSleeve(plates: perSide, reference: reference, height: min(sleeveHeight, 150), color: RookColor.accent, labelled: true)
                    }
                }
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .firstTextBaseline) { perSideTotal(perSide); Spacer(); loadedTotal(loading) }
                    VStack(alignment: .leading, spacing: 10) { perSideTotal(perSide); loadedTotal(loading) }
                }
            }
            .padding(.vertical, 6)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(PlateText.spoken(.loading(loading), unit: unit))
            .accessibilityValue("Loaded \(PlateText.weight(loading.target, unit))")
            .accessibilityIdentifier("plates-result")
            if current != loading.target {
                useButton(loading.target)
            }
        } footer: {
            Text(perSide.isEmpty ? "The bar alone makes this weight." : "Load the heaviest plates first.").foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
    }

    private func perSideTotal(_ perSide: [Double]) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("Per side").font(.footnote).foregroundStyle(RookColor.secondary)
            Text(perSide.isEmpty ? String(localized: "Bar only") : PlateText.list(perSide))
                .font(.title2.weight(.semibold).monospacedDigit())
        }
    }

    private func loadedTotal(_ loading: PlateLoading) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("Loaded").font(.footnote).foregroundStyle(RookColor.secondary)
            Text(PlateText.weight(loading.target, unit)).font(.title2.weight(.semibold).monospacedDigit())
        }
    }

    @ViewBuilder
    private func unreachable(_ loading: PlateLoading, reason: UnreachableReason, bar: Bar, options: [LoadOption]) -> some View {
        Section {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Image(systemName: "exclamationmark.triangle")
                VStack(alignment: .leading, spacing: 3) {
                    Text("\(PlateText.weight(loading.target, unit)) can’t be made").font(.headline)
                    Text(PlateText.reason(reason, target: loading.target, bar: bar, unit: unit)).font(.subheadline)
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.vertical, 4)
            .foregroundStyle(RookColor.warning)
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("plates-unreachable")
        }
        .listRowBackground(ZStack { RookColor.surface; RookColor.warning.opacity(0.12) })
        if !options.isEmpty {
            Section {
                ForEach(options, id: \.total) { option in
                    HStack(spacing: 12) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(PlateText.weight(option.total, unit)).font(.title3.weight(.semibold).monospacedDigit())
                            Text(option.perSide.isEmpty ? String(localized: "Bar only") : "\(PlateText.list(option.perSide)) " + String(localized: "per side"))
                                .font(.subheadline.monospacedDigit()).foregroundStyle(RookColor.secondary)
                        }
                        .accessibilityElement(children: .combine)
                        Spacer(minLength: 8)
                        useButton(option.total)
                    }
                }
            } header: {
                Text("Nearest loads").foregroundStyle(RookColor.secondary)
            }
            .listRowBackground(RookColor.surface)
        }
    }

    private func useButton(_ total: Double) -> some View {
        Button("Use this weight") {
            use(total)
            dismiss()
        }
        .buttonStyle(.bordered)
        .accessibilityLabel("Use \(PlateText.weight(total, unit))")
        .accessibilityIdentifier("use-weight-\(MeasureText.number(total))")
    }
}
