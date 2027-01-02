import Combine
import Foundation
import RookKit
import SwiftUI
import UserNotifications

/// An in-memory edit of a completed workout and the store session it belongs to.
struct OpenHistoryEdit: Identifiable {
    let edit: HistoryEdit
    let epoch: UInt64
    let workout: Workout
    var id: String { workout.id }
}

enum HistorySaveResult: Equatable {
    case saved
    case conflict(String)
    case failed
}

struct RookIssue: Identifiable {
    let id = UUID()
    let title: String
    let message: String
}

/// A scheduled (or deliberately absent) rest notification.
struct RestNotice: Equatable {
    var end: Date?
    var enabled: Bool
    var label: String?
}

/// A Strong or Hevy file and its preview, kept in memory until the lifter imports or leaves (spec 012).
struct PreviewedImport {
    let file: Data
    let choices: ImportChoices
    let zone: [ZoneSpan]
    let preview: ImportPreview
    let epoch: UInt64
}

enum ImportOutcome {
    case imported(ImportedCounts)
    /// The library changed since the preview; preview again.
    case changed
    case failed
}

struct PreviewedMerge: Identifiable {
    let preview: MergePreview
    let epoch: UInt64
    var id: String { preview.fingerprint }
}

struct PlateRequest: Hashable {
    let target: Double
    let barWeight: Double
    let plates: [PlateCount]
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
    /// The selected tab and Settings' navigation, so a reminder or the nudge can open Create
    /// encrypted backup (spec 015, research R5).
    @Published var tab: RookTab = .routines
    @Published var settingsPath: [SettingsRoute] = []
    /// Backups and reminders (spec 015): the device record, what Settings shows, and the nudge.
    @Published private(set) var backupRecord: BackupRecord
    @Published private(set) var backupLibrary: String?
    @Published private(set) var backupWaiting: UInt32 = 0
    @Published private(set) var remindersBlocked = false
    @Published var showsBackupNudge = false
    private let backupRecords: any BackupRecordStore
    private let backupNotifications: any BackupNotifications
    private var backupGeneration = 0
    private var backupNudgeArmed = false
    private(set) var edits: [String: SetEdit] = [:]
    private var plateLoadings: [PlateRequest: PlateLoading] = [:]
    private let repository: RookRepository
    private let notifications: any RestNotifications
    private let activities: any RestActivities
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
    /// Last successfully applied state of each Lock Screen surface.
    private var scheduledNotice: RestNotice?
    private var shownActivity: RestSurface?
    /// The newest committed store state the rest surfaces followed.
    private var restVersion: (epoch: UInt64, sequence: UInt64) = (0, 0)
    private var restTask: Task<String?, Never>?
    private var deadlineTask: Task<Void, Never>?
    private var restSuspended = false
    /// While Finish or Discard runs, rest surfaces stay cleared even if an
    /// activation reconciles against the still-active workout.
    private var restHeld = false

    #if DEBUG
    @Published private(set) var testBoundary: String?
    private var testSubscription: AnyCancellable?
    private var ranTestRestore = false
    #endif

    init(
        repository: RookRepository = RookRepository(),
        notifications: any RestNotifications = SystemRestNotifications(),
        activities: any RestActivities = SystemRestActivities(),
        backupRecords: any BackupRecordStore = DefaultsBackupRecordStore(),
        backupNotifications: (any BackupNotifications)? = nil
    ) {
        self.repository = repository
        self.notifications = notifications
        self.activities = activities
        self.backupRecords = backupRecords
        self.backupNotifications = backupNotifications ?? Self.defaultBackupNotifications()
        backupRecord = backupRecords.load()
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

    /// One unit's plates and bars from the snapshot (spec 003).
    func plateInventory(_ unit: WeightUnit) -> PlateInventory? {
        snapshot.map { unit == .kg ? $0.plates.kg : $0.plates.lb }
    }

    /// The exercise's remembered bar in `unit`, otherwise the default (rule in Rust).
    func plateBar(exerciseID: String, unit: WeightUnit) -> Bar? {
        guard let plates = snapshot?.plates else { return nil }
        return try? RookKit.plateBar(plates: plates, exerciseId: exerciseID, unit: unit)
    }

    /// Plates per side for `target` on `bar` with `unit`'s plates. The
    /// calculation is pure, so results are cached by their inputs; nil when
    /// the target isn't a valid weight.
    func plateLoading(target: Double, unit: WeightUnit, bar: Bar) -> PlateLoading? {
        guard let plates = plateInventory(unit)?.plates else { return nil }
        let request = PlateRequest(target: target, barWeight: bar.weight, plates: plates)
        if let cached = plateLoadings[request] { return cached }
        guard let loading = try? RookKit.plateLoading(target: target, barWeight: bar.weight, plates: plates) else {
            return nil
        }
        if plateLoadings.count >= 256 { plateLoadings.removeAll() }
        plateLoadings[request] = loading
        return loading
    }

    private func apply(_ update: StoreUpdate) {
        guard update.epoch == sessionEpoch, update.sequence > latestSequence, !privacyCover else { return }
        latestSequence = update.sequence
        snapshot = update.snapshot
        startupError = nil
        if update.snapshot.active == nil { showsWorkout = false }
        scheduleBackupRefresh()
    }

    // MARK: Backups and reminders (spec 015)

    private static func defaultBackupNotifications() -> any BackupNotifications {
        #if DEBUG
        switch ProcessInfo.processInfo.environment["ROOK_TEST_NOTIFICATIONS"] {
        case "granted": return RecordingBackupNotifications(permission: .allowed)
        case "denied": return RecordingBackupNotifications(permission: .denied)
        default: break
        }
        #endif
        return SystemBackupNotifications()
    }

    private var nowMs: Int64 { Int64(Date().timeIntervalSince1970 * 1_000) }

    /// Rebuilds Settings' backup rows and the pending reminders; the latest call wins (research R4).
    func scheduleBackupRefresh() {
        backupGeneration += 1
        let generation = backupGeneration
        Task { await refreshBackups(generation) }
    }

    private func refreshBackups(_ generation: Int) async {
        guard !privacyCover, !restoring, let snapshot else { return }
        let expected = sessionEpoch
        let record = backupRecord
        do {
            let library = try await repository.selectedLibrary()
            let waiting = try await repository.workoutsSince(record.lastBackup(for: library)?.ms, expectedEpoch: expected)
            let permission = await backupNotifications.permission()
            guard generation == backupGeneration, expected == sessionEpoch else { return }
            backupLibrary = library
            backupWaiting = waiting
            remindersBlocked = record.cadence != .off && permission == .denied
            let dates = BackupReminderPlan.dates(
                record: record, library: library, waiting: waiting,
                workoutInProgress: snapshot.active != nil, now: Date(), calendar: .current
            )
            try await backupNotifications.replace(with: permission == .allowed ? dates : [])
        } catch {
            // Storage that can't be read rebuilds nothing; what's scheduled stands (research R4).
        }
    }

    private func saveBackupRecord(_ record: BackupRecord) {
        backupRecord = record
        backupRecords.save(record)
        scheduleBackupRefresh()
    }

    /// A confirmed backup save, or a completed restore of the selected library (research R7, D3).
    func recordBackup(_ kind: BackupRecord.Kind) async {
        guard let library = try? await repository.selectedLibrary() else { return }
        var record = backupRecord
        record.record(kind, library: library, at: nowMs)
        saveBackupRecord(record)
    }

    /// Turns reminders on at `cadence`, or off; turning them on asks for permission when rook
    /// doesn't have it, and the choice stands either way (research R6, FR-010).
    func setBackupReminders(_ cadence: BackupRecord.Cadence) async {
        var record = backupRecord
        if cadence != .off, record.cadence == .off {
            record.remindersOnMs = nowMs
            if await backupNotifications.permission() == .notDetermined {
                _ = await backupNotifications.requestPermission()
            }
        }
        record.cadence = cadence
        if cadence == .off { await backupNotifications.removeAll() }
        saveBackupRecord(record)
    }

    /// Opens Settings › Create encrypted backup, from a reminder or the nudge (research R5).
    func openBackup() {
        tab = .settings
        settingsPath = [.backup]
    }

    /// Shows the one-time nudge once a finished workout and any routine offer and its
    /// confirmation have closed (FR-015, research R10). Harmless to call at any time.
    func considerBackupNudge() async {
        guard backupNudgeArmed, !showsWorkout, routineOffer == nil, issue == nil, issueLayers == 0,
              !showsRestore, !privacyCover, snapshot?.active == nil else { return }
        backupNudgeArmed = false
        let record = backupRecord
        guard let library = try? await repository.selectedLibrary(),
              let finished = try? await repository.workoutsSince(nil, expectedEpoch: sessionEpoch),
              BackupReminderPlan.nudgeDue(record: record, library: library, finished: finished) else { return }
        var shown = record
        shown.nudgeShown = true
        saveBackupRecord(shown)
        showsBackupNudge = true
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
                let warning = await syncRest(update, force: true)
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
    /// `reserved` means the caller already holds `busy` and releases it.
    private func performUpdate(
        _ command: EngineCommand, previewEpoch: UInt64? = nil, discarding: Set<String> = [],
        reserved: Bool = false, failure: ((Error) -> Void)? = nil
    ) async -> StoreUpdate? {
        guard reserved || !busy, !privacyCover, !restoring, !recoveryUncertain else { return nil }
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
            // Follow the committed state even if a privacy cover withheld it from the UI.
            if let warning = await syncRest(update) { report(StorageFailure.message(warning)) }
            if !reserved { busy = false }
            return update
        } catch {
            if !reserved { busy = false }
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
        if await endingWorkout(.finish) {
            backupNudgeArmed = true
        } else if pendingRoutineOffer == offer {
            pendingRoutineOffer = nil
        }
    }

    func discardWorkout() async {
        guard !busy else { return }
        _ = await endingWorkout(.discard)
    }

    /// Finish and Discard clear the Lock Screen first, so no rest surface can
    /// outlive the workout if rook stops right after the write.
    private func endingWorkout(_ command: EngineCommand) async -> Bool {
        guard !busy, !restHeld else { return false }
        busy = true
        restHeld = true
        defer { busy = false }
        await clearRestSurfaces()
        let finished = await performUpdate(command, reserved: true) != nil
        restHeld = false
        if !finished { _ = await syncRest(snapshot, force: true) }
        return finished
    }

    /// Called when the workout cover has closed.
    func workoutClosed() {
        defer {
            pendingRoutineOffer = nil
            Task { await considerBackupNudge() }
        }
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

    // MARK: Routine organization (spec 007). Rust owns every rule; these run one command and announce it.

    /// Moves a routine to a folder (nil: none) at `index`, counted without it (nil: the end).
    @discardableResult
    func moveRoutine(_ id: String, to folder: String?, index: UInt32?) async -> Bool {
        guard await performUpdate(.moveRoutine(id, folder: folder, index: index)) != nil else { return false }
        announce(routinePlace(id))
        return true
    }

    /// Moves a folder, with its routines, to `index`.
    @discardableResult
    func moveRoutineFolder(_ id: String, to index: UInt32) async -> Bool {
        guard await performUpdate(.moveRoutineFolder(id, index)) != nil else { return false }
        if let folders = snapshot?.folders, let position = folders.firstIndex(where: { $0.id == id }) {
            announce(String(localized: "\(folders[position].name), folder \(position + 1) of \(folders.count)"))
        }
        return true
    }

    /// Creates a folder at the end, moving `routine` into it; returns an error message to show inline.
    func createRoutineFolder(_ name: String, moving routine: String?) async -> String? {
        var message: String?
        let created = await performUpdate(.createRoutineFolder(name, moving: routine)) { message = $0.localizedDescription }
        guard created != nil else { return message ?? String(localized: "rook is busy. Try again.") }
        if let routine { announce(routinePlace(routine)) } else { announce(String(localized: "Created folder \(name)")) }
        return nil
    }

    /// Renames a folder; returns an error message to show inline.
    func renameRoutineFolder(_ id: String, to name: String) async -> String? {
        var message: String?
        let renamed = await performUpdate(.renameRoutineFolder(id, name)) { message = $0.localizedDescription }
        guard renamed != nil else { return message ?? String(localized: "rook is busy. Try again.") }
        announce(String(localized: "Renamed folder to \(name)"))
        return nil
    }

    /// Deletes a folder, keeping its routines at the end of No folder or deleting them too.
    func deleteRoutineFolder(_ folder: RoutineFolder, deletingRoutines: Bool) async {
        guard await performUpdate(.deleteRoutineFolder(folder.id, deletingRoutines: deletingRoutines)) != nil else { return }
        announce(String(localized: "Deleted folder \(folder.name)"))
    }

    /// Adds a copy directly below the routine and announces its name.
    func duplicateRoutine(_ id: String) async {
        guard await performUpdate(.duplicateRoutine(id)) != nil, let routines = snapshot?.routines,
              let original = routines.firstIndex(where: { $0.id == id }), original + 1 < routines.count else { return }
        announce(String(localized: "Added \(routines[original + 1].name)"))
    }

    /// "Upper B, position 1 of 4 in Strength block", from the stored arrangement.
    func routinePlace(_ id: String) -> String {
        guard let snapshot, let routine = snapshot.routines.first(where: { $0.id == id }) else { return "" }
        let siblings = snapshot.routines.filter { $0.folderId == routine.folderId }
        let position = (siblings.firstIndex { $0.id == id } ?? 0) + 1
        if let folder = snapshot.folders.first(where: { $0.id == routine.folderId }) {
            return String(localized: "\(routine.name), position \(position) of \(siblings.count) in \(folder.name)")
        }
        if snapshot.folders.isEmpty {
            return String(localized: "\(routine.name), position \(position) of \(siblings.count)")
        }
        return String(localized: "\(routine.name), position \(position) of \(siblings.count) in No folder")
    }

    private func announce(_ message: String) {
        guard !message.isEmpty else { return }
        AccessibilityNotification.Announcement(message).post()
    }

    /// Creates a user exercise and returns its ID once the new snapshot is applied.
    func createExercise(_ input: ExerciseInput) async -> String? {
        await performUpdate(.createExercise(input))?.createdExerciseId
    }

    /// Opens an in-memory edit of a completed workout, bound to this store session.
    func beginHistoryEdit(_ workoutId: String) async -> OpenHistoryEdit? {
        guard !busy, !privacyCover, !restoring, !recoveryUncertain else { return nil }
        let epoch = sessionEpoch
        do {
            let (edit, workout) = try await repository.beginHistoryEdit(workoutId: workoutId, expectedEpoch: epoch)
            return OpenHistoryEdit(edit: edit, epoch: epoch, workout: workout)
        } catch {
            report(error)
            return nil
        }
    }

    /// Applies one change to an open edit and returns the edited workout.
    func editHistory(_ open: OpenHistoryEdit, _ operation: HistoryEditOperation) async throws -> Workout {
        try await repository.editHistory(open.edit, operation)
    }

    /// Saves an open edit. A conflict means the workout changed or was removed
    /// (including by a restore) since editing began; nothing was saved.
    func saveHistoryEdit(_ open: OpenHistoryEdit) async -> HistorySaveResult {
        let changed = String(localized: "This workout changed or was removed since you started editing. Your changes weren't saved.")
        guard open.epoch == sessionEpoch else { return .conflict(changed) }
        var result = HistorySaveResult.failed
        let update = await performUpdate(.saveHistoryEdit(open.edit)) { [weak self] error in
            switch error {
            case RookError.Conflict(let message): result = .conflict(message)
            case StorageFailure.stale: result = .conflict(changed)
            default: self?.report(error)
            }
        }
        return update == nil ? result : .saved
    }

    /// Reads the chosen Strong or Hevy file into memory (spec 012, spec 014).
    func readImportFile(_ url: URL) async throws -> Data {
        try await repository.readImportFile(at: url)
    }

    /// Previews importing `file`; writes nothing (spec 012, FR-002, FR-003).
    func previewImport(_ file: Data, choices: ImportChoices) async throws -> PreviewedImport {
        let epoch = sessionEpoch
        try await flushEdits(expectedEpoch: epoch)
        let zone = ExportZone.spans()
        let preview = try await repository.previewImport(
            file: file, choices: choices, zone: zone, expectedEpoch: epoch
        )
        return PreviewedImport(file: file, choices: choices, zone: zone, preview: preview, epoch: epoch)
    }

    /// Imports a previewed file in one transaction, if nothing changed since the preview.
    func importWorkouts(_ previewed: PreviewedImport) async -> ImportOutcome {
        guard previewed.epoch == sessionEpoch else { return .changed }
        var outcome = ImportOutcome.failed
        let command = EngineCommand.importWorkouts(
            previewed.file, previewed.choices, previewed.zone, previewed.preview.fingerprint
        )
        let update = await performUpdate(command) { error in
            switch error {
            case RookError.Conflict: outcome = .changed
            case RookError.NothingToImport(let message):
                self.issue = RookIssue(title: "Nothing to import", message: message)
            default: self.report(error)
            }
        }
        if let imported = update?.imported { outcome = .imported(imported) }
        return outcome
    }

    /// What removing import `id` would delete and keep (spec 012, D2).
    func previewBatchRemoval(_ id: String) async throws -> BatchRemovalPreview {
        let epoch = sessionEpoch
        try await flushEdits(expectedEpoch: epoch)
        return try await repository.previewBatchRemoval(id: id, expectedEpoch: epoch)
    }

    /// Removes an import in one transaction.
    func removeImport(_ id: String) async -> Bool {
        await performUpdate(.removeImportBatch(id)) != nil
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
            let update = try await repository.perform(.preferences(PreferencesPatch(restAlerts: enabled)), expectedEpoch: expected)
            apply(update)
            if let warning = await syncRest(update) { report(StorageFailure.message(warning)) }
        } catch { report(error) }
    }

    /// Brings the rest notification and Live Activity in line with a committed
    /// store update; older updates than the last one followed are ignored.
    private func syncRest(_ update: StoreUpdate, force: Bool = false) async -> String? {
        await syncRest(update.snapshot, version: (update.epoch, update.sequence), force: force)
    }

    private func syncRest(
        _ snapshot: Snapshot?, version: (epoch: UInt64, sequence: UInt64)? = nil, force: Bool = false
    ) async -> String? {
        let previous = restTask
        let expected = sessionEpoch
        let targets = RestTargets.from(snapshot)
        let task = Task { @MainActor [weak self] () -> String? in
            _ = await previous?.value
            guard let self, expected == self.sessionEpoch, !self.restSuspended else { return nil }
            var targets = targets
            if self.restHeld { targets.surface = nil }
            // While covered, Lock Screen content may only end or become generic.
            if self.privacyCover { targets.surface = targets.surface.map { RestSurface(start: $0.start, end: $0.end, label: nil) } }
            if let version {
                guard version.epoch > self.restVersion.epoch
                    || (version.epoch == self.restVersion.epoch && version.sequence >= self.restVersion.sequence)
                else { return nil }
                self.restVersion = version
            }
            let warning = await self.scheduleNotice(targets, force: force)
            await self.showActivity(targets, force: force)
            self.watchDeadline(targets.surface, version: self.restVersion)
            return warning
        }
        restTask = task
        return await task.value
    }

    /// Ends both Lock Screen surfaces, in order with other rest updates.
    private func clearRestSurfaces() async {
        let previous = restTask
        let task = Task { @MainActor [weak self] () -> String? in
            _ = await previous?.value
            guard let self else { return nil }
            _ = await self.scheduleNotice(.none, force: true)
            await self.showActivity(.none, force: true)
            self.deadlineTask?.cancel()
            return nil
        }
        restTask = task
        _ = await task.value
    }

    private func withdrawRest() async {
        restSuspended = true
        _ = await restTask?.value
        deadlineTask?.cancel()
        await notifications.withdraw()
        await activities.endAll()
        scheduledNotice = nil
        shownActivity = nil
    }

    private func scheduleNotice(_ targets: RestTargets, force: Bool) async -> String? {
        let notice = RestNotice(end: targets.surface?.end, enabled: targets.alerts, label: targets.surface?.label)
        guard force || notice != scheduledNotice else { return nil }
        scheduledNotice = notice
        await notifications.withdraw()
        guard notice.enabled, let end = notice.end, end.timeIntervalSinceNow > 0 else { return nil }
        guard await notifications.authorized() else {
            return "Your journal is saved, but rest notifications are disabled in iPhone Settings."
        }
        // Measured after the permission check, so a slow check cannot delay the alert.
        let interval = end.timeIntervalSinceNow
        guard interval > 0 else { return nil }
        // The cover may have appeared during the awaits above: stay generic then.
        let detail = privacyCover ? nil : notice.label
        scheduledNotice?.label = detail
        do {
            try await notifications.schedule(after: interval, detail: detail)
        } catch {
            scheduledNotice = nil
            return "Your journal is saved, but the rest alert could not be scheduled. \(error.localizedDescription)"
        }
        return nil
    }

    /// The Live Activity is optional: failures leave the in-app timer and
    /// notification unaffected and are retried at the next change or launch.
    private func showActivity(_ targets: RestTargets, force: Bool) async {
        let wanted = targets.activity ? targets.surface : nil
        guard force || wanted != shownActivity else { return }
        guard var wanted else {
            await activities.endAll()
            shownActivity = nil
            return
        }
        if privacyCover { wanted = RestSurface(start: wanted.start, end: wanted.end, label: nil) }
        // While covered rook can update a presented activity but not start one;
        // the next activation reconciles with force.
        let allowRequest = !privacyCover
        do {
            try await activities.show(wanted, allowRequest: allowRequest)
            // A cover that appeared during submission gets a generic correction.
            if privacyCover, wanted.label != nil {
                wanted = RestSurface(start: wanted.start, end: wanted.end, label: nil)
                try await activities.show(wanted, allowRequest: false)
            }
            shownActivity = await activities.isPresenting() ? wanted : nil
        } catch {
            shownActivity = nil
        }
    }

    /// Ends the Live Activity at the deadline while rook is running; a
    /// suspended app catches up when it next becomes active. The delivered
    /// notification is left to the OS. Only fires if no newer committed state
    /// replaced this rest.
    private func watchDeadline(_ surface: RestSurface?, version: (epoch: UInt64, sequence: UInt64)) {
        deadlineTask?.cancel()
        guard let surface else { return }
        deadlineTask = Task { @MainActor [weak self] in
            let wait = surface.end.timeIntervalSinceNow
            if wait > 0 { try? await Task.sleep(for: .seconds(wait)) }
            guard !Task.isCancelled, let self else { return }
            let previous = self.restTask
            let task = Task { @MainActor [weak self] () -> String? in
                _ = await previous?.value
                guard let self, self.restVersion == version, self.shownActivity?.end == surface.end else { return nil }
                await self.activities.endAll()
                self.shownActivity = nil
                return nil
            }
            self.restTask = task
            _ = await task.value
        }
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

    /// Bytes for an unencrypted export, after the warning (spec 011). Reports failures,
    /// including a CSV with nothing to export, and returns nil.
    func exportUnencrypted(_ request: UnencryptedExport) async -> Data? {
        guard !busy, !restoring, !recoveryUncertain, !privacyCover else { return nil }
        busy = true
        defer { busy = false }
        do {
            try await flushEdits()
            return try await repository.exportUnencrypted(
                request, zone: ExportZone.spans(), expectedEpoch: sessionEpoch
            )
        } catch RookError.NothingToExport {
            issue = RookIssue(title: "Nothing to export", message: "No completed workouts to export.")
            return nil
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
                let notes = (update?.warnings ?? []) + [await syncRest(update?.snapshot ?? snapshot, force: true)].compactMap { $0 }
                report(StorageFailure.message(([message] + notes).joined(separator: "\n")))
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
                let notes = update.warnings + [await syncRest(update, force: true)].compactMap { $0 }
                if notes.isEmpty { report(failure) } else {
                    report(StorageFailure.message(([failure.localizedDescription] + notes).joined(separator: "\n")))
                }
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
        if let warning = await syncRest(update, force: true) { warnings.append(warning) }
        guard !privacyCover else { pendingCompletion = update; return }
        pendingCompletion = nil
        // Everything restored came from a backup (spec 015, D3 = A).
        await recordBackup(.restored)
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
        await scheduleNotice(
            RestTargets(surface: RestSurface(start: nil, end: RookNumber.date(end), label: nil), alerts: enabled, activity: false),
            force: true
        )
    }

    /// Syncs the Lock Screen surfaces with the stored state, as an activation would.
    func testSyncRest() async -> String? {
        await syncRest(snapshot, force: true)
    }

    private func runTestRestore() async throws {
        let (root, service) = try await repository.testLocation()
        _ = try await repository.perform(.saveRoutine(nil, "Synthetic original", [
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic press", sets: 2, reps: 8, weightKg: 42.5, restSeconds: 90)
        ]), expectedEpoch: sessionEpoch)
        try await repository.close(expectedEpoch: sessionEpoch)
        // The original library loses its key, so the restore must use the portable backup.
        try DeviceKey.removeFixtureItems(service: service)
        RookRepository.testBoundaryArmed = true
        let sourceURL = root.appendingPathComponent("synthetic-source.sqlite")
        let source = try RookEngine.create(path: sourceURL.path, key: Data(repeating: 83, count: 32))
        _ = try source.saveRoutine(id: nil, name: "Synthetic restored", exercises: [
            ExerciseDraft(id: nil, exerciseId: nil, name: "Synthetic row", sets: 2, reps: 10, weightKg: 20, restSeconds: 60)
        ])
        let backup = try source.exportBackup(passphrase: "synthetic native recovery passphrase")
        try source.close()
        // Through kafkade-store, like every library rook removes (spec 016); the folder holds more, so it stays.
        _ = try LibraryLease.exclusive(databasePath: sourceURL.path).removeLibrary()
        sessionEpoch = try await repository.beginRestore(expectedEpoch: sessionEpoch)
        _ = try await repository.restore(data: backup, passphrase: "synthetic native recovery passphrase", confirmed: true, expectedEpoch: sessionEpoch)
    }
    #endif

    func report(_ error: Error) {
        issue = RookIssue(title: "rook couldn't complete that", message: error.localizedDescription)
    }
}
