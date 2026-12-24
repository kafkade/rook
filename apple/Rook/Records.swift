import SwiftUI
import RookKit

/// Record names and spoken text (spec 005). Rules live in Rust; this only words them.
enum RecordText {
    static func name(_ kind: RecordKind) -> String {
        switch kind {
        case .heaviestWeight: String(localized: "Heaviest weight")
        case .estimatedOneRepMax: String(localized: "Estimated 1RM")
        case .bestSetVolume: String(localized: "Best set volume")
        case .mostRepsAtWeight: String(localized: "Most reps at this weight")
        case .bestSessionVolume: String(localized: "Best session volume")
        case .mostReps: String(localized: "Most reps")
        case .heaviestAddedLoad: String(localized: "Heaviest added load")
        case .longestTime: String(localized: "Longest time")
        case .longestDistance: String(localized: "Longest distance")
        }
    }

    static func names(_ kinds: [RecordKind]) -> String {
        kinds.map(name).joined(separator: " · ")
    }

    /// "Record: Heaviest weight, Estimated 1RM"; names keep their case so "1RM" reads right.
    static func spoken(_ kinds: [RecordKind]) -> String {
        let list = kinds.map(name).joined(separator: ", ")
        return String(localized: "Record: \(list)")
    }

    static func identifier(_ kind: RecordKind) -> String {
        String(describing: kind)
    }
}

/// The summit mark from the approved mockup: the route reaching a new high point.
struct SummitShape: Shape {
    func path(in rect: CGRect) -> Path {
        let x = { (value: CGFloat) in rect.minX + value / 16 * rect.width }
        let y = { (value: CGFloat) in rect.minY + value / 16 * rect.height }
        var path = Path()
        path.move(to: CGPoint(x: x(1.5), y: y(13.5)))
        path.addLine(to: CGPoint(x: x(14.5), y: y(13.5)))
        path.move(to: CGPoint(x: x(2.5), y: y(13.5)))
        path.addLine(to: CGPoint(x: x(6.5), y: y(7)))
        path.addLine(to: CGPoint(x: x(8.7), y: y(10.2)))
        path.addLine(to: CGPoint(x: x(11), y: y(5.5)))
        path.addLine(to: CGPoint(x: x(13.5), y: y(13.5)))
        return path
    }
}

/// One quiet line under a set that set records when performed (spec 005, mockup A).
/// Plain text, never the tint: it isn't tappable.
struct RecordLine: View {
    @ScaledMetric(relativeTo: .subheadline) private var markSize: CGFloat = 15
    let kinds: [RecordKind]

    var body: some View {
        if !kinds.isEmpty {
            HStack(alignment: .firstTextBaseline, spacing: 7) {
                ZStack(alignment: .topTrailing) {
                    SummitShape()
                        .stroke(Color.primary, style: StrokeStyle(lineWidth: max(1.4, markSize / 10), lineCap: .round, lineJoin: .round))
                    Circle().fill(Color.primary).frame(width: markSize * 0.18, height: markSize * 0.18)
                        .offset(x: -markSize * 0.22, y: markSize * 0.1)
                }
                .frame(width: markSize, height: markSize)
                .alignmentGuide(.firstTextBaseline) { $0[.bottom] * 0.85 }
                (Text("Record").fontWeight(.semibold) + Text("  ") + Text(RecordText.names(kinds)).foregroundStyle(RookColor.secondary))
                    .fixedSize(horizontal: false, vertical: true)
            }
            .font(.subheadline)
            .padding(.vertical, 2)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(RecordText.spoken(kinds))
        }
    }
}

/// Progress › Records for one series (spec 005, the approved records list mockup).
struct RecordsSection: View {
    @EnvironmentObject private var model: RookModel
    let series: SeriesRecords

    var body: some View {
        Section {
            ForEach(series.records, id: \.kind) { record in
                row(
                    title: RecordText.name(record.kind), value: value(record), detail: detail(record), record: record,
                    identifier: "record-\(RecordText.identifier(record.kind))"
                )
            }
        } header: {
            Text("Records").foregroundStyle(RookColor.secondary)
        } footer: {
            Text(series.measure == .weightReps
                 ? "Estimated 1RM uses the Epley formula, weight × (1 + reps ÷ 30), for sets of 1–12 reps. Only completed sets other than warm-ups count."
                 : "Only completed sets other than warm-ups count.")
            .foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
        if !series.repsAtWeight.isEmpty {
            Section {
                ForEach(Array(series.repsAtWeight.enumerated()), id: \.offset) { index, record in
                    row(
                        title: load(record.weightKg ?? 0, record.weightUnit), value: String(localized: "\(record.reps ?? 0) reps"),
                        detail: date(record), record: record, identifier: "reps-at-\(index)"
                    )
                }
            } header: {
                Text("Most reps at a weight").foregroundStyle(RookColor.secondary)
            } footer: {
                Text("Each line is the most reps at that weight or heavier.").foregroundStyle(RookColor.secondary)
            }
            .listRowBackground(RookColor.surface)
        }
    }

    @ViewBuilder
    private func row(title: String, value: String, detail: String, record: RecordEntry, identifier: String) -> some View {
        let content = VStack(alignment: .leading, spacing: 2) {
            LabeledContent {
                // Primary, not the dimmed navigation-row value: it is the content (audit, 3.4:1).
                Text(value).fontWeight(.semibold).monospacedDigit().foregroundStyle(Color.primary)
            } label: {
                Text(title)
            }
            Text(detail).font(.footnote).foregroundStyle(RookColor.secondary).monospacedDigit()
        }
        .accessibilityElement(children: .combine)
        if let workout = model.snapshot?.history.first(where: { $0.id == record.workoutId }) {
            NavigationLink { WorkoutHistoryDetail(workout: workout) } label: { content }
                .accessibilityIdentifier(identifier)
        } else {
            // Held by the active workout: there's no History detail yet.
            content.accessibilityIdentifier(identifier)
        }
    }

    private func unit(_ entered: WeightUnit?) -> WeightUnit { entered ?? model.unit }

    /// A load in its entered unit (R-10).
    private func load(_ kg: Double, _ entered: WeightUnit?) -> String {
        MeasureText.load(kg, unit: unit(entered))
    }

    private func value(_ record: RecordEntry) -> String {
        switch record.kind {
        case .heaviestWeight, .bestSetVolume, .heaviestAddedLoad:
            return load(record.value, record.weightUnit)
        case .estimatedOneRepMax:
            // One decimal is what a lifter reads; comparisons stay exact in Rust (R4).
            let shown = (displayLoad(weightKg: record.value, unit: unit(record.weightUnit)) * 10).rounded() / 10
            return "\(MeasureText.number(shown)) \(unit(record.weightUnit).symbol)"
        case .bestSessionVolume:
            return "\(RookNumber.weight(record.value, unit: model.unit)) \(model.unitLabel)"
        case .mostReps, .mostRepsAtWeight:
            return String(localized: "\(Int(record.value)) reps")
        case .longestTime:
            return MeasureText.time(UInt32(record.value))
        case .longestDistance:
            return MeasureText.distance(record.value, unit: record.distanceUnit ?? .km)
        }
    }

    /// "145 × 5 · Dec 23" for load records; the date alone otherwise.
    private func detail(_ record: RecordEntry) -> String {
        switch record.kind {
        case .heaviestWeight, .estimatedOneRepMax, .bestSetVolume:
            guard let kg = record.weightKg, let reps = record.reps else { return date(record) }
            let weight = MeasureText.number(displayLoad(weightKg: kg, unit: unit(record.weightUnit)))
            return "\(weight) × \(reps) · \(date(record))"
        default:
            return date(record)
        }
    }

    private func date(_ record: RecordEntry) -> String {
        RookNumber.date(record.startedMs).formatted(.dateTime.month(.abbreviated).day())
    }
}
