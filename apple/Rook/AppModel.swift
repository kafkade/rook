import Combine
import Foundation
import RookKit
import SwiftUI
import UserNotifications

struct RookIssue: Identifiable {
    let id = UUID()
    let title: String
    let message: String
}

struct PreviewedMerge: Identifiable {
    let preview: MergePreview
    let epoch: UInt64
    var id: String { preview.fingerprint }
}

enum RookNumber {
    static func parse(_ text: String) throws -> Double {
        let decimal = Locale.current.decimalSeparator ?? "."
        let cleaned = text.trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: decimal, with: ".")
        guard let value = Double(cleaned), value.isFinite else {
            throw StorageFailure.message("Enter a valid number.")
        }
        return value
    }

    static func reps(_ text: String) throws -> UInt32 {
        guard let value = UInt32(text.trimmingCharacters(in: .whitespacesAndNewlines)), value > 0 else {
            throw StorageFailure.message("Enter a positive whole number of repetitions.")
        }
        return value
    }

    static func weight(_ kg: Double, unit: WeightUnit) -> String {
        do {
            return try displayWeight(weightKg: kg, unit: unit)
                .formatted(.number.grouping(.never).precision(.fractionLength(0...2)))
        } catch {
            return "Invalid weight"
        }
    }

    static func clock(_ seconds: TimeInterval) -> String {
        let whole = Int(max(0, seconds))
        return String(format: "%02lld:%02lld", Int64(whole / 60), Int64(whole % 60))
    }

    static func date(_ milliseconds: Int64) -> Date {
        Date(timeIntervalSince1970: Double(milliseconds) / 1000)
    }
}

@MainActor
final class RookModel: ObservableObject {
    @Published private(set) var snapshot: Snapshot?
    @Published private(set) var busy = false
    @Published private(set) var opening = false
    @Published private(set) var privacyCover = false
    @Published var issue: RookIssue?
    /// Merged source exercise IDs mapped to their targets, so open drafts can rebind.
    @Published private(set) var mergeRedirects: [String: String] = [:]
    @Published var startupError: String?
    @Published var showsWorkout = false
    @Published var showsImport = false
    @Published var restoreURL: URL?
    @Published var showsRestore = false
    @Published var hasRoutineEditor = false
    /// A finished workout started empty, offered as a routine once the workout cover closes.
    @Published var routineOffer: RoutineFromWorkout?
    /// Set before finishing a workout started empty, so the offer survives the
    /// snapshot that dismisses the workout cover.
    private var pendingRoutineOffer: String?
    /// Count of stacked sheets that host their own issue alerts.
    @Published var issueLayers = 0
    private(set) var edits: [String: SetEdit] = [:]
    private let repository: RookRepository
    private let notifications: any RestNotifications
    private var sessionEpoch: UInt64 = 0 {
        // Redirects describe merges in one store session; a restore starts a new one.
        didSet { if sessionEpoch != oldValue { mergeRedirects = [:] } }
    }
    private var editGeneration: UInt64 = 0
    private var restoring = false
    private var recoveryUncertain = false
    private var pendingCompletion: StoreUpdate?
    private var latestSequence: UInt64 = 0
    private var draftTask: Task<Void, Never>?
    private var flushTail: Task<Void, Never>?
    private var scheduledRest: Int64?
    private var scheduledAlerts = false
    private var restTask: Task<String?, Never>?
    private var restSuspended = false

    #if DEBUG
    @Published private(set) var testBoundary: String?
    private var testSubscription: AnyCancellable?
    private var ranTestRestore = false
    #endif

    init(repository: RookRepository = RookRepository(), notifications: any RestNotifications = SystemRestNotifications()) {
        self.repository = repository
        self.notifications = notifications
        #if DEBUG
        testSubscription = NotificationCenter.default.publisher(for: .init("RookRecoveryTestBoundary"))
            .receive(on: DispatchQueue.main)
            .sink { [weak self] notification in
                self?.testBoundary = notification.object as? String
            }
        #endif
    }

    var unit: WeightUnit { snapshot?.unit ?? .kg }

    func usage(of exerciseID: String) -> ExerciseUsage? {
        snapshot?.usage.first { $0.exerciseId == exerciseID }
    }

    /// Follows merges so a stale exercise ID resolves to the exercise that absorbed it.
    func resolvedExerciseID(_ id: String) -> String {
        var current = id
        var seen: Set<String> = []
        while let next = mergeRedirects[current], seen.insert(current).inserted { current = next }
        return current
    }
    var unitLabel: String { unit == .kg ? "kg" : "lb" }

    private func apply(_ update: StoreUpdate) {
        guard update.epoch == sessionEpoch, update.sequence > latestSequence, !privacyCover else { return }
        latestSequence = update.sequence
        snapshot = update.snapshot
        startupError = nil
        if update.snapshot.active == nil { showsWorkout = false }
    }

    func open() async {
        guard !opening, !restoring else { return }
        opening = true
        let expected = sessionEpoch
        do {
            let update = try await repository.open(expectedEpoch: expected)
            guard sessionEpoch == expected, !restoring else { opening = false; return }
            if update.recovery == .restored || pendingCompletion != nil {
                edits.removeAll()
                editGeneration += 1
                recoveryUncertain = false
                await completeRestore(update)
            } else {
                recoveryUncertain = false
                apply(update)
                let warning = await syncRestAlert(force: true)
                if !privacyCover, !update.warnings.isEmpty || warning != nil {
                    issue = RookIssue(title: "Recovery needs attention", message: (update.warnings + [warning].compactMap { $0 }).joined(separator: "\n"))
                } else if !privacyCover, update.recovery == .notApplied {
                    issue = RookIssue(title: "Restore was interrupted", message: "Your original journal is open. Select the backup and confirm again to retry.")
                }
            }
        } catch {
            snapshot = nil
            startupError = error.localizedDescription
        }
        opening = false
        #if DEBUG
        if !ranTestRestore, ProcessInfo.processInfo.environment["ROOK_RESTORE_TEST_RUN"] == "true",
           let value = ProcessInfo.processInfo.environment["ROOK_TEST_ID"], UUID(uuidString: value) != nil {
            ranTestRestore = true
            do { try await runTestRestore() }
            catch { report(error) }
        }
        #endif
    }

    func sceneChanged(_ phase: ScenePhase) {
        switch phase {
        case .active:
            privacyCover = false
            Task { await open() }
        case .inactive:
            privacyCover = true
        case .background:
            privacyCover = true
            draftTask?.cancel()
            let expected = sessionEpoch
            let generation = editGeneration
            Task {
                do {
                    if !restoring, !recoveryUncertain, generation == editGeneration {
                        try await flushEdits(expectedEpoch: expected)
                    }
                    try await repository.close(expectedEpoch: expected)
                }
                catch {
                    guard expected == sessionEpoch, !restoring else { return }
                    issue = RookIssue(
                        title: "Changes need attention",
                        message: "Some edits could not be saved before locking. Unlock and retry. \(error.localizedDescription)"
                    )
                    do { try await repository.close(expectedEpoch: expected) }
                    catch { startupError = error.localizedDescription }
                }
            }
        @unknown default:
            privacyCover = true
        }
    }

    func queueEdit(_ edit: SetEdit) {
        guard !restoring, !recoveryUncertain, !privacyCover else {
            report(StorageFailure.stale)
            return
        }
        // A pending draft's baseline is the last saved state; the row's may predate a write in flight.
        let baseline = edits[edit.id]?.baseline ?? edit.baseline
        edits[edit.id] = SetEdit(id: edit.id, measure: edit.measure, fields: edit.fields, baseline: baseline)
        draftTask?.cancel()
        draftTask = Task {
            do { try await Task.sleep(for: .milliseconds(350)) }
            catch is CancellationError { return }
            catch { report(error) ; return }
            // Partial keyboard input stays visible as a draft; valid rows still save.
            do { try await flushEdits(validOnly: true) }
            catch { report(error) }
        }
    }

    /// The text a set row edits: a pending draft, or the stored values as entered.
    func fields(for set: WorkoutSet, measure: MeasureType, defaultDistanceUnit: DistanceUnit) -> SetFields {
        edits[set.id]?.fields
            ?? SetFields(set: set, measure: measure, settingsUnit: unit, defaultDistanceUnit: defaultDistanceUnit)
    }

    /// Saves pending drafts. Explicit flushes surface invalid drafts as errors;
    /// debounced autosave (`validOnly`) leaves them in place. Flushes run one at
    /// a time so a draft is never patched against a value still being written.
    func flushEdits(expectedEpoch: UInt64? = nil, validOnly: Bool = false, excluding: Set<String> = []) async throws {
        let previous = flushTail
        let flush = Task { @MainActor in
            await previous?.value
            try await self.flushPending(expectedEpoch: expectedEpoch, validOnly: validOnly, excluding: excluding)
        }
        flushTail = Task { _ = await flush.result }
        try await flush.value
    }

    private func flushPending(expectedEpoch: UInt64?, validOnly: Bool, excluding: Set<String>) async throws {
        let expected = expectedEpoch ?? sessionEpoch
        let generation = editGeneration
        guard !restoring, !recoveryUncertain, expected == sessionEpoch else { throw StorageFailure.stale }
        for id in Array(edits.keys) {
            guard generation == editGeneration, expected == sessionEpoch, !restoring else { throw StorageFailure.stale }
            guard let edit = edits[id], !excluding.contains(id) else { continue }
            if validOnly, !edit.isValid { continue }
            let patch = try edit.patch()
            let update: StoreUpdate
            do {
                update = try await repository.perform(.updateSet(id, patch, nil), expectedEpoch: expected)
            } catch RookError.Operation where validOnly {
                // Rust rejected the values (for example a zero distance); keep the draft.
                continue
            }
            guard generation == editGeneration, expected == sessionEpoch, !restoring else { throw StorageFailure.stale }
            if let newer = edits[id], newer != edit {
                // Typed while this write was in flight: compare later changes with
                // what was just saved, so returning to an earlier value still saves.
                edits[id] = SetEdit(id: id, measure: newer.measure, fields: newer.fields, baseline: edit.fields)
            } else {
                edits.removeValue(forKey: id)
            }
            apply(update)
        }
    }

    @discardableResult
    func perform(_ command: EngineCommand) async -> Bool {
        await performUpdate(command) != nil
    }

    /// Runs a command; `previewEpoch` binds it to the store session a preview came from.
    /// `discarding` names set drafts the command removes: they are not saved
    /// first and are dropped only once the command succeeds. Failures are
    /// reported as issues unless `failure` handles them.
    private func performUpdate(
        _ command: EngineCommand, previewEpoch: UInt64? = nil, discarding: Set<String> = [],
        failure: ((Error) -> Void)? = nil
    ) async -> StoreUpdate? {
        guard !busy, !privacyCover, !restoring, !recoveryUncertain else { return nil }
        busy = true
        draftTask?.cancel()
        let expected = sessionEpoch
        do {
            if let previewEpoch, previewEpoch != expected {
                throw StorageFailure.message("Your data changed since the preview. Review the merge again.")
            }
            try await flushEdits(expectedEpoch: expected, excluding: discarding)
            guard expected == sessionEpoch, !restoring, !privacyCover else { throw StorageFailure.stale }
            let update = try await repository.perform(command, expectedEpoch: expected)
            for id in discarding { edits.removeValue(forKey: id) }
            apply(update)
            if let warning = await syncRestAlert() { report(StorageFailure.message(warning)) }
            busy = false
            return update
        } catch {
            busy = false
            if let failure { failure(error) } else { report(error) }
            return nil
        }
    }

    /// Starts a workout without a routine, titled by the time of day.
    func startEmptyWorkout() async {
        if await perform(.startEmptyWorkout(Self.emptyWorkoutName(at: .now))) { showsWorkout = true }
    }

    nonisolated static func emptyWorkoutName(at date: Date, calendar: Calendar = .current) -> String {
        switch calendar.component(.hour, from: date) {
        case 5..<12: String(localized: "Morning workout")
        case 12..<17: String(localized: "Afternoon workout")
        default: String(localized: "Evening workout")
        }
    }

    func removeSet(_ set: WorkoutSet) async {
        _ = await performUpdate(.removeSet(set.id), discarding: [set.id])
    }

    func removeExercise(_ exercise: WorkoutExercise) async {
        _ = await performUpdate(.removeWorkoutExercise(exercise.id), discarding: Set(exercise.sets.map(\.id)))
    }

    /// Finishes the active workout; one started empty is then offered as a routine.
    func finishWorkout() async {
        guard !busy, let active = snapshot?.active else { return }
        let offer = active.routineId == nil ? active.id : nil
        pendingRoutineOffer = offer
        if !(await perform(.finish)), pendingRoutineOffer == offer { pendingRoutineOffer = nil }
    }

    /// Called when the workout cover has closed.
    func workoutClosed() {
        defer { pendingRoutineOffer = nil }
        guard let id = pendingRoutineOffer else { return }
        routineOffer = snapshot?.history.first { $0.id == id }.map { RoutineFromWorkout(workout: $0, offered: true) }
    }

    /// Confirms a saved routine once its sheet has closed.
    func routineSaved(_ name: String) {
        issue = RookIssue(
            title: String(localized: "Routine saved"),
            message: String(localized: "“\(name)” is in Routines. This workout's record is unchanged.")
        )
    }

    /// Saves a finished workout as a routine; returns an error message to show inline.
    func saveAsRoutine(_ workout: Workout, name: String) async -> String? {
        var message: String?
        let saved = await performUpdate(.saveWorkoutAsRoutine(workout.id, name)) { message = $0.localizedDescription }
        return saved == nil ? (message ?? String(localized: "rook is busy. Try again.")) : nil
    }

    /// Creates a user exercise and returns its ID once the new snapshot is applied.
    func createExercise(_ input: ExerciseInput) async -> String? {
        await performUpdate(.createExercise(input))?.createdExerciseId
    }

    func mergePreview(sources: [String], target: String) async throws -> PreviewedMerge {
        let epoch = sessionEpoch
        try await flushEdits(expectedEpoch: epoch)
        let preview = try await repository.mergePreview(sources: sources, target: target, expectedEpoch: epoch)
        return PreviewedMerge(preview: preview, epoch: epoch)
    }

    func merge(_ previewed: PreviewedMerge) async -> Bool {
        let preview = previewed.preview
        let command = EngineCommand.mergeExercises(preview.sourceIds, preview.targetId, preview.fingerprint)
        guard await performUpdate(command, previewEpoch: previewed.epoch) != nil else { return false }
        for source in preview.sourceIds { mergeRedirects[source] = preview.targetId }
        return true
    }

    func commitSet(id: String, completed: Bool) async {
        _ = await perform(.setCompleted(id, completed))
    }

    /// Saves drafts and closes the workout; holds `busy` so Finish cannot overlap.
    func closeWorkout() async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        do { try await flushEdits(); showsWorkout = false }
        catch { report(error) }
    }

    func addExample() async {
        _ = await perform(.saveRoutine(nil, Self.exampleName, Self.exampleExercises))
    }

    nonisolated static let exampleName = "Upper body"

    /// The optional example routine; UI-test fixtures reuse it.
    nonisolated static var exampleExercises: [ExerciseDraft] {
        [
            ExerciseDraft(
                id: nil, exerciseId: "rook:barbell-bench-press", name: "Barbell bench press",
                sets: 3, reps: 8, weightKg: 0, restSeconds: 90
            ),
            ExerciseDraft(
                id: nil, exerciseId: "rook:seated-cable-row", name: "Seated cable row",
                sets: 3, reps: 10, weightKg: 0, restSeconds: 90
            ),
            ExerciseDraft(
                id: nil, exerciseId: "rook:overhead-press", name: "Overhead press",
                sets: 3, reps: 8, weightKg: 0, restSeconds: 90
            )
        ]
    }

    func changeAlerts(_ enabled: Bool) async {
        guard !busy, !restoring, !recoveryUncertain, !privacyCover else { return }
        busy = true
        defer { busy = false }
        let expected = sessionEpoch
        if enabled {
            do {
                let granted = try await UNUserNotificationCenter.current()
                    .requestAuthorization(options: [.alert, .sound])
                guard granted else {
                    issue = RookIssue(
                        title: "Rest alerts are off",
                        message: "Notification permission was not granted. The in-app timer still works. You can enable alerts in iPhone Settings."
                    )
                    return
                }
            } catch { report(error); return }
        }
        do {
            try await flushEdits(expectedEpoch: expected)
            guard !privacyCover, expected == sessionEpoch else { throw StorageFailure.stale }
            apply(try await repository.perform(.settings(unit, enabled, snapshot?.effortScale ?? .off), expectedEpoch: expected))
            if let warning = await syncRestAlert() { report(StorageFailure.message(warning)) }
        } catch { report(error) }
    }

    private func syncRestAlert(force: Bool = false) async -> String? {
        let previous = restTask
        let expected = sessionEpoch
        let end = snapshot?.active?.restEndMs
        let enabled = snapshot?.restAlerts == true
        let task = Task { @MainActor [weak self] () -> String? in
            _ = await previous?.value
            guard let self, expected == self.sessionEpoch, !self.restSuspended, !self.privacyCover else { return nil }
            return await self.scheduleRest(end: end, enabled: enabled, force: force)
        }
        restTask = task
        return await task.value
    }

    private func withdrawRest() async {
        restSuspended = true
        _ = await restTask?.value
        await notifications.withdraw()
        scheduledRest = nil
        scheduledAlerts = false
    }

    private func scheduleRest(end: Int64?, enabled: Bool, force: Bool) async -> String? {
        guard force || end != scheduledRest || enabled != scheduledAlerts else { return nil }
        scheduledRest = end
        scheduledAlerts = enabled
        await notifications.withdraw()
        guard enabled, let end else { return nil }
        let interval = RookNumber.date(end).timeIntervalSinceNow
        guard interval > 0 else { return nil }
        guard await notifications.authorized() else {
            return "Your journal is saved, but rest notifications are disabled in iPhone Settings."
        }
        do {
            try await notifications.schedule(after: interval)
        } catch {
            scheduledRest = nil
            scheduledAlerts = false
            return "Your journal is saved, but the rest alert could not be scheduled. \(error.localizedDescription)"
        }
        return nil
    }

    func export(passphrase: String) async -> Data? {
        guard !busy, !restoring, !recoveryUncertain, !privacyCover else { return nil }
        busy = true
        defer { busy = false }
        do {
            try await flushEdits()
            return try await repository.export(passphrase: passphrase, expectedEpoch: sessionEpoch)
        } catch { report(error); return nil }
    }

    func restore(url: URL, passphrase: String) async -> RestoreOutcome? {
        guard !busy, !restoring, !privacyCover else { return nil }
        busy = true
        restoring = true
        editGeneration += 1
        defer { busy = false; restoring = false }
        draftTask?.cancel()
        do {
            sessionEpoch = try await repository.beginRestore(expectedEpoch: sessionEpoch)
            await withdrawRest()
            guard !privacyCover else { throw StorageFailure.unavailable }
            let data = try await repository.readBackup(at: url)
            guard !privacyCover else { throw StorageFailure.unavailable }
            let outcome = try await repository.restore(data: data, passphrase: passphrase, confirmed: true, expectedEpoch: sessionEpoch)
            restSuspended = false
            switch outcome {
            case .restored(let update):
                edits.removeAll()
                recoveryUncertain = false
                await completeRestore(update)
            case .notApplied(let update, let message):
                recoveryUncertain = false
                if let update {
                    if update.recovery == .restored { edits.removeAll(); editGeneration += 1 }
                    apply(update)
                }
                if let warning = await syncRestAlert(force: true) {
                    report(StorageFailure.message("\(message)\n\(warning)"))
                } else { report(StorageFailure.message(message)) }
            case .needsRecovery(let message):
                recoveryUncertain = true
                snapshot = nil
                startupError = message
                report(StorageFailure.recovery(message))
            }
            return outcome
        } catch {
            let failure = error
            do {
                let update = try await repository.cancelRestore(expectedEpoch: sessionEpoch)
                if update.recovery == .restored {
                    edits.removeAll()
                    editGeneration += 1
                }
                recoveryUncertain = false
                apply(update)
                restSuspended = false
                if let warning = await syncRestAlert(force: true) {
                    report(StorageFailure.message("\(failure.localizedDescription)\n\(warning)"))
                } else { report(failure) }
                return .notApplied(update, failure.localizedDescription)
            } catch {
                recoveryUncertain = true
                snapshot = nil
                startupError = "Recovery could not be verified. \(error.localizedDescription)"
            }
            restSuspended = false
            report(failure)
            return .needsRecovery(startupError ?? failure.localizedDescription)
        }
    }

    private func completeRestore(_ update: StoreUpdate) async {
        guard !privacyCover else { pendingCompletion = update; return }
        apply(update)
        var warnings = update.warnings
        if let warning = await syncRestAlert(force: true) { warnings.append(warning) }
        guard !privacyCover else { pendingCompletion = update; return }
        pendingCompletion = nil
        showsRestore = false
        issue = RookIssue(
            title: "Backup restored",
            message: (["Your restored journal is open using this device's key."] + warnings).joined(separator: "\n")
        )
    }

    #if DEBUG
    func testCompleteRestore(_ update: StoreUpdate) async {
        sessionEpoch = update.epoch
        editGeneration += 1
        draftTask?.cancel()
        edits.removeAll()
        await completeRestore(update)
    }

    func testRestAlert(end: Int64, enabled: Bool) async -> String? {
        await scheduleRest(end: end, enabled: enabled, force: true)
    }

    private func runTestRestore() async throws {
        let (root, account) = try await repository.testLocation()
        _ = try await repository.perform(.saveRoutine(nil, "Synthetic original", [
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic press", sets: 2, reps: 8, weightKg: 42.5, restSeconds: 90)
        ]), expectedEpoch: sessionEpoch)
        if ProcessInfo.processInfo.environment["ROOK_RESTORE_TEST_MODE"] != "transaction" {
            try await repository.close(expectedEpoch: sessionEpoch)
            try DeviceKey.remove(account: account)
        }
        let sourceURL = root.appendingPathComponent("synthetic-source.sqlite")
        let source = try RookEngine(path: sourceURL.path, key: Data(repeating: 83, count: 32))
        _ = try source.saveRoutine(id: nil, name: "Synthetic restored", exercises: [
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic row", sets: 2, reps: 10, weightKg: 20, restSeconds: 60)
        ])
        let backup = try source.exportBackup(passphrase: "synthetic native recovery passphrase")
        try source.close()
        try FileManager.default.removeItem(at: sourceURL)
        sessionEpoch = try await repository.beginRestore(expectedEpoch: sessionEpoch)
        _ = try await repository.restore(data: backup, passphrase: "synthetic native recovery passphrase", confirmed: true, expectedEpoch: sessionEpoch)
    }
    #endif

    func report(_ error: Error) {
        issue = RookIssue(title: "rook couldn't complete that", message: error.localizedDescription)
    }
}
