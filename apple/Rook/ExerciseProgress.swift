import SwiftUI
import Charts
import RookKit

/// Chart names, values, and spoken text (spec 006). Rules live in Rust; this
/// only words them, once, so the axis, points, list, and description agree.
struct ChartText {
    let metric: ChartMetric
    let unit: WeightUnit
    let distanceUnit: DistanceUnit

    static func name(_ metric: ChartMetric) -> String {
        switch metric {
        case .estimatedOneRepMax: RecordText.name(.estimatedOneRepMax)
        case .heaviestWeight: RecordText.name(.heaviestWeight)
        case .bestSetVolume: RecordText.name(.bestSetVolume)
        case .sessionVolume: String(localized: "Session volume")
        case .mostReps: RecordText.name(.mostReps)
        case .totalReps: String(localized: "Total reps")
        case .heaviestAddedLoad: RecordText.name(.heaviestAddedLoad)
        case .longestTime: RecordText.name(.longestTime)
        case .longestDistance: RecordText.name(.longestDistance)
        case .timeOfLongestDistance: String(localized: "Time of longest distance")
        }
    }

    private enum Quantity { case load, reps, time, distance }

    private var quantity: Quantity {
        switch metric {
        case .estimatedOneRepMax, .heaviestWeight, .bestSetVolume, .sessionVolume, .heaviestAddedLoad: .load
        case .mostReps, .totalReps: .reps
        case .longestTime, .timeOfLongestDistance: .time
        case .longestDistance: .distance
        }
    }

    /// Totals are bars; bests are joined by a line.
    var isTotal: Bool { metric == .sessionVolume || metric == .totalReps }

    /// A canonical value in the unit shown on the axis.
    func plotted(_ value: Double) -> Double {
        switch quantity {
        case .load:
            let shown = displayLoad(weightKg: value, unit: unit)
            // One decimal is what a lifter reads in an estimate, as in the records list.
            return metric == .estimatedOneRepMax ? (shown * 10).rounded() / 10 : shown
        case .reps: return value
        case .time: return value / 60
        case .distance: return displayDistance(metres: value, unit: distanceUnit)
        }
    }

    /// The value without its unit, e.g. "169.2" or "1:30".
    private func figure(_ value: Double) -> String {
        quantity == .time ? MeasureText.time(UInt32(value)) : MeasureText.number(plotted(value))
    }

    func value(_ value: Double) -> String {
        switch quantity {
        case .load: "\(figure(value)) \(unit.symbol)"
        case .reps: String(localized: "\(figure(value)) reps")
        case .time: figure(value)
        case .distance: "\(figure(value)) \(distanceUnit.symbol)"
        }
    }

    var axis: String {
        switch quantity {
        case .load: unit.symbol
        case .reps: String(localized: "Reps")
        case .time: String(localized: "Minutes")
        case .distance: distanceUnit.symbol
        }
    }

    private var spokenUnit: String {
        switch quantity {
        case .load: unit == .kg ? String(localized: "kilograms") : String(localized: "pounds")
        case .reps: String(localized: "reps")
        case .time: String(localized: "minutes and seconds")
        case .distance:
            switch distanceUnit {
            case .m: String(localized: "metres")
            case .km: String(localized: "kilometres")
            case .mi: String(localized: "miles")
            case .yd: String(localized: "yards")
            }
        }
    }

    /// Why a listed workout has no point on this chart.
    var missing: String {
        switch metric {
        case .estimatedOneRepMax: String(localized: "No estimate")
        case .heaviestWeight, .bestSetVolume, .sessionVolume: String(localized: "No weight")
        case .heaviestAddedLoad: String(localized: "No added load")
        default: String(localized: "No value")
        }
    }

    static func workouts(_ count: Int) -> String {
        count == 1 ? String(localized: "1 workout") : String(localized: "\(count) workouts")
    }

    /// "Dec 23", with the year when it isn't this one.
    static func day(_ date: Date, wide: Bool = false) -> String {
        let style = Date.FormatStyle.dateTime.month(wide ? .wide : .abbreviated).day()
        return date.formatted(
            Calendar.current.isDate(date, equalTo: .now, toGranularity: .year) ? style : style.year()
        )
    }

    /// Recorded facts only: what is charted, how much, when, latest, and highest.
    func summary(_ points: [ChartPoint]) -> String {
        guard let first = points.first, let last = points.last,
              let highest = points.map(\.value).max() else { return Self.name(metric) }
        let title = String(localized: "\(Self.name(metric)) per workout, \(spokenUnit).")
        let from = Self.day(first.date, wide: true)
        let to = Self.day(last.date, wide: true)
        let span = from == to
            ? String(localized: "\(Self.workouts(points.count)), \(from).")
            : String(localized: "\(Self.workouts(points.count)), \(from) to \(to).")
        let figures = String(localized: "Latest \(figure(last.value)), highest \(figure(highest)).")
        return "\(title) \(span) \(figures)"
    }
}

struct ChartPoint: Identifiable {
    let id: String
    let date: Date
    /// Canonical, as Rust returned it.
    let value: Double
}

extension HistorySession {
    func value(_ metric: ChartMetric) -> Double? {
        values.first { $0.metric == metric }?.value
    }
}

extension ExerciseHistory {
    func points(_ metric: ChartMetric) -> [ChartPoint] {
        sessions.compactMap { session in
            session.value(metric).map {
                ChartPoint(id: session.workoutId, date: RookNumber.date(session.startedMs), value: $0)
            }
        }
    }
}

extension RookModel {
    /// An exercise's history in one measure; a merged exercise resolves to its target.
    func history(of exerciseID: String, measure: MeasureType) -> ExerciseHistory? {
        let id = resolvedExerciseID(exerciseID)
        return snapshot?.histories.first { $0.exerciseId == id && $0.measure == measure }
    }

    func exerciseName(_ exerciseID: String) -> String? {
        let id = resolvedExerciseID(exerciseID)
        return snapshot?.exercises.first { $0.id == id }?.name
    }
}

/// One exercise's chart, records, and workouts across every routine (spec 006,
/// mockup charts-b).
struct ExerciseProgressView: View {
    @EnvironmentObject private var model: RookModel
    let exerciseID: String
    let measure: MeasureType
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var selected: ChartMetric?

    var body: some View {
        List {
            if let history = model.history(of: exerciseID, measure: measure), let first = history.metrics.first {
                sections(history, metric: selected ?? first)
            } else {
                ContentUnavailableView(
                    "No workouts left", systemImage: "chart.xyaxis.line",
                    description: Text("No finished workout has completed sets of this exercise.")
                ).listRowBackground(Color.clear)
            }
        }
        .rookList()
        .navigationTitle(model.exerciseName(exerciseID) ?? String(localized: "Exercise"))
        .navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder
    private func sections(_ history: ExerciseHistory, metric: ChartMetric) -> some View {
        let text = ChartText(metric: metric, unit: model.unit, distanceUnit: distanceUnit(history))
        let points = history.points(metric)
        Section {
            chartPicker(history, metric: metric)
            if points.isEmpty {
                Text("No workout has a value for this chart yet.").foregroundStyle(RookColor.secondary)
            } else {
                ProgressChart(points: points, text: text)
            }
        } footer: {
            Text(measure == .weightReps
                 ? "Estimated 1RM uses the Epley formula, weight × (1 + reps ÷ 30), for sets of 1–12 reps. Only completed sets other than warm-ups count."
                 : "Only completed sets other than warm-ups count.")
            .foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
        if let records = model.snapshot?.records.first(where: { $0.exerciseId == history.exerciseId && $0.measure == measure }) {
            RecordsSection(series: records)
        }
        HistorySessionsSection(history: history, text: text)
    }

    @ViewBuilder
    private func chartPicker(_ history: ExerciseHistory, metric: ChartMetric) -> some View {
        if history.metrics.count > 1 {
            Picker("Chart", selection: Binding(get: { metric }, set: { selected = $0 })) {
                ForEach(history.metrics, id: \.self) { Text(ChartText.name($0)).tag($0) }
            }
            .pickerStyle(.menu)
            .padding(.vertical, typeSize.isAccessibilitySize ? 12 : 0)
            .accessibilityIdentifier("chart-metric")
        } else {
            Text(ChartText.name(metric))
        }
    }

    private func distanceUnit(_ history: ExerciseHistory) -> DistanceUnit {
        model.snapshot?.exercises.first { $0.id == history.exerciseId }?.defaultDistanceUnit ?? .km
    }
}

private struct ProgressChart: View {
    @Environment(\.dynamicTypeSize) private var typeSize
    let points: [ChartPoint]
    let text: ChartText

    private var large: Bool { typeSize.isAccessibilitySize }

    /// Circles would merge into a band; the line alone stays readable.
    private var dense: Bool { points.count > 60 }

    var body: some View {
        Chart(points) { point in
            if text.isTotal {
                BarMark(x: .value("Date", point.date), y: .value(text.axis, text.plotted(point.value)))
                    .foregroundStyle(RookColor.accent)
                    .accessibilityLabel(ChartText.day(point.date, wide: true))
                    .accessibilityValue(text.value(point.value))
            } else {
                LineMark(x: .value("Date", point.date), y: .value(text.axis, text.plotted(point.value)))
                    .symbol(.circle).symbolSize(dense ? 0 : 36).foregroundStyle(RookColor.accent)
                    .accessibilityLabel(ChartText.day(point.date, wide: true))
                    .accessibilityValue(text.value(point.value))
            }
        }
        .chartYScale(domain: .automatic(includesZero: true))
        // Keep the first and last marks, and their symbols, inside the plot.
        .chartXScale(range: .plotDimension(padding: 8))
        .chartYAxisLabel { Text(text.axis).foregroundStyle(RookColor.secondary) }
        .chartXAxis { dates }
        .chartYAxis {
            AxisMarks(values: .automatic(desiredCount: large ? 3 : 5)) { _ in
                AxisGridLine()
                AxisValueLabel().foregroundStyle(RookColor.secondary)
            }
        }
        // Axis labels stop growing before they collide; every value is also in
        // the Workouts list at full size.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .frame(height: large ? 300 : 220).padding(.vertical, 12)
        .accessibilityLabel(text.summary(points))
        .accessibilityChartDescriptor(ChartDescription(points: points, text: text))
        .accessibilityIdentifier("progress-chart")
    }
}

private extension ProgressChart {
    /// Automatic dates, which adapt from days to years. Only the first and last
    /// workout fit at accessibility sizes, and one workout has no automatic date.
    @AxisContentBuilder
    var dates: some AxisContent {
        if large || points.count == 1, let first = points.first?.date, let last = points.last?.date {
            AxisMarks(values: [first]) { _ in
                AxisValueLabel(anchor: last > first ? .topLeading : .top) { Text(ChartText.day(first)) }.foregroundStyle(RookColor.secondary)
            }
            AxisMarks(values: last > first ? [last] : []) { _ in
                AxisValueLabel(anchor: .topTrailing) { Text(ChartText.day(last)) }.foregroundStyle(RookColor.secondary)
            }
        } else {
            AxisMarks(values: .automatic(desiredCount: dense ? 3 : 4)) { _ in
                AxisGridLine()
                AxisValueLabel(anchor: .top).foregroundStyle(RookColor.secondary)
            }
        }
    }
}

/// VoiceOver's chart details, with the same figures as the visible chart.
private struct ChartDescription: AXChartDescriptorRepresentable {
    let points: [ChartPoint]
    let text: ChartText

    func makeChartDescriptor() -> AXChartDescriptor {
        let days = points.map(\.date.timeIntervalSince1970)
        let start = days.min() ?? 0
        let values = points.map { text.plotted($0.value) }
        return AXChartDescriptor(
            title: ChartText.name(text.metric), summary: text.summary(points),
            xAxis: AXNumericDataAxisDescriptor(
                title: String(localized: "Date"), range: start...max(days.max() ?? 0, start + 1), gridlinePositions: []
            ) { ChartText.day(Date(timeIntervalSince1970: $0), wide: true) },
            yAxis: AXNumericDataAxisDescriptor(
                title: text.axis, range: 0...max(values.max() ?? 0, 1), gridlinePositions: []
            ) { MeasureText.number($0) },
            series: [AXDataSeriesDescriptor(
                name: ChartText.name(text.metric), isContinuous: !text.isTotal,
                dataPoints: points.map {
                    AXDataPoint(x: $0.date.timeIntervalSince1970, y: text.plotted($0.value), label: text.value($0.value))
                }
            )]
        )
    }
}

/// The workouts behind the chart, newest first; each opens its History detail.
private struct HistorySessionsSection: View {
    @EnvironmentObject private var model: RookModel
    let history: ExerciseHistory
    let text: ChartText

    var body: some View {
        let workouts = Dictionary(
            (model.snapshot?.history ?? []).map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first }
        )
        Section {
            ForEach(Array(history.sessions.reversed().enumerated()), id: \.element.workoutId) { index, session in
                if let workout = workouts[session.workoutId] {
                    NavigationLink { WorkoutHistoryDetail(workout: workout) } label: { row(session, workout) }
                        .accessibilityIdentifier("session-\(index)")
                }
            }
        } header: {
            Text("Workouts").foregroundStyle(RookColor.secondary)
        }
        .listRowBackground(RookColor.surface)
    }

    private func row(_ session: HistorySession, _ workout: Workout) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            LabeledContent {
                Text(session.value(text.metric).map(text.value) ?? text.missing)
                    .fontWeight(.semibold).monospacedDigit().foregroundStyle(Color.primary)
            } label: {
                Text(ChartText.day(RookNumber.date(session.startedMs)))
            }
            Text("\(workout.routineName) · \(sets(workout))")
                .font(.footnote).foregroundStyle(RookColor.secondary).monospacedDigit()
        }
        .accessibilityElement(children: .combine)
    }

    /// Counted sets as entered; identical sets in a row are joined: "3 × 140 kg × 5".
    private func sets(_ workout: Workout) -> String {
        var runs: [(text: String, count: Int)] = []
        for row in workout.exercises where row.exerciseId == history.exerciseId && row.measure == history.measure {
            for set in row.sets where set.counts {
                let summary = set.summary(row.measure, fallbackUnit: model.unit)
                if runs.last?.text == summary {
                    runs[runs.count - 1].count += 1
                } else {
                    runs.append((summary, 1))
                }
            }
        }
        return runs.map { $0.count > 1 ? "\($0.count) × \($0.text)" : $0.text }.joined(separator: ", ")
    }
}
