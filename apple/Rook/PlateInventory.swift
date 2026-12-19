import SwiftUI
import RookKit

/// Settings → Plates and bars (spec 003). Each change sends the unit's whole
/// inventory to Rust, which validates it; a rejected change keeps the stored one.
struct PlatesAndBarsView: View {
    @EnvironmentObject private var model: RookModel
    @State private var unit: WeightUnit
    @State private var addingPlate = false
    @State private var editingBar: BarDraft?

    init(initialUnit: WeightUnit) {
        _unit = State(initialValue: initialUnit)
    }

    private var inventory: PlateInventory? { model.plateInventory(unit) }

    var body: some View {
        Form {
            Section {
                Picker("Unit", selection: $unit) {
                    Text("kg").tag(WeightUnit.kg)
                    Text("lb").tag(WeightUnit.lb)
                }
                .pickerStyle(.segmented)
                .accessibilityIdentifier("plates-unit")
            }
            .listRowBackground(Color.clear)
            if let inventory {
                platesSection(inventory)
                barsSection(inventory)
            }
        }
        .rookList()
        .navigationTitle("Plates and bars")
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $addingPlate) { AddPlateWeightSheet(unit: unit) }
        .sheet(item: $editingBar) { draft in BarEditor(draft: draft, unit: unit) }
    }

    private func platesSection(_ inventory: PlateInventory) -> some View {
        Section {
            ForEach(Array(inventory.plates.enumerated()), id: \.element.weight) { index, plate in
                Stepper(value: Binding(
                    get: { Int(plate.count) },
                    set: { count in Task { await model.changePlates(unit) { $0.plates[index].count = UInt32(count) } } }
                ), in: 0...50) {
                    LabeledContent(PlateText.weight(plate.weight, unit), value: "\(plate.count)")
                        .monospacedDigit()
                }
                .accessibilityIdentifier("plate-count-\(MeasureText.number(plate.weight))")
            }
            .onDelete { offsets in
                Task { await model.changePlates(unit) { $0.plates.remove(atOffsets: offsets) } }
            }
            Button("Add a plate weight") { addingPlate = true }
                .accessibilityIdentifier("add-plate-weight")
        } header: {
            Text("Plates you own").foregroundStyle(RookColor.secondary)
        } footer: {
            Text("Count every plate. Plates load in pairs, so an odd one is left over.").foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
    }

    private func barsSection(_ inventory: PlateInventory) -> some View {
        Section {
            ForEach(inventory.bars, id: \.id) { bar in
                Button {
                    editingBar = BarDraft(bar: bar, isDefault: bar.id == inventory.defaultBar, canRemove: inventory.bars.count > 1)
                } label: {
                    LabeledContent {
                        HStack(spacing: 8) {
                            Text(PlateText.weight(bar.weight, unit)).monospacedDigit()
                            if bar.id == inventory.defaultBar {
                                Text("Default").font(.footnote)
                            }
                        }
                    } label: {
                        Text(bar.name).foregroundStyle(Color.primary)
                    }
                }
                .accessibilityIdentifier("bar-\(bar.name)")
            }
            Button("Add a bar") { editingBar = BarDraft(bar: nil, isDefault: false, canRemove: false) }
                .accessibilityIdentifier("add-bar")
        } header: {
            Text("Bars").foregroundStyle(RookColor.secondary)
        } footer: {
            Text("Exercises use the default bar until you choose another in the plate calculator.").foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
    }
}

extension RookModel {
    /// Applies one change to the stored inventory; true when Rust accepted it.
    @discardableResult
    func changePlates(_ unit: WeightUnit, _ edit: (inout PlateInventory) -> Void) async -> Bool {
        guard var inventory = plateInventory(unit) else { return false }
        edit(&inventory)
        return await perform(.replacePlateInventory(unit, inventory))
    }
}

struct BarDraft: Identifiable {
    let id = UUID()
    let bar: Bar?
    let isDefault: Bool
    let canRemove: Bool
}

private struct BarEditor: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let draft: BarDraft
    let unit: WeightUnit
    @State private var name: String
    @State private var weight: String
    @State private var makeDefault: Bool
    @State private var confirmsRemoval = false

    init(draft: BarDraft, unit: WeightUnit) {
        self.draft = draft
        self.unit = unit
        _name = State(initialValue: draft.bar?.name ?? "")
        _weight = State(initialValue: draft.bar.map { MeasureText.editable($0.weight) } ?? "")
        _makeDefault = State(initialValue: draft.isDefault)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Name", text: $name).accessibilityIdentifier("bar-name")
                    LabeledContent("Weight (\(unit.symbol))") {
                        TextField("0", text: $weight).keyboardType(.decimalPad)
                            .multilineTextAlignment(.trailing).monospacedDigit()
                            .accessibilityIdentifier("bar-weight")
                    }
                    Toggle("Default bar", isOn: $makeDefault).disabled(draft.isDefault)
                } footer: {
                    if draft.isDefault {
                        Text("Make another bar the default to change or remove this one’s role.").foregroundStyle(RookColor.secondary)
                    }
                }
                .listRowBackground(RookColor.surface)
                if let bar = draft.bar, draft.canRemove, !draft.isDefault {
                    Section {
                        Button("Remove bar", role: .destructive) { confirmsRemoval = true }
                    }
                    .listRowBackground(RookColor.surface)
                    .confirmationDialog("Remove \(bar.name)?", isPresented: $confirmsRemoval, titleVisibility: .visible) {
                        Button("Remove bar", role: .destructive) { Task { await remove(bar) } }
                    } message: {
                        Text("Exercises that use it switch to the default bar.")
                    }
                }
            }
            .rookList()
            .navigationTitle(draft.bar == nil ? "New bar" : "Edit bar")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(model.busy) }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }
                        .disabled(model.busy || name.trimmingCharacters(in: .whitespaces).isEmpty)
                        .accessibilityIdentifier("bar-save")
                }
                ToolbarItemGroup(placement: .keyboard) { KeyboardDone() }
            }
        }
        .rookPrivacyCover()
        .rookIssueLayer()
    }

    private func save() async {
        let value: Double
        do { value = try RookNumber.parse(weight) } catch { model.report(error); return }
        let id = draft.bar?.id ?? UUID().uuidString.lowercased()
        let bar = Bar(id: id, name: name, weight: value)
        let makeDefault = makeDefault
        let saved = await model.changePlates(unit) { inventory in
            if let index = inventory.bars.firstIndex(where: { $0.id == id }) {
                inventory.bars[index] = bar
            } else {
                inventory.bars.append(bar)
            }
            if makeDefault { inventory.defaultBar = id }
        }
        if saved { dismiss() }
    }

    private func remove(_ bar: Bar) async {
        if await model.changePlates(unit, { $0.bars.removeAll { $0.id == bar.id } }) { dismiss() }
    }
}

private struct AddPlateWeightSheet: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let unit: WeightUnit
    @State private var weight = ""
    @State private var count = 2

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Weight (\(unit.symbol))") {
                        TextField("0", text: $weight).keyboardType(.decimalPad)
                            .multilineTextAlignment(.trailing).monospacedDigit()
                            .accessibilityIdentifier("new-plate-weight")
                    }
                    Stepper(value: $count, in: 0...50) {
                        LabeledContent("Plates owned", value: "\(count)").monospacedDigit()
                    }
                } footer: {
                    Text("Count every plate, not pairs.").foregroundStyle(RookColor.secondary)
                }
                .listRowBackground(RookColor.surface)
            }
            .rookList()
            .navigationTitle("Add a plate weight")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(model.busy) }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Add") { Task { await save() } }
                        .disabled(model.busy || weight.isEmpty)
                        .accessibilityIdentifier("new-plate-save")
                }
                ToolbarItemGroup(placement: .keyboard) { KeyboardDone() }
            }
        }
        .presentationDetents([.medium])
        .rookPrivacyCover()
        .rookIssueLayer()
    }

    private func save() async {
        let value: Double
        do { value = try RookNumber.parse(weight) } catch { model.report(error); return }
        let plate = PlateCount(weight: value, count: UInt32(count))
        if await model.changePlates(unit, { $0.plates.append(plate) }) { dismiss() }
    }
}
