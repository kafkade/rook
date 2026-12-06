import Foundation
import RookKit

extension MeasureType {
    static let all: [MeasureType] = [.weightReps, .bodyweightReps, .reps, .duration, .distance, .distanceDuration]

    var title: String {
        switch self {
        case .weightReps: String(localized: "Weight × reps")
        case .bodyweightReps: String(localized: "Bodyweight reps")
        case .reps: String(localized: "Reps only")
        case .duration: String(localized: "Duration")
        case .distance: String(localized: "Distance")
        case .distanceDuration: String(localized: "Distance × time")
        }
    }

    var usesReps: Bool { self == .weightReps || self == .bodyweightReps || self == .reps }
    var usesTime: Bool { self == .duration || self == .distanceDuration }
    var usesDistance: Bool { self == .distance || self == .distanceDuration }
    var usesLoad: Bool { self == .weightReps || self == .bodyweightReps || self == .duration || self == .distance }
    /// Duration and distance load is optional; blank means none.
    var loadIsOptional: Bool { self == .duration || self == .distance }
}

extension DistanceUnit {
    static let all: [DistanceUnit] = [.m, .km, .mi, .yd]

    var symbol: String {
        switch self {
        case .m: String(localized: "m", comment: "metres")
        case .km: String(localized: "km", comment: "kilometres")
        case .mi: String(localized: "mi", comment: "miles")
        case .yd: String(localized: "yd", comment: "yards")
        }
    }
}

extension WeightUnit {
    var symbol: String { self == .kg ? "kg" : "lb" }
}

/// Number and duration text. Conversion, rounding, and duration parsing run in Rust.
enum MeasureText {
    static func number(_ value: Double) -> String {
        value.formatted(.number.grouping(.never).precision(.fractionLength(0...2)))
    }

    static func editable(_ value: Double) -> String {
        number(value)
    }

    static func load(_ kg: Double, unit: WeightUnit, signed: Bool = false) -> String {
        let value = displayLoad(weightKg: kg, unit: unit)
        let text = "\(number(abs(value))) \(unit.symbol)"
        guard signed else { return text }
        return value < 0 ? "−\(text)" : "+\(text)"
    }

    static func distance(_ metres: Double, unit: DistanceUnit) -> String {
        "\(number(displayDistance(metres: metres, unit: unit))) \(unit.symbol)"
    }

    static func time(_ seconds: UInt32) -> String { formatDuration(seconds: seconds) }

    /// One set's values as performed, e.g. "225 lb × 5", "−20 kg × 10", "32 kg · 40 m".
    static func values(
        measure: MeasureType, weightKg: Double, weightUnit: WeightUnit?, reps: UInt32,
        seconds: UInt32?, distanceM: Double?, distanceUnit: DistanceUnit?, fallbackUnit: WeightUnit
    ) -> String {
        let unit = weightUnit ?? fallbackUnit
        var parts: [String] = []
        switch measure {
        case .weightReps:
            return "\(load(weightKg, unit: unit)) × \(reps)"
        case .bodyweightReps:
            return weightKg == 0 ? String(localized: "\(reps) reps") : "\(load(weightKg, unit: unit, signed: true)) × \(reps)"
        case .reps:
            return String(localized: "\(reps) reps")
        case .duration, .distance, .distanceDuration:
            if weightKg > 0 { parts.append(load(weightKg, unit: unit)) }
            if let distanceM, let distanceUnit { parts.append(distance(distanceM, unit: distanceUnit)) }
            if let seconds { parts.append(time(seconds)) }
        }
        return parts.joined(separator: " · ")
    }
}

extension WorkoutSet {
    func summary(_ measure: MeasureType, fallbackUnit: WeightUnit) -> String {
        MeasureText.values(
            measure: measure, weightKg: weightKg, weightUnit: weightUnit, reps: reps, seconds: seconds,
            distanceM: distanceM, distanceUnit: distanceUnit, fallbackUnit: fallbackUnit
        )
    }
}

extension PreviousSet {
    func summary(_ measure: MeasureType, fallbackUnit: WeightUnit) -> String {
        MeasureText.values(
            measure: measure, weightKg: weightKg, weightUnit: weightUnit, reps: reps, seconds: seconds,
            distanceM: distanceM, distanceUnit: distanceUnit, fallbackUnit: fallbackUnit
        )
    }
}

extension SetPatch {
    /// A weight × reps change, as earlier tests and fixtures enter it.
    static func weight(_ value: Double, unit: WeightUnit, reps: UInt32) -> SetPatch {
        SetPatch(reps: reps, seconds: nil, load: .set(value: value, unit: unit), distance: nil)
    }
}

extension ExerciseDraft {
    /// A weight × reps entry; a linked exercise with another measure uses its defaults.
    init(id: String?, exerciseId: String?, name: String, sets: UInt32, reps: UInt32, weightKg: Double, restSeconds: UInt32) {
        self.init(
            id: id, exerciseId: exerciseId, name: name, sets: sets, reps: reps, weightKg: weightKg,
            restSeconds: restSeconds, measure: .weightReps, targetSeconds: nil, targetDistance: nil, distanceUnit: nil
        )
    }
}

/// The editable text of one set, per measure.
struct SetFields: Equatable {
    var load = ""
    var assisted = false
    var loadUnit: WeightUnit = .kg
    var reps = ""
    var time = ""
    var distance = ""
    var distanceUnit: DistanceUnit = .km

    init() {}

    init(set: WorkoutSet, measure: MeasureType, settingsUnit: WeightUnit, defaultDistanceUnit: DistanceUnit) {
        loadUnit = set.weightUnit ?? settingsUnit
        if measure.usesLoad {
            let value = displayLoad(weightKg: set.weightKg, unit: loadUnit)
            assisted = value < 0
            load = measure.loadIsOptional && value == 0 ? "" : MeasureText.editable(abs(value))
        }
        reps = measure.usesReps ? String(set.reps) : ""
        time = set.seconds.map(MeasureText.time) ?? ""
        distanceUnit = set.distanceUnit ?? defaultDistanceUnit
        distance = set.distanceM.map { MeasureText.editable(displayDistance(metres: $0, unit: distanceUnit)) } ?? ""
    }
}

/// A pending set edit: the current text and the text it started from, so only
/// changed fields are sent and untouched values are never re-entered.
struct SetEdit: Equatable {
    let id: String
    let measure: MeasureType
    var fields: SetFields
    let baseline: SetFields

    /// A weight × reps edit, as recovery tests enter one.
    static func weight(id: String, weight: String, reps: String, unit: WeightUnit) -> SetEdit {
        var fields = SetFields()
        fields.load = weight
        fields.reps = reps
        fields.loadUnit = unit
        return SetEdit(id: id, measure: .weightReps, fields: fields, baseline: SetFields())
    }

    /// The changed fields as a typed patch; throws an actionable message for invalid text.
    func patch() throws -> SetPatch {
        var patch = SetPatch(reps: nil, seconds: nil, load: nil, distance: nil)
        if measure.usesReps, fields.reps != baseline.reps {
            patch.reps = try RookNumber.reps(fields.reps)
        }
        if measure.usesTime, fields.time != baseline.time {
            patch.seconds = try parseDuration(text: fields.time)
        }
        if measure.usesLoad,
           fields.load != baseline.load || fields.assisted != baseline.assisted || fields.loadUnit != baseline.loadUnit {
            let text = fields.load.trimmingCharacters(in: .whitespacesAndNewlines)
            if text.isEmpty, measure.loadIsOptional {
                patch.load = .clear
            } else if text.isEmpty, measure == .bodyweightReps {
                patch.load = .set(value: 0, unit: fields.loadUnit)
            } else {
                let value = try RookNumber.parse(text)
                patch.load = .set(value: fields.assisted ? -value : value, unit: fields.loadUnit)
            }
        }
        if measure.usesDistance, fields.distance != baseline.distance || fields.distanceUnit != baseline.distanceUnit {
            let value = try RookNumber.parse(fields.distance)
            patch.distance = DistancePatch(value: value, unit: fields.distanceUnit)
        }
        return patch
    }

    var isValid: Bool { (try? patch()) != nil }
}
