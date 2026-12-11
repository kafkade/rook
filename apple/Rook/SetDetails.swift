import SwiftUI
import RookKit

extension SetKind {
    static let all: [SetKind] = [.warmup, .working, .drop, .failure]

    var title: String {
        switch self {
        case .warmup: String(localized: "Warm-up")
        case .working: String(localized: "Working")
        case .drop: String(localized: "Drop set")
        case .failure: String(localized: "Failure")
        }
    }

    /// The marker shown in place of the set number for sets that are not working sets.
    var letter: String? {
        switch self {
        case .warmup: String(localized: "W", comment: "Warm-up set marker")
        case .working: nil
        case .drop: String(localized: "D", comment: "Drop set marker")
        case .failure: String(localized: "F", comment: "Failure set marker")
        }
    }
}

extension Effort {
    var label: String {
        switch self {
        case .rpe(let value): String(localized: "RPE \(value.formatted(.number.precision(.fractionLength(0...1))))")
        case .rir(let value): String(localized: "RIR \(value)")
        }
    }
}

extension EffortScale {
    /// Values offered for the scale, highest effort first.
    var choices: [Effort] {
        switch self {
        case .off: []
        case .rpe: stride(from: 10.0, through: 1.0, by: -0.5).map { Effort.rpe(value: $0) }
        case .rir: (0...10).map { Effort.rir(value: UInt32($0)) }
        }
    }

    var title: String {
        switch self {
        case .off: String(localized: "Effort")
        case .rpe: String(localized: "RPE")
        case .rir: String(localized: "Reps in reserve")
        }
    }
}

extension WorkoutSet {
    /// Kind, effort, and note in one secondary line, or nil when there is nothing to show.
    /// The active workout omits the kind because the set marker already shows it.
    func details(includingKind: Bool = true) -> String? {
        var parts: [String] = []
        if includingKind, kind != .working { parts.append(kind.title) }
        if let effort { parts.append(effort.label) }
        if note != nil { parts.append(String(localized: "Note")) }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }
}

/// What a note belongs to; Rust enforces each limit and Swift only shows the count.
enum NoteTarget: Identifiable {
    case set(id: String, title: String, note: String?)
    case exercise(id: String, title: String, note: String?)
    case workout(note: String?)

    var id: String {
        switch self {
        case .set(let id, _, _): "set:" + id
        case .exercise(let id, _, _): "exercise:" + id
        case .workout: "workout"
        }
    }

    var title: String {
        switch self {
        case .set(_, let title, _), .exercise(_, let title, _): title
        case .workout: String(localized: "Workout note")
        }
    }

    var note: String? {
        switch self {
        case .set(_, _, let note), .exercise(_, _, let note), .workout(let note): note
        }
    }

    var limit: Int {
        let limits = noteLimits()
        switch self {
        case .set: return Int(limits.set)
        case .exercise: return Int(limits.exercise)
        case .workout: return Int(limits.workout)
        }
    }

    func command(_ note: String?) -> EngineCommand {
        switch self {
        case .set(let id, _, _): .setNote(id, note)
        case .exercise(let id, _, _): .exerciseNote(id, note)
        case .workout: .workoutNote(note)
        }
    }
}

/// Edits one note. Notes stay on the device; they leave it only in encrypted
/// backups or exports you make.
struct NoteEditor: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let target: NoteTarget
    /// Saves somewhere other than the active workout, such as a history edit; returns success.
    private let onSave: ((String?) async -> Bool)?
    @State private var text: String
    @FocusState private var focused: Bool

    init(target: NoteTarget, onSave: ((String?) async -> Bool)? = nil) {
        self.target = target
        self.onSave = onSave
        _text = State(initialValue: target.note ?? "")
    }

    // Counts Unicode scalars, as Rust does.
    private var count: Int { text.trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars.count }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextEditor(text: $text)
                        .focused($focused)
                        .frame(minHeight: 160)
                        .accessibilityLabel(target.title)
                        .accessibilityIdentifier("note-editor")
                } footer: {
                    Text("\(count) of \(target.limit) characters")
                        .monospacedDigit()
                        .foregroundStyle(count > target.limit ? Color.red : RookColor.secondary)
                }
                .listRowBackground(RookColor.surface)
                if target.note != nil {
                    Section {
                        Button("Remove note", role: .destructive) { Task { await save(nil) } }
                    }
                    .listRowBackground(RookColor.surface)
                }
            }
            .rookList()
            .navigationTitle(target.title).navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(model.busy) }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save(text) } }
                        .disabled(model.busy || count > target.limit)
                        .accessibilityIdentifier("save-note")
                }
            }
            .interactiveDismissDisabled(model.busy)
            .onAppear { focused = true }
        }
        .rookIssueLayer()
    }

    private func save(_ note: String?) async {
        if let onSave {
            if await onSave(note) { dismiss() }
        } else if await model.perform(target.command(note)) {
            dismiss()
        }
    }
}
